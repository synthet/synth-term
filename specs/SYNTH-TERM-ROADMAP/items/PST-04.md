---
id: PST-04
title: Optional local detached daemon to survive UI closure
priority: P2
score: 6
effort: XL
depends_on: [PST-01, PST-02, SEC-01]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [PST-04] Optional local detached daemon to survive UI closure

## Problem
Closing the Synth Term window or quitting the app ends the terminals and agents running in it, or
on Windows leaves them orphaned with nothing able to reattach. Source spec §5.5 level C ("keep live
execution while the UI exits") is an optional P2. §9 warns that a daemon can turn into a second
product, so the trust and lifecycle model must come before any code.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Missing | A local session daemon. PTYs are owned by the GUI process | `crates/warp_terminal/src/local_tty/windows/mod.rs`, `crates/warp_terminal/src/local_tty/windows/conpty_api.rs` |
| Conflict | On Windows, shells spawn with `CREATE_BREAKAWAY_FROM_JOB`, so a shell and its children outlive Warp. They are orphans with no ConPTY reattach, not detached sessions | `crates/warp_terminal/src/local_tty/windows/mod.rs`; `docs/reports/windows-prompt-chip-processes-2026-10-26.md` |
| Exists | Pattern: a remote-server daemon: a hidden `RemoteServerDaemon` worker command, a Unix-socket listener with `0o600`, an exit after a grace period with no connections, and an owner-only SQLite scope | `app/src/remote_server/unix/mod.rs` `run_daemon`; `app/src/remote_server/mod.rs` (non-unix `run_daemon` stub); `crates/warp_cli/src/lib.rs` `RemoteServerIdentityArgs`; `app/src/persistence/sqlite.rs` `PersistenceScope::RemoteServerDaemon`, `ensure_owner_only_dir` |
| Partial | That daemon is unix-only, and `FeatureFlag::SshRemoteServer` is `cfg(not(windows))` | `crates/warp_features/src/lib.rs` |
| Exists | Pattern: local control of a running app: discovery records, scoped credentials and a versioned protocol shared with the `warpctrl` CLI | `crates/local_control/src/lib.rs`; `app/src/local_control/mod.rs` |
| Exists | Process-tree ownership on Windows | `crates/command/src/windows.rs` `ProcessTreeJob`, `init` (kill-on-close app job) |
| Exists | Reference: self-hosted remote control keeps sessions in memory only ("Persisting sessions across server restarts" is a non-goal) | `specs/self-hosted-remote-control/PRODUCT.md` |

## Proposed change
This is a design gate followed by a feature-flagged prototype. Nothing ships by default.

1. **Design doc** at `specs/SYNTH-TERM-ROADMAP/PST-04-daemon-design.md` (new). It covers:
   - **Ownership:** the daemon owns the PTY/ConPTY, the agent child processes (through
     `ProcessTreeJob` on Windows and process groups on Unix) and the session store. The GUI is a
     client.
   - **IPC:** a Windows named pipe with a DACL for the current user SID; on Unix, a socket with
     `0o600` in an owner-only dir. Reuse `local_control` envelopes, `PROTOCOL_VERSION` and
     scoped credentials rather than inventing a protocol (owner accepted).
   - **Lifecycle:**
     - Start on demand when the user marks a pane or tab "Keep running after close".
     - The daemon exits when it holds no detached sessions.
     - Explicit list and terminate controls.
     - After a reboot, every session is marked interrupted (level D is not promised).
   - **Trust:**
     - No network listener.
     - No remote access; that is INT-02.
     - Secrets come from SEC-01 secure storage and are passed only into the child env scope.
   - **Upstream conflict surface:** keep the daemon in fork-owned modules and register it with
     SYNTH-TERM T-1.
2. **Prototype** behind a new local-only flag (for example `DetachedSessions`, via the
   add-feature-flag skill):
   - one detached terminal pane;
   - reattach after the app restarts;
   - a terminate control;
   - Windows first.

## Scope / non-goals
- In scope: design, threat model, a Windows prototype and lifecycle tests.
- Not in scope:
  - Surviving a reboot (PST-06).
  - Remote control (INT-02).
  - Replacing the PTY layer for panes that are not detached.

## Acceptance criteria
- **PST-04/AC-1**: Before any prototype merges, the owner shall approve a design doc that defines
  process ownership, IPC authentication, start and stop rules and reboot behaviour.
- **PST-04/AC-2**: While a pane is marked detached and the UI exits, the daemon shall keep the pane's
  shell and its child processes running.
- **PST-04/AC-3**: When the UI starts again, Synth Term shall list the detached sessions and reattach
  a selected one with output produced while it was detached.
- **PST-04/AC-4**: When the user terminates a detached session, the daemon shall end its whole
  process tree and then exit if no detached sessions remain.
- **PST-04/AC-5**: The daemon IPC endpoint shall accept connections only from the same OS user.
- **PST-04/AC-6**: When the machine reboots, Synth Term shall mark every detached session
  interrupted instead of claiming it survived.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Prototype: detach, quit, relaunch, reattach; terminate, then check the job's `active_process_count` is 0; a second-user pipe open is denied |
| macOS | After the Windows prototype: the same flow over a Unix socket |
| Linux | The same as macOS; check `0o600` and owner-only dir |
| All | Lifecycle unit tests on the daemon state machine; a fuzz test of the IPC envelopes, reusing `crates/local_control` protocol tests |

## Security / license review
- The daemon is a long-lived local privilege surface:
  - same-user ACLs only;
  - no TCP;
  - no auto-start at login unless the user opts in;
  - logs redact secrets.
- Threat-model the scoped credentials in `local_control` before reusing them.
- No new third-party code is expected.

## Overlaps and existing work
- INT-02 builds remote control on top of this and must not open a network path into the daemon.
- PST-05: the remote counterpart.
- TRM-01: process ownership rules. The daemon must not weaken kill-on-close for non-detached
  children.
- `specs/self-hosted-remote-control`: separate scope; sessions there are not persisted.
- Herdr: the background runtime concept, reference only.

## Decisions (recommended options accepted 2026-12-16)
- **Whether to build it at all:** recommend deferring until there is usage evidence (source §9).
- **IPC:** recommend reusing the `local_control` protocol. Alternative: a dedicated protobuf like
  `crates/remote_server/proto`.
- **Per-pane or global detach:** recommend per-pane opt-in.

## References
- Source spec §5.5 (level C), §8 "Remote/daemon", §9 (daemon risk).
- `app/src/remote_server/unix/mod.rs` (pattern).
