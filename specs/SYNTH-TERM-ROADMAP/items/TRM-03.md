---
id: TRM-03
title: CLI-agent toolbelt parity, notifications and terminal history restoration
priority: P1
score: 8
effort: M–L
depends_on: [PST-02]
milestone: M3
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [TRM-03] CLI-agent toolbelt parity, notifications and terminal history restoration

## Problem
CLI agents (Claude Code, Codex, OpenCode, Gemini, Goose and others) are the main agent path in
Synth Term until native ACP lands, and they stay supported afterwards (source spec §5.6). There
are three gaps:
- Support differs per agent and per build flag.
- The Windows Claude hooks show a permanent "update plugin" chip.
- After a restart, a pane that was running an agent loses the agent's output and identity.

The spec asks for structured notifications, per-agent history and session state, and "no false
claims of native support".

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Event pipeline: OSC 777 `PluggableNotification` parsed into `CLIAgentEvent` (SessionStart, Stop, PermissionRequest and others), with per-agent handlers. Codex uses an OSC 9 fallback | `app/src/terminal/cli_agent_sessions/event/mod.rs`, `app/src/terminal/cli_agent_sessions/event/v1.rs`, `app/src/terminal/cli_agent_sessions/listener/mod.rs` (`CLIAgentSessionHandler::try_parse`) |
| Exists | Detection of 17+ agents by command name | `app/src/terminal/cli_agent.rs` `CLIAgent` |
| Partial | Plugin managers for Claude (always), Codex and OpenCode (`HOANotifications` plus a per-agent flag, both in the `app/Cargo.toml` default features) and Gemini (`GeminiNotifications` only in `DOGFOOD_FLAGS`, so off in OSS). Goose, Amp, Droid, Copilot, Pi, Hermes and the rest have none | `app/src/terminal/cli_agent_sessions/plugin_manager/mod.rs` `plugin_manager_for_with_shell`; `crates/warp_features/src/lib.rs` |
| Conflict | The Windows PowerShell hooks report plugin 2.2.0, below `MINIMUM_PLUGIN_VERSION` 2.4.0, so a permanent update chip appeared (fixed after the baseline by `warp-w211k`, PR #20) | `app/src/terminal/cli_agent_sessions/plugin_manager/claude.rs`; `scripts/claude-warp-hooks/on-session-start.ps1` |
| Exists | Notifications and toasts for CLI agents | `app/src/ai/agent_management/notifications/item.rs` `NotificationSourceAgent::CLI`; `app/src/ai/agent_management/notifications/toast_stack.rs` |
| Partial | Terminal history persists only **completed** blocks (`ModelEvent::SaveBlock(BlockCompleted)`), at most 100 per pane. A CLI agent that is still running at shutdown leaves no output in history | `app/src/pane_group/pane/terminal_pane.rs` (`SaveBlock` on block completed); `app/src/persistence/block_list.rs` `MAX_TERMINAL_BLOCKS_TO_PERSIST_PER_SESSION` |
| Missing | After a restore, a pane shows no record of which agent ran in it or its last status | `app/src/terminal/cli_agent_sessions/mod.rs` (in-memory only; PST-02 adds the descriptor) |
| Exists | The TUI publishes CLI agent OSC events too | `crates/warp_tui/src/cli_agent_osc_event_publisher.rs` |

## Proposed change
1. **`warp-w211k` (merged, PR #20):** `supports_update()` returns false on Windows. Covered, no new
   work.
2. **Capability matrix and honest chips.**
   - A table-driven `cli_agent_capabilities(agent, channel) -> {detects, notifications,
     session_id, resume, plugin_install}` (new, next to `app/src/terminal/cli_agent_sessions/plugin_manager/mod.rs`), derived from the
     same flags `plugin_manager_for_with_shell` uses.
   - Toolbar, plugin chips and the settings "CLI agents" page read it. An agent without
     notifications shows "Detected" only, never a plugin or install chip.
   - The matrix is published in `docs/features/` as the supported-agents list per release.
3. **Agent-aware history restore.**
   - When a pane with an `interrupted` PST-02 descriptor is restored, show a restored-agent header:
     the agent name, its last status, the time last seen and the session id (short), followed by
     the PST-02 resume prompt.
   - To keep output from a running agent, periodically checkpoint the scrollback of the active
     long-running block. Recommend every 60 s and on `is_session_ending()` (owner accepted;
     check the size cost against the 100-block cap).
   - Recovered output is marked "partial, captured before restart".
4. **Notification parity.**
   - Notifications for agents with plugins stay as they are.
   - For detected agents without plugins, offer only the generic "long-running command finished"
     notification. No status claims.

## Scope / non-goals
- In scope: the capability matrix, honest chips, restored-agent header, running-block checkpoint
  and the generic notification fallback.
- Not in scope:
  - Writing new plugins for Goose or others (AGT-04/06 native paths).
  - Gemini enablement in OSS (owner accepted).
  - Renaming user-visible strings, which is SYNTH-TERM T-9.

## Acceptance criteria
- **TRM-03/AC-1**: On Windows, the Claude plugin manager shall not show an update chip for the
  installed PowerShell hooks (`warp-w211k` AC-1).
- **TRM-03/AC-2**: Where an agent has no plugin manager in the running build, Synth Term shall show
  no install, update or rich-status UI for that agent.
- **TRM-03/AC-3**: The published supported-agents table shall match `cli_agent_capabilities` for
  the OSS build, as checked by a unit test that renders the table.
- **TRM-03/AC-4**: When a pane whose agent descriptor is `interrupted` is restored, Synth Term
  shall show the agent name, last status and last-seen time above the restored history.
- **TRM-03/AC-5**: While a CLI agent block is running, Synth Term shall checkpoint its output so
  that a restart after a force-kill or OS restart restores the output up to the last checkpoint,
  labelled partial.
- **TRM-03/AC-6**: When a detected agent without a plugin finishes a long-running block, Synth Term
  shall send only the generic command-finished notification.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Claude Code with PowerShell hooks: no update chip; reboot mid-run, check the restored header and partial output; Goose run: no plugin chip |
| macOS | Claude and Codex plugins; force-kill mid-run; OpenCode chip present only with its flag on |
| Linux | Unit and TUI tests |
| All | `cargo nextest run -p warp -E 'test(cli_agent_sessions) or test(plugin_manager) or test(block_list)'`; TUI render-to-lines test for the restored header (tui-testing skill) |

## Security / license review
- A checkpointed running-block output can contain secrets the agent printed. It goes into the same
  SQLite `blocks` table with the same retention, and `crates/secret_redaction` runs on export
  (PST-03).
- The capability matrix must not advertise remote or cloud features that are gated off in OSS.

## Overlaps and existing work
- `warp-w211k` covers AC-1, so no new ticket.
- LOCAL-FIRST-CLEANUP T-7 (`warp-i06tj`, done): capability-aware CLI-agent toolbar chips. Item 2 must
  extend that work, not duplicate it.
- SYNTH-TERM T-9: string renames in `app/src/terminal/cli_agent_sessions/`.
- PST-02: descriptors and the resume prompt.
- AGT-04: native Codex and Claude adapters will supersede the plugin path for those agents.

## Decisions (recommended options accepted 2026-12-16)
- **Checkpoint interval:** recommend 60 s plus at shutdown. Alternative: only at shutdown.
- **Gemini plugin in OSS:** recommend leaving it off until it is verified.

## References
- Source spec §5.6 ("preserve existing CLI-agent recognition and toolbelt"), §6 (Zap CLI history
  fixes, Herdr).
- `warp-w211k`, `warp-i06tj`.
