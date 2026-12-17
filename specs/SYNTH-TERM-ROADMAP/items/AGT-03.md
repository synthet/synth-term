---
id: AGT-03
title: Native Goose integration (not a PTY wrapper)
priority: P0
score: 10
effort: L
depends_on: [AGT-02]
milestone: M2
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-03] Native Goose integration (not a PTY wrapper)

## Problem
Consolidated spec §1 picks Goose as the first native harness and §7.1 defines the thin vertical slice:
fresh workspace → start `goose acp` → negotiate → native conversation → prompt a loopback model → stream
→ permission request → cancel → close/reopen → load the native session, with Warp endpoints blocked
the whole time. On master Goose is only recognised when a user types `goose` in a terminal; nothing can
drive it over ACP.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists (PTY only) | `CLIAgent::Goose`: command prefix `goose`, display name, `Icon::GooseLogo`, colour, skills provider | `app/src/terminal/cli_agent.rs` `CLIAgent` |
| Missing | No `Harness::Goose`; `Harness` = Oz, Claude, OpenCode, Gemini, Codex, Pi, Unknown | `crates/warp_cli/src/agent.rs` `Harness` |
| Missing | No Goose arm in the built-in ACP adapter table (Claude `claude-code-acp`/`claude-agent-acp`, Codex `codex-acp`, Gemini `gemini --experimental-acp`, Pi `pi-acp`) | `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `default_adapter` |
| Rejects | `acp_harness_kind` errors for any harness not in Claude/Codex/Gemini/Pi | `app/src/ai/agent_sdk/driver/harness/mod.rs` `acp_harness_kind` |
| Exists, reusable | Launch spec type `AcpLaunchSpec { program, args }` and sidecar manifest schema v1 (`warp-harness.json`) | `app/src/ai/agent_sdk/driver/harness/acp/launch.rs`, `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `read_manifest` |
| Exists | Model/thinking selection over `session/set_config_option` | `app/src/ai/agent_sdk/driver/harness/acp/model_config.rs` `configure_model_and_thinking_through_acp` |
| Gap | Resume is `session/resume` only; whether Goose implements `session/resume` or only `session/load` is unverified (upstream #16839 load fallback is not on master) | `app/src/ai/agent_sdk/driver/harness/acp/resume.rs` |
| Missing | Any UI entry point that starts a native local agent in a pane | — (AGT-01 flag `NativeLocalAgents`) |

## Proposed change
1. **Launch spec**: add `LocalAgentId::Goose` (AGT-01) with a built-in `AcpLaunchSpec { program: "goose", args: ["acp"] }`.
   Verify the subcommand, its flags and its stdio framing at the pinned Goose version before merge; record the
   version in the item's References. Do **not** add a `default_adapter` arm for the cloud runner unless the
   owner picks `Harness::Goose` (AGT-01 open question).
2. **Discovery, not bundling**: find `goose` with `resolve_executable_in_path` (AGT-02); probe its version with
   the CLI's version flag (verify at pinned version) and compare to a fork-pinned minimum
   (`app/src/ai/local_agents/goose.rs` (new)). Missing/too old → setup card with the official install link, never
   an auto-download (spec §5.7).
3. **Provider config hand-off seam**: Goose owns its inference loop. The Goose spawn accepts an env/config map
   (pattern: `prepare_pi_environment_config` in `app/src/ai/agent_sdk/driver/harness/pi.rs`); AI-01/AI-02 supply
   the values from provider profiles. Until then the thin slice uses whatever provider Goose's own config names
   (a loopback model). No Warp relay, no `ApiKeys` request fields.
4. **Entry point**: behind `NativeLocalAgents`, a command-palette action and agent-view menu item
   "New Goose conversation" that binds a native conversation in the current pane through
   `PaneTurnHost` (AGT-01) and starts `LocalAcpRunner` (AGT-02) with cwd = the pane's working directory.
5. **Session reload**: store Goose's ACP `session_id` in the PST-02 descriptor; on reopen, resume with
   `session/resume` when the agent advertises it, else `session/load` (after the upstream sync brings #16839),
   else start new and say so in the conversation (no silent replay; spec §9).
6. **Thin-slice run book** `docs/reports/goose-acp-thin-slice-<date>.md` (new): the §7.1 steps executed on
   Windows 11 and macOS with Warp domains blocked (hosts file or firewall rule), loopback model (any local
   OpenAI-compatible server), and a list of UI modules that needed adaptation (spec §7.1 last sentence).

## Scope / non-goals
- In: Goose launch, detection, provider hand-off, pane entry point, reload, thin-slice evidence.
- Not: embedding Goose as a library (AGT-08), Goose extension/MCP management (AGT-05), provider UI (AI-01/02, UI-02).
- Not: PTY `goose` sessions; they keep working as CLI-agent blocks.

## Acceptance criteria
- **AGT-03/AC-1**: When the user starts a Goose conversation and `goose` is installed at or above the pinned minimum version, Synth Term shall launch `goose acp` as a supervised child and open a native conversation with no Goose TUI in the terminal.
- **AGT-03/AC-2**: If `goose` is missing or older than the pinned minimum, then Synth Term shall show a setup message with the install link without downloading or running any binary.
- **AGT-03/AC-3**: When the user sends a prompt in a Goose conversation, the conversation shall stream assistant text and tool-call progress as native blocks.
- **AGT-03/AC-4**: When Goose requests permission for a file edit, Synth Term shall apply the user's allow or deny decision, leaving the file unchanged on deny.
- **AGT-03/AC-5**: When the user cancels a running Goose turn, Synth Term shall send `session/cancel` and show the turn as cancelled within the configured cancel deadline (5 s proposed, owner accepted).
- **AGT-03/AC-6**: When a Goose conversation is reopened after closing the pane or restarting Synth Term, Synth Term shall restore it by its native session id, or state that it started a new session when Goose cannot restore it.
- **AGT-03/AC-7**: While Warp-owned domains are unreachable, the complete thin-slice flow (spec §7.1) shall succeed on Windows 11 and macOS with a loopback model.
- **AGT-03/AC-8**: The Goose integration shall not send provider keys to any Warp endpoint or place them in command-line arguments.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Unit: `cargo nextest run -p warp -E 'test(goose)'` with a `goose` shim that runs `fake_agent.mjs` (pattern from the `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` module doc). Manual: thin-slice run book with real Goose + loopback model, Warp domains blocked, process-attributed egress capture (Resource Monitor or `Get-NetTCPConnection` by PID) |
| macOS | Same unit tests; manual run book; egress check with `lsof -i -p <pid>` or Little Snitch |
| Linux | Unit tests in CI; manual run optional (spec: Linux maintained, not primary) |

Live Goose tests are opt-in (env-gated) and never run in CI with real keys.

## Security / license review
- Goose is reported Apache-2.0 (verify at pinned tag); invoking an installed binary adds no linkage. Record its
  licence and version in release notes when documented as supported.
- Goose may run built-in tools without asking the client. Document which Goose permission mode Synth Term sets
  (verify config at pinned version) and surface "tools run inside Goose" in UI (spec §9).

## Overlaps and existing work
- Depends on AGT-02 (runner, upstream sync) and PST-02 (descriptor). AI-01/AI-02 own provider profiles.
- FND-02 / warp-qn1be (network-isolation audit) supply the egress method used for AC-7.
- UI-01 owns block rendering polish and the approval card.
- Upstream fork survey (`docs/reports/fork-feature-candidates.md`) found no fork with a native Goose ACP client.

## Decisions (recommended options accepted 2026-12-16)
- **Still open:** minimum supported Goose version (verify at pinned version; record once tested).
- Discover installed Goose only (recommended, spec §5.7) vs optional verified bundle later (REL-02).
- Default Goose permission mode: "ask for everything" (recommended) vs Goose default.

## References
- Consolidated spec §1, §5.2, §6.2 (Goose row), §7.1, §11.
- Goose: https://github.com/aaif-goose/goose, ACP docs https://goose-docs.ai/docs/oi-kit/acp/ (verify `goose acp` at pinned version).
- Upstream #16839 (session/load fallback), missing on master.
