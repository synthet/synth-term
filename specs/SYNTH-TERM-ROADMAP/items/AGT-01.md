---
id: AGT-01
title: Shared native agent interface, normalized events and runtime lifecycle
priority: P0
score: 10
effort: L
depends_on: [FND-01]
milestone: M2
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-01] Shared native agent interface, normalized events and runtime lifecycle

## Problem
Consolidated spec §5.2 asks for one backend abstraction that renders agent output as structured
conversation blocks instead of parsed ANSI, with a stable state machine and deduplicated events.
The ACP code on master already renders natively, but only inside the cloud `AgentDriver`: every
entry point needs `ServerApi`, an ambient task id and a terminal PTY. A local GUI pane has no
way to start a native agent conversation without that driver.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists (cloud-shaped) | Harness plug-in trait. `build_runner` takes `task_id: Option<AmbientAgentTaskId>`, `server_api: Arc<ServerApi>` and `terminal_driver: ModelHandle<TerminalDriver>` | `app/src/ai/agent_sdk/driver/harness/mod.rs` `ThirdPartyHarness` |
| Exists (cloud-shaped) | Runner lifecycle: `start` (returns a terminal `CommandHandle`), `save_conversation`, `exit`, `cleanup`. All methods take `&ModelSpawner<AgentDriver>` | same file, `HarnessRunner` |
| Exists | Native vs PTY rendering decision; `Harness::Pi` fixed to ACP | same file, `renders_natively`, `fixed_transport`, `harness_kind` |
| Exists, server-free | Turn seam the ACP loop talks to; `TurnDriver.host` is `Arc<dyn TurnHost>` | `app/src/ai/agent_sdk/driver/harness/acp/turn_driver.rs` `TurnHost`, `TurnDriver`, `TurnState` |
| Exists, server-free | ACP `session/update` → MAA `ClientAction` translation (the de facto normalized event vocabulary: text, tool calls, `ApplyFileDiffs`, `CallMcpTool`, todos) | `app/src/ai/agent_sdk/driver/harness/acp/mapping.rs` `AcpTurnMapper` |
| Exists | Controller entry points for harness-authored turns; `begin_external_harness_turn` mints a UUID token when the conversation has no server token | `app/src/ai/blocklist/controller/external_harness.rs` `begin_external_harness_turn`, `apply_external_harness_event` |
| Exists | Who drives a conversation (upstream #16355) | `ConversationDriver::ExternalHarness` (set in `begin_external_harness_turn`) |
| Coupled | `DriverTurnHost` routes every call through `ModelSpawner<AgentDriver>` + `TerminalDriver`; `bind_server_conversation` calls `create_external_conversation` | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` |
| Coupled | Server contract used by runners: `create_external_conversation`, `upload_conversation_data`, transcript/block upload targets, `resolve_prompt`, `report_transport`, `finish_task` | `app/src/server/server_api/harness_support.rs` `HarnessSupportClient` |
| Gated off in OSS | `FeatureFlag::AcpHarness` is compiled in (Cargo feature `acp_harness` is in `app/Cargo.toml` `default`) but removed at runtime | `crates/warp_core/src/channel/state.rs` `CLOUD_AGENT_FEATURES` |
| Missing | Agent identity independent of `warp_cli::agent::Harness` (that enum has no Goose; `Harness::Unknown` occurs 69 times in 37 files) | `crates/warp_cli/src/agent.rs` `Harness` |
| Missing | Explicit lifecycle state model (initializing → ready → running / awaiting permission → completed / cancelled / failed / interrupted) | — |
| Visibility | ACP submodules are private (`mod connection;` etc.) with `pub(super)` items, so nothing outside `harness::acp` can reuse them | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` module list |

## Proposed change
1. **Feature flag** `NativeLocalAgents` (new; use the `.claude/skills/add-feature-flag/SKILL.md` workflow) in
   `crates/warp_features/src/lib.rs`, enabled in `app/src/features.rs` `enabled_features` for dogfood/OSS
   builds, and **not** listed in `CLOUD_AGENT_FEATURES`. Add a `crates/warp_core/src/channel/state_tests.rs`
   case asserting it survives `filter_unsupported_features` on `Channel::Oss` while `AcpHarness` stays removed.
2. **Fork-owned module** `app/src/ai/local_agents/` (new; name owner accepted) holding:
   - `LocalAgentId` (new): fork-owned agent identity (`Goose`, `ClaudeAcp`, `CodexAcp`, `GeminiAcp`, `Custom(name)`),
     mapped to a `CLIAgent` for icons/colours (`app/src/terminal/cli_agent.rs`). Recommended over adding
     `Harness::Goose` because `Harness` is serialized to the server (`#[serde(other)] Unknown`) and matched
     exhaustively (69 `Harness::Unknown` occurrences in 37 files), which would cost a conflict on every upstream sync (owner accepted).
   - `LocalAgentBackend` trait (new), the spec §5.2 shape minus server types: `capabilities`, `initialize`,
     `new_session`, `load_session`, `prompt`, `cancel`, `respond_permission`, `shutdown`. Arguments are
     plain local types (cwd, MCP list, model config); no `ServerApi`, `AmbientAgentTaskId`, `AgentDriver`.
   - `LocalAgentState` enum (new) with the seven spec states and a pure `transition(event)` function that
     rejects illegal edges (unit-tested table).
   - `LocalAgentEvent` envelope (new): lifecycle/status/permission/usage events plus
     `ClientActions(Vec<ClientAction>)` produced by the existing `AcpTurnMapper`. Rendering keeps the MAA
     vocabulary so `BlocklistAIController` renders without new block types. Events carry stable
     `session_id` / turn `request_id` / tool-call ids; a per-session dedupe set drops replayed tool ids.
3. **Pane turn host** `PaneTurnHost` (new) implementing `TurnHost` against a terminal pane's
   `BlocklistAIController` handle directly (`begin_external_harness_turn`, `apply_external_harness_event`,
   `cancel_external_harness_turn`, `mark_external_harness_conversation_cancelled`). `interrupt_terminal`
   becomes "signal the supervised child" (AGT-02), not `send_interrupt_to_pty`. `capture_snapshot` returns
   local bytes for PST-02 instead of feeding an upload.
4. **Visibility only, no behaviour change upstream:** widen `connection`, `protocol`, `turn_driver`, `mapping`,
   `policy`, `model_config` in `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` to `pub(crate)` with `SYNTH-FORK` markers. Do not move files
   ("unwire, don't delete", `docs/architecture/synth-fork.md`).
5. Dependency map (FND-01 extension) written into the module doc: which ACP files are server-free
   (`connection.rs`, `protocol.rs`, `policy.rs`, `turn_driver.rs`, `mapping.rs`, `model_config.rs`, `bridge.rs`)
   and which are coupled (`mod.rs` runner, `resume.rs` `PendingRehydration` via `HarnessSupportClient`,
   `attachments.rs` via `AIClient`).

## Scope / non-goals
- In: trait, ids, state machine, event envelope, pane turn host, flag, visibility.
- Not: process spawning (AGT-02), Goose specifics (AGT-03), approval UI (UI-01), persistence schema (PST-02).
- Not: changing `ThirdPartyHarness`/`HarnessRunner` or the cloud `AcpHarnessRunner`; they stay as upstream ships them.

## Acceptance criteria
- **AGT-01/AC-1**: While the build channel is OSS, the feature-flag filter shall keep `NativeLocalAgents` enabled and keep `AcpHarness` removed.
- **AGT-01/AC-2**: When `LocalAgentState::transition` receives an event not allowed from the current state, it shall return an error and leave the state unchanged.
- **AGT-01/AC-3**: When an agent replays a tool-call update whose id was already applied in the same session, the local agent layer shall not emit a second `ClientActions` event for it.
- **AGT-01/AC-4**: When a `PaneTurnHost` opens a turn on a conversation with no server token, the controller shall open the turn without calling any `HarnessSupportClient` or `ServerApi` method.
- **AGT-01/AC-5**: The `app/src/ai/local_agents/` (new) module shall compile without importing `crate::server::server_api` (enforced by a source-scan unit test).
- **AGT-01/AC-6**: While `NativeLocalAgents` is disabled, the app shall expose no local-agent entry point.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp_core -E 'test(state)'`; `cargo nextest run -p warp -E 'test(local_agents)'` |
| macOS | same |
| Linux | same, in CI |

Unit: state-transition table test; dedupe test feeding `AcpTurnMapper` a replayed `tool_call` update; `PaneTurnHost` test with a mock controller (pattern: `app/src/ai/blocklist/controller/external_harness_tests.rs`); import-scan test for AC-5.

## Security / license review
No new dependencies. Event envelope must not carry raw agent stderr or env (redaction is AGT-02/SEC-01). All new code is AGPL-3.0 under the app crate.

## Overlaps and existing work
- FND-01 (dependency inventory): this item supplies the ACP part of the map; do not duplicate.
- Upstream ACP PRs after the 2026-11-06 sync (merge `a2fa9ec4` of upstream `abb3fe33`) are missing on master; AGT-02.1 syncs them **before** AGT-01.2 widens visibility in `app/src/ai/agent_sdk/driver/harness/acp/mod.rs`, to keep the conflict small.
- PST-02 consumes `capture_snapshot` and session ids; UI-01 renders the events.
- warp-pito4 (LOCAL-FIRST-CLEANUP T-5) gates built-in agent surfaces on a backend; native local agents count as a backend for the pages they use (coordinate the predicate).

## Decisions (recommended options accepted 2026-12-16)
- Fork-owned `LocalAgentId` (recommended) vs a new `Harness::Goose` variant (fewer types, but touches 37 files plus the server enum).
- Module name `app/src/ai/local_agents/` (new) vs extending `app/src/ai/agent_sdk/`.
- Keep MAA `ClientAction` as the render vocabulary (recommended; reuses blocklist rendering) vs a fork event type with a converter.

## References
- Consolidated spec §4, §4.1 (`agent_core`, `agent_ui_bridge`), §5.2, §7.1.
- Upstream PRs on master: #16329 (`08a845f4`), #16331 (`f386a4cc`), #16355 (`760d01e5`), #16332 (`02668f9b`).
- `docs/architecture/synth-fork.md` (unwire, don't delete).
