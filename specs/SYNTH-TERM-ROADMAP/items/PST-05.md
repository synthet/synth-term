---
id: PST-05
title: Remote durable execution / reconnect; explicit host affinity
priority: P2
score: 6
effort: L–XL
depends_on: [TRM-02, PST-02]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [PST-05] Remote durable execution / reconnect; explicit host affinity

## Problem
A long task on a remote host can only survive a local reboot or a network drop if it runs under a
supervisor on that host, and Synth Term reconnects to it on purpose. Source spec §5.5 level D says
"remote unaffected host (P2)", and §5.6 says tmux reconnect must restore a live session "only on an
unaffected host". Today Synth Term has no durable remote path on Windows and only a short reconnect
loop elsewhere.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | A remote-server SSH extension with a ControlMaster transport and a reconnect loop (`MAX_RECONNECT_ATTEMPTS = 2`, `RECONNECT_DELAY` 2 s, `is_reconnectable`) | `crates/remote_server/src/manager.rs`, `crates/remote_server/src/transport.rs`, `crates/remote_server/src/ssh.rs` `ssh_args` |
| Partial | That extension is `cfg(not(windows))` in both the dogfood and release flag lists ("Remote server binary is not yet supported on Windows") | `crates/warp_features/src/lib.rs` `SshRemoteServer` |
| Partial | The remote daemon survives client disconnects for a grace period only; it is not a job supervisor | `app/src/remote_server/unix/mod.rs` `run_daemon` |
| Conflict | The tmux SSH wrapper is deprecated in favour of the remote server, and a deprecation banner is shown | `app/src/terminal/warpify/settings.rs` `UseSshTmuxWrapper`, `SshTmuxDeprecationNoticePending`; `app/src/terminal/view/ssh_tmux_deprecation_banner.rs` |
| Missing | A host-affinity record per pane or descriptor, a remote job list, and "this host was unreachable" restore states | — |

## Proposed change
One coarse task, done after TRM-02 (host profiles) and PST-02 (descriptors).

1. **Host affinity.** `execution_context` in the PST-02 descriptor stores the TRM-02 host profile
   id (not raw ssh args). A restored pane bound to a host shows "Reconnect to <alias>" and never
   runs locally by mistake.
2. **Durable remote mode** per host profile: "attach to tmux session <name>", which works on any
   platform with system `ssh`. Synth Term runs `ssh -t <alias> tmux new-session -A -s <name>` as
   typed argv (flags to verify at the pinned OpenSSH and tmux versions). Reconnecting after a drop or a local reboot reattaches. Synth Term does not claim
   survival if the remote host rebooted; tmux reports a new session.
3. **Reconnect UX.**
   - The pane shows disconnected, reconnecting or failed states.
   - Backoff keeps the existing `MAX_RECONNECT_ATTEMPTS` constant for the remote-server path.
   - For tmux profiles, the retry is manual (owner accepted).
4. Leave the deprecated tmux **Warpify wrapper** alone. This is an explicit profile, not the
   wrapper ("unwire, don't delete").

## Scope / non-goals
- In scope: tmux-backed remote continuity on hosts that stay up, host affinity, and restore states.
- Not in scope:
  - Porting the remote-server binary to Windows clients (upstream's work, verify at pinned
    version).
  - Local reboot survival (PST-06).
  - Supervisors other than tmux, until someone asks for them.

## Acceptance criteria
- **PST-05/AC-1**: When a pane bound to a host profile is restored, Synth Term shall offer to
  reconnect to that host instead of starting a local shell in its place.
- **PST-05/AC-2**: When the user reconnects a tmux-backed pane after a network drop or a local
  reboot, Synth Term shall reattach the named remote tmux session if it still exists.
- **PST-05/AC-3**: If the remote session no longer exists, then Synth Term shall say so and offer a
  new session instead of implying the job survived.
- **PST-05/AC-4**: If the host is unreachable, then Synth Term shall keep the pane's local history
  and show a retry action.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Windows OpenSSH client to a Linux VM: start a long job in a tmux profile, pull the network, reconnect; reboot the local PC, reconnect |
| macOS | The same against the same VM; also the remote-server path with the drop-and-reconnect counter |
| Linux | The same; reboot the remote VM, which gives the AC-3 message |
| All | Unit: building the descriptor and profile binding; the argv builder produces no shell string |

## Security / license review
- Rely on OpenSSH for authentication and host keys (TRM-02).
- Never pass `StrictHostKeyChecking=no`; that string appears only in integration-test helpers
  (`app/src/integration_testing/subshell/util.rs`).
- Store no remote credentials.
- tmux runs on the remote host and is not shipped.

## Overlaps and existing work
- TRM-02: host profiles and `~/.ssh/config`.
- PST-02: descriptors.
- PST-04: the local daemon. Keep the remote and local designs consistent (same "interrupted"
  state).
- Upstream `crates/remote_server`: reuse its reconnect constants; don't fork its protocol.

## Decisions (recommended options accepted 2026-12-16)
- **tmux only, or also `zellij`/`screen`:** recommend tmux only.
- **Retry for tmux profiles:** recommend manual reconnect. Alternative: automatic with backoff.

## References
- Source spec §5.5 (level D), §5.6 (SSH and tmux), §8 "Remote/daemon".
