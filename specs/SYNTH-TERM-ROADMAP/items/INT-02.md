---
id: INT-02
title: Synth Term Remote, optional self-hosted remote control
priority: P2
score: 5
effort: XL
depends_on: [PST-04, SEC-01]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [INT-02] Synth Term Remote, optional self-hosted remote control

## Problem
Consolidated spec §5.7 last bullet: Synth Term Remote is a distinct, opt-in integration with self-hosted or
explicitly chosen transport, strong authentication, encrypted channels, scoped capabilities, session
revocation, device trust and an audit trail; no unauthenticated terminal control and no public exposure of
local inference. **Most of the transport already shipped** (2026-11-05); what remains is hardening the
security model the spec asks for and closing the verification report's open bugs.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Client side: env-configured self-hosted sharing (`SYNTH_WARP_REMOTE_CONTROL_URL`, `_TOKEN`, `_ALL_TERMINALS`, `_HOST_LABEL`); Warp-hosted URLs rejected in `apply_remote_control_override`; bearer header attached only for self-hosted servers | `app/src/bin/oss.rs` (`apply_remote_control_override`), `app/src/terminal/shared_session/self_hosted.rs` (`is_enabled`, `share_all_terminals`, `connect_headers`, `web_join_link`) |
| Exists | Channel predicate `self_hosted_remote_control_enabled_for` (OSS and non-Warp URL); `HOARemoteControl` in `OSS_CONTROL_PLANE_FEATURES` | `crates/warp_core/src/channel/state.rs` |
| Exists | Server + PWA moved out of this repo to `synthet/warp-remote`, which **now redirects to `synthet/synth-term-remote`** (GitHub, checked 2026-11-27); adds a Windows tray app, `synthet/synth-term-remote:examples/fake_sharer.rs` and `synthet/synth-term-remote:web-tests/` Playwright regressions | `specs/self-hosted-remote-control/TECH.md`, `docs/guides/self-hosted-remote-control.md` (both still link `synthet/warp-remote`) |
| Partial | Verification: share without login and auth/origin probes verified; mid-command `idle` state, mouse reports in the command bar, blank `pwd`, `is_agent=false` reported not fixed at the time; AC4/AC5 not tested; no phone test. Report links to the old in-repo remote_control_server crate, which no longer exists here | `docs/reports/remote-control-verification-2026-11-05.md` |
| Missing | Spec §5.7 controls beyond one shared token: per-device credentials, revocation, audit trail, scoped (read-only vs input) capabilities per viewer beyond the server-wide `--viewer-role` | `specs/self-hosted-remote-control/PRODUCT.md` (Non-goals: multi-user, per-session ACLs) |
| Partial | Entry-point gating on a configured server | ticket warp-qbc4j (LOCAL-FIRST-CLEANUP T-4) |

## Proposed change
One coarse task in this repo plus server-repo work filed there:
1. **Re-verify on current master** (client) and in `synthet/synth-term-remote` (server): which report bugs are
   fixed, AC4/AC5 of the product spec, clipboard for AC3. Update the report rather than re-deriving it.
2. **Security model v2 (server repo, owner to confirm):** per-device tokens issued from the owner token,
   list/revoke devices, append-only audit log of joins and input events, viewer role per device. Filed and
   built in the server repo (AC-4, AC-5). The client change — sending a device token instead of the shared
   token (`self_hosted::connect_headers`) — is a follow-up only after the owner approves the design.
3. **Fix doc drift here:** repo links to `synthet/synth-term-remote`; stale remote_control_server crate
   paths in the report marked historical. Env-var/product renames (`SYNTH_WARP_*` → Synth Term names) stay
   with the SYNTH-TERM rename epic.
4. **Dependency note:** the backlog lists PST-04 (detached daemon) as a prerequisite; the shipped design shares
   panes of the running app and does not need it. Recommend dropping that edge (owner accepted); keep
   SEC-01.

## Scope / non-goals
- In: verification, security model hardening, docs drift.
- Out: native mobile app, multi-user/teams, relaying local inference, a hosted service, the identity rename.

## Acceptance criteria
- **INT-02/AC-1**: If `SYNTH_WARP_REMOTE_CONTROL_URL` is unset, the OSS build shall show no session-sharing entry point.
- **INT-02/AC-2**: If `SYNTH_WARP_REMOTE_CONTROL_URL` names a Warp-hosted host, the client shall refuse to connect.
- **INT-02/AC-3**: When a terminal is shared while a command is running, the web viewer shall route keystrokes to the running program.
- **INT-02/AC-4**: (server repo, owner to confirm) When the owner revokes a device, the server shall close that device's sockets and refuse its token.
- **INT-02/AC-5**: (server repo, owner to confirm) The server shall append each viewer join and each input event to an audit log with device id and time.
- **INT-02/AC-6**: The client shall attach a remote-control credential only to the configured self-hosted host.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp_core -E 'test(self_hosted)'`; `cargo nextest run -p warp -E 'test(shared_session)'`; server repo `cargo nextest run` + `web-tests` Playwright regressions; tray app smoke. |
| macOS | Same client tests; phone test over LAN with TLS proxy per the guide. |
| Linux | Same client tests; server under a reverse proxy; revoke/audit tests in the server repo. |

## Security / license review
- Shared token over plain `ws://` on a LAN can be sniffed and grants input to every shared terminal (report §"Phone test"); require TLS outside loopback/tailnet in docs, consider refusing `ws://` for non-private hosts.
- Remote input reaches CLI agents waiting for approval — the approval decision is remote code execution by design; audit log is mandatory before recommending it.
- Server is AGPL-3.0 (`LICENSE-AGPL` in the server repo); vendored xterm.js is MIT.

## Overlaps and existing work
- warp-qbc4j (T-4) gates sharing entry points — reuse the `can_create_shared_sessions()` predicate that ticket adds (not on master yet).
- SYNTH-TERM rename epic owns env-var and product-name changes.
- Server-repo work belongs in that repo's tracker; do not file it here.
- Fork survey: omw Tailscale remote control — skip (`docs/reports/fork-feature-candidates.md`).

## Decisions (recommended options accepted 2026-12-16)
- Drop the PST-04 dependency (recommended).
- **Still open:** per-device tokens vs keep one shared token plus TLS-only (cheaper, weaker revocation).

## References
- Consolidated spec §5.7, §8 "Remote/daemon"; `specs/self-hosted-remote-control/PRODUCT.md`, `specs/self-hosted-remote-control/TECH.md`; `docs/guides/self-hosted-remote-control.md`; `docs/reports/remote-control-verification-2026-11-05.md`.
