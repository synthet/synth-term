---
id: MCP-07
title: Stage commands without submitting them
priority: P1
effort: M
milestone: M2
depends_on: [MCP-01, MCP-06]
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-07] Stage commands without submitting them

## Problem

A user may want an agent to prepare a command for inspection. Sending even a
single character directly to an interactive application can authorize an action.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Exists | `InputInsert` and `InputReplace` accept text | `crates/local_control/src/catalog.rs` |
| Exists | `input_text` resolves a terminal, `validate_staged_input_text` rejects control characters | `app/src/local_control/handlers/app_state.rs` |
| Separate responsibility | `observe_ctrl_c_write` participates in CLI status changes | `app/src/terminal/cli_agent_sessions/mod.rs` |

## Proposed change

### Staging contract

Offer `synth_input_stage` with required instance, pane, session reference,
mode and text. Mode is insert or replace. Require the stage grant. Reject
unknown fields including submit, escape sequences, CR, LF, C0/C1 controls,
Unicode line separators and bidi override characters. Limit text to 4 KiB.
Return only target identity, changed flag and a fresh opaque draft revision.

Use a negotiated `input.stage_checked` action to bind the expected draft
revision, pane and session at the bridge. Preserve legacy request shapes.
Reuse existing validation and insertion semantics only when the destination
is a local editable shell draft. Deny TUI, running-command, password, remote,
shared, agent-prompt and ambiguous states. A missing proof of editability
means no write.

Read the draft revision from an authorized pane inspection without exposing
draft contents. Compare it in the same UI update that applies the edit. On
conflict return a refresh instruction and keep the user's text. Replacing a
nonempty draft requires a local preview and acceptance. Recheck the revision
after any user interaction. Mark staged text visibly and leave submission
to the user. Never use simulated keys or a PTY fallback.

### Deferred execution boundary

The proposed `synth_terminal_send_input` and `synth_terminal_send_signal` are
excluded from v1 schemas, broker permissions, resources and dispatch. An
agent-supplied confirmation boolean cannot prove human intent. Treat Enter,
Ctrl-C, Ctrl-D, Escape and text-only PTY writes as execution.

Before another release considers execution, require an independent threat
review and a local approval bound to one operation, exact payload, instance,
session generation and expiry. Manual activity invalidates it. Recheck those
conditions on the UI thread immediately before writing. Keep the existing
Ctrl-C observer in the normal write path and prevent duplicate events.
Do not create any execution grant as part of this project.

## Acceptance criteria

- **MCP-07/AC-1** A valid staged edit shall produce one visible draft change and zero PTY bytes.
- **MCP-07/AC-2** A changed draft, session or disallowed target shall prevent the edit.
- **MCP-07/AC-3** The server shall reject controls, submit flags and oversized input without echoing them.
- **MCP-07/AC-4** The released surface shall contain no raw PTY or signal operation.

## Test plan

| Fixture | Expected result |
|---|---|
| Type while an MCP request is queued | Revision conflict, user's draft preserved. |
| Replace a nonempty draft and decline locally | No change. |
| TUI, prompt, stale session or injected control | No draft edit and no PTY bytes. |
| Insert valid text into a shell draft | Visible single edit, zero submissions. |
| Request a signal over MCP or local control | Action unavailable. |

## Security and scope

Staging is still a mutation. Exclude text from audit, telemetry, errors and
responses. Make the origin visible even when the draft was initially empty.

## Existing work and owner decision

The local tracker assigns the PTY write counter to warp-i9ils and the remote
answer gate to warp-m0pj2. Reuse their design review if execution is revisited.
Owner to confirm staging-only scope before any implementation.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
