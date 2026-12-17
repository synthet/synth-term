---
id: AGT-07
title: Local subagents, structured task queue and orchestration bridge
priority: P2
score: 6
effort: L
depends_on: [AGT-03, AGT-05, PST-02]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-07] Local subagents, structured task queue and orchestration bridge

## Problem
Backlog §3 lists local subagents and a structured task queue; §5.7 says orchestration tools may share
versioned ACP-facing session/event models but must not become a mandatory service, and autonomous runtimes
(Hermes, OpenClaw) stay optional. Upstream's multi-agent orchestration exists, but every child is a server
task, so it is unusable without Warp's backend.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Server-coupled | Local Oz children: "Creates the server task row shared by the GUI hidden-pane and TUI background-session launch paths" (uses `ServerApiProvider` / `AIClient`) | `app/src/ai/blocklist/child_agent_launch.rs` |
| Server-coupled | Child event streaming via `ServerApiAgentEventSource` and `ServerApi` | `app/src/ai/blocklist/orchestration_event_streamer.rs` |
| Exists (PTY) | Local Claude/Codex/OpenCode child panes started off-screen with `build_local_*_child_command`; requires bash/zsh/fish (PowerShell rejected); imports `AIClient` | `app/src/pane_group/pane/local_harness_launch.rs` `prepare_local_harness_child_launch`, `validate_local_harness_shell` |
| Gated | `LocalClaudeCodexChildHarnesses` (re-enables local children), `MultiLevelOrchestration`; `OrchestrationLaunchModal` is in `CLOUD_AGENT_FEATURES` | `crates/warp_features/src/lib.rs`; `crates/warp_core/src/channel/state.rs` |
| Exists | Start-agent tool execution model for the built-in agent | `app/src/ai/blocklist/action_model/execute/start_agent.rs` `StartAgentRequest`, `StartAgentExecutor` |
| Exists | Topology / child tracking UI models | `app/src/ai/blocklist/orchestration_topology.rs`, `orchestration_child_tracker.rs`; `app/src/ai/orchestration/` |
| Missing | Local task queue, local child identity, any bridge to external orchestrators | — |

## Proposed change
Spike first, then one prototype PR; no commitment to the full design until the spike decision.
1. **Spike** (timebox 3 days): map which orchestration models (`orchestration_topology.rs`,
   `orchestration_child_tracker.rs`, `StartAgentExecutor`) can be fed by local events instead of
   `ServerApiAgentEventSource`; decide the task-queue store (existing SQLite with a new table under PST-01's schema
   versioning, recommended) and the child identity (local UUID + parent conversation id).
2. **Prototype**: a `LocalTaskQueue` (`app/src/ai/local_agents/tasks.rs` (new)) with states queued → running →
   done/failed/cancelled; "Run as subagent" spawns a hidden-pane `LocalAcpRunner` (AGT-02) per task, inheriting the
   parent's trust scope and MCP profile (AGT-05) but **never** broader permissions; results posted back to the parent
   conversation as a summary block. Concurrency cap: 2 for the spike (owner accepted).
3. **Bridge** (optional, off by default): a narrow export/import of queue items as JSON (task id, prompt, cwd, status,
   result summary) so external tools (agent-flow, Synth Code via INT-01) can read or enqueue work. No network listener
   in this item.

## Scope / non-goals
- In: spike decision doc, local queue prototype, hidden-pane subagents over ACP, file-based bridge format.
- Not: reviving Oz/server orchestration, Hermes/OpenClaw as required components, a daemon (PST-04), remote control (INT-02).

## Acceptance criteria
- **AGT-07/AC-1**: When the user runs a task as a local subagent, Synth Term shall start it without creating any server task or calling `ServerApi`.
- **AGT-07/AC-2**: A local subagent shall not receive a trust scope, MCP server or approval grant that its parent session lacks.
- **AGT-07/AC-3**: When the number of running subagents reaches the configured cap, Synth Term shall keep further tasks queued until a slot frees.
- **AGT-07/AC-4**: When a subagent finishes, fails or is cancelled, the parent conversation shall show its final status and summary.
- **AGT-07/AC-5**: While the orchestration bridge is disabled, Synth Term shall not read or write any bridge file.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp -E 'test(local_agents) and test(tasks)'` with two `fake_agent.mjs` children; verify PowerShell default shell works (no `validate_local_harness_shell` path) |
| macOS | same |
| Linux | same, in CI |

## Security / license review
Privilege inheritance is the main risk: tests for AC-2 are required before the prototype merges. Bridge files are
untrusted input (validate schema, cap size).

## Overlaps and existing work
- INT-01 (shared session interfaces with Synth Code) consumes the bridge format; keep the format there versioned.
- agent-flow (external tracker) is a possible bridge client; no dependency on it.
- PST-02 provides descriptors so subagent sessions can be resumed.

## Decisions (recommended options accepted 2026-12-16)
- Is this needed before M4 usage evidence exists (spec §7 M4: "select features based on usage")? Recommendation: spike only until then.
- Queue in existing SQLite (recommended) vs a separate file.

## References
- Consolidated spec §3 (AGT-07 row), §5.7 (orchestration bullet), §6.2 (Hermes, OpenClaw rows), §7 M4.
