---
id: INT-01
title: Shared agent/session interfaces with Synth Code and orchestration projects
priority: P2
score: 5
effort: L
depends_on: [AGT-01, AGT-07]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [INT-01] Shared agent/session interfaces with Synth Code and orchestration projects

## Problem
Consolidated spec §5.7: Synth Code (the Zed fork, `synthet/zed`) and orchestration tools "may share
versioned ACP-facing session/event models", without a mandatory distributed service and without forcing
terminal sessions through an orchestration framework. A user running 5-15 agent sessions across Synth Term
and Synth Code cannot see them in one place today.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Design only: shared `AgentSession` model (kinds Native / Acp / TerminalThread / WarpCli; status mapping from `CLIAgentSessionStatus` and OSC 777 events), correlation by worktree/cwd | `docs/zed-warp/agent-session.md` |
| Exists | Design only: "Level 2" bridge: Synth Term exports sessions over its local control plane; Synth Code polls or uses MCP; explicitly **no** third `~/.devsessions` daemon | `docs/zed-warp/level-2.md`, `docs/zed-warp/surfaces/local-control.md`, `docs/zed-warp/README.md` |
| Exists | Local control plane: protocol, catalog, discovery, auth | `crates/local_control/src/catalog.rs`, `crates/local_control/src/auth.rs`, `app/src/local_control/mod.rs` |
| Conflict | Not shipped in OSS: Cargo feature `warp_control_cli` is not in default features; publication is disabled on Windows (`local_control_publication_supported` = `cfg!(not(target_os = "windows"))`) | `app/Cargo.toml`, `app/src/features.rs`, `app/src/local_control/mod.rs` |
| Exists | Session source data: `CLIAgentSession`, `CLIAgentSessionStatus`, OSC 777 v1 parser | `app/src/terminal/cli_agent_sessions/mod.rs`, `app/src/terminal/cli_agent_sessions/event/v1.rs` |
| Missing | Any `agent.session.*` catalog action | `crates/local_control/src/catalog.rs` |
| Missing | Synth Code side: OSC 777 parsing for Terminal Threads (Phase A) — no `warp://cli-agent` handling found in `(Zed) crates/terminal` | `docs/zed-warp/phase-a-status.md` |
| Conflict | Naming drift: Synth Code already uses `synthcode://` (`(Zed) crates/zed/src/zed/open_listener.rs`, `(Zed) crates/client/src/zed_urls.rs`); `docs/zed-warp/level-2.md` still says `synthzed://` and `warposs://` — SYNTH-TERM rename scope | `docs/zed-warp/level-2.md` |

## Proposed change
Spike, then one coarse PR.
1. **Spike (timebox 2 days):** decide host model with the owner — Level 2 (Synth Term exports, Synth Code
   consumes) vs Phase A only (Synth Code parses OSC 777 itself and Level 2 is skipped, as
   `docs/zed-warp/README.md` allows). Output: a decision note in `docs/zed-warp/` plus a versioned JSON
   schema `AgentSession v1` (new, `docs/zed-warp/agent-session.schema.json`).
2. If Level 2 wins: add read-only `agent.session.list` / `agent.session.inspect` to
   `crates/local_control/src/catalog.rs`, built from `CLIAgentSession` and (after AGT-01) native sessions;
   gated by the existing Scripting setting. Windows needs a named-pipe broker first — separate task, owner to
   confirm, because it changes the auth surface.
3. Orchestration projects (agent-flow, agent-swarm) consume the same JSON; no orchestration code in Synth Term.

## Scope / non-goals
- In: schema, decision, read-only export.
- Out: control actions from Synth Code (focus/send input), shared UI widgets, copying AGPL Warp code into the
  GPL Zed tree (`docs/zed-warp/licenses.md`: reimplement protocols), any daemon.

## Acceptance criteria
- **INT-01/AC-1**: The spike shall record a Level 2 vs Phase-A-only decision with the owner's sign-off.
- **INT-01/AC-2**: Where Level 2 is chosen and Scripting is enabled, `agent.session.list` shall return every CLI-agent and native session as `AgentSession v1` JSON.
- **INT-01/AC-3**: While Scripting is disabled, the local control server shall refuse `agent.session.*` requests.
- **INT-01/AC-4**: The `AgentSession v1` schema shall carry a version field.
- **INT-01/AC-5**: If a consumer receives an unknown major schema version, the consumer shall reject the payload.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Blocked until a Windows broker exists; spike documents it. |
| macOS | `cargo nextest run -p local_control` and `cargo nextest run -p warp -E 'test(local_control)'` with a fixture session list; schema validation test. |
| Linux | Same. |

## Security / license review
- Exposes cwd, branch and last query to local processes holding a control token; keep owner-only discovery and action-scoped bearer (`crates/local_control/src/auth.rs`).
- AGPL (Synth Term) vs GPL (Synth Code): share a schema/protocol, never source (`docs/zed-warp/licenses.md`).

## Overlaps and existing work
- AGT-01 (normalized events) and AGT-07 (local subagents/orchestration bridge) are inputs.
- SYNTH-TERM rename epic owns scheme/identifier changes in `docs/zed-warp/*` (`synthterm://`).
- `synthet/zed` tracker has its own tickets; file the Synth Code side there.

## Decisions (recommended options accepted 2026-12-16)
- Level 2 vs Phase A only (recommendation: Phase A first; Level 2 only if Synth Term stays an agent host).
- **Still open:** turn on `warp_control_cli` in OSS default features (needed for Level 2).

## References
- Consolidated spec §5.7, §4 diagram; `docs/zed-warp/*`.
