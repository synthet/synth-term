---
id: TRM-02
title: SSH host manager, keychain, host/session profiles and tmux reconnect
priority: P1
score: 8
effort: L
depends_on: [SEC-01, PST-01]
milestone: M3
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [TRM-02] SSH host manager, keychain, host/session profiles and tmux reconnect

## Problem
Synth Term has no list of SSH hosts. Users type `ssh <alias>` and Synth Term only recognises the
command after the fact. Source spec §5.6 asks for the following:
- import and read `~/.ssh/config`;
- user aliases and groups, with search and a command-palette entry;
- host-key verification and keychain integration;
- tmux attach.

All of this has to respect the existing SSH configuration, never store passphrases in plaintext and
never rewrite the config without confirmation.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Missing | Any `~/.ssh/config` or `known_hosts` reader. A repo-wide search finds neither outside the new roadmap spec | — |
| Exists | Detects and parses an interactive `ssh` command typed in a pane (for Warpify) | `app/src/terminal/ssh/util.rs` `parse_interactive_ssh_command`, `SshWarpifyCommand` |
| Exists | SSH Warpify settings: hosts denylist (regex), enable flag, extension install mode | `app/src/terminal/warpify/settings.rs` `SshHostsDenylist`, `EnableSshWarpification`, `SshExtensionInstallModeSetting`; UI in `app/src/settings_view/warpify_page.rs` |
| Conflict | The tmux SSH wrapper is deprecated in favour of the remote-server extension | `app/src/terminal/warpify/settings.rs` `UseSshTmuxWrapper`; `app/src/terminal/view/ssh_tmux_deprecation_banner.rs` |
| Partial | The remote-server extension (ControlMaster transport) is `cfg(not(windows))`, so **Windows has no reconnect path at all** today | `crates/warp_features/src/lib.rs` `SshRemoteServer`; `crates/remote_server/src/ssh.rs` `ssh_args` |
| Exists | The cloud-agent worker-slug picker. It is not an SSH host list and is not reusable here | `app/src/ai/blocklist/inline_action/host_picker.rs` |
| Exists | Secure storage for secrets: DPAPI per-user files on Windows, Keychain on macOS, Secret Service on Linux | `crates/warpui_extras/src/secure_storage/windows.rs`, `crates/warpui_extras/src/secure_storage/mac.rs`, `crates/warpui_extras/src/secure_storage/linux.rs` |
| Exists | External reference: the Zap fork has an SSH host manager with tmux (its ssh_manager module and the warp_ssh_manager dependency, per the survey), AGPL-compatible, marked "consider" | `docs/reports/fork-feature-candidates.md` |

## Proposed change
1. **Read-only SSH config model.** Add `app/src/ssh_hosts/` (new):
   - `SshConfigSource` parses `~/.ssh/config` (plus `%USERPROFILE%\.ssh\config` on Windows,
     which is the same path) and its `Include` files.
   - It extracts `Host` patterns that have no wildcard, `HostName`, `User`, `Port` and
     `ProxyJump`, for display only.
   - Either evaluate an existing parser crate under `cargo deny`, or write a minimal tokenizer
     (owner accepted).
   - The parser never writes. Connecting always runs the system `ssh <alias>`, so OpenSSH applies
     the real config.
2. **Host manager model and UI.** `SshHostsModel`:
   - It merges config hosts with Synth-owned metadata: alias display name, groups, a favourite
     flag, and an optional tmux session name. The metadata is stored in settings or SQLite, never
     in `~/.ssh/config`.
   - A left-panel or palette list with search, "Connect in new tab" and "Connect in split", using
     the settings and page patterns of the gui-settings-ui skill.
   - Drag-and-drop grouping is optional.
3. **Profiles.** A host profile is an alias plus a startup command (for example
   `tmux new-session -A -s <name>`, verify at pinned tmux version) and an optional cwd. A session profile is a host profile bound
   to a launch config (PST-03). The argv is typed: `ssh -t <alias> -- <cmd...>` (verify at pinned OpenSSH version).
4. **Credentials and host keys.**
   - Delegate to OpenSSH and ssh-agent (Windows OpenSSH agent service, macOS Keychain-backed agent,
     Linux agent). Synth Term stores no private keys and no passphrases.
   - Optional "remember passphrase" goes only through the agent (`ssh-add`), never Synth storage
     (owner accepted).
   - Host-key prompts appear in the terminal from OpenSSH itself. Synth Term never adds
     `StrictHostKeyChecking=no` or `UserKnownHostsFile=/dev/null`.
5. **Reconnect.** For tmux profiles, a "Reconnect" action on a dropped pane re-runs the profile
   argv. Durable host affinity and restore are PST-05.

## Scope / non-goals
- In scope: a read-only config import, Synth-owned grouping metadata, connect actions, tmux
  profiles, and Windows OpenSSH validation.
- Not in scope:
  - Editing `~/.ssh/config`. Only a future "open in editor" action is allowed.
  - A built-in SSH client library.
  - Storing keys.
  - Porting the remote-server binary to Windows.
- Zap code is a reference only. Any port follows the AGPL notice rules and the fork registry
  (SYNTH-TERM T-1).

## Acceptance criteria
- **TRM-02/AC-1**: When `~/.ssh/config` defines concrete `Host` entries, including entries in
  `Include` files, Synth Term shall list each one with its HostName, User and Port.
- **TRM-02/AC-2**: Synth Term shall never write to `~/.ssh/config` or `known_hosts`, as checked by
  a test that verifies the files' hash and mtime after every host-manager action.
- **TRM-02/AC-3**: When the user searches the host manager or the command palette, Synth Term shall
  match hosts by alias, HostName or group.
- **TRM-02/AC-4**: When the user connects to a host, Synth Term shall run the system `ssh` with
  that alias as typed argv in a new tab or split.
- **TRM-02/AC-5**: Synth Term shall not store SSH private keys or passphrases in its settings,
  SQLite or secure storage.
- **TRM-02/AC-6**: Synth Term shall not pass any option that disables host-key checking when it
  starts `ssh`.
- **TRM-02/AC-7**: When the user connects with a tmux profile, Synth Term shall attach to or create
  the named remote tmux session.
- **TRM-02/AC-8**: When the user reconnects a dropped tmux-profile pane on Windows 11 with the
  built-in OpenSSH client, Synth Term shall reattach the same remote session.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | The built-in OpenSSH client against a Linux VM: import, connect, tmux profile, network drop, reconnect; ssh-agent service on and off |
| macOS | The same; a Keychain-backed agent passphrase |
| Linux | The same; `Include` with a glob (verify the OpenSSH glob semantics at the pinned version) |
| All | `cargo nextest run -p warp -E 'test(ssh_hosts)'`: parser fixtures (Include, Match blocks skipped, wildcards skipped, CRLF); argv builder table; a no-write check on fixture files |

## Security / license review
- The config parser handles untrusted file content. It must not crash and must not execute
  `ProxyCommand` or `Match exec`. Those are displayed, never run, by Synth Term.
- Credentials stay with OpenSSH and the agent.
- License: a parser crate must pass `cargo deny` (`deny.toml`). A Zap port needs per-file notices.

## Overlaps and existing work
- SEC-01: the secure-storage policy (DPAPI is user-scoped; spec.md §9).
- PST-01: profiles persist alongside snapshots.
- PST-05: durable remote execution and host affinity.
- LOCAL-FIRST-CLEANUP T-2 (`warp-qn1be`): its network audit includes the SSH flow, so reuse its
  capture.
- The UI audit names the Warpify page copy ("Warp-owned ControlMaster")
  (`docs/reports/synth-term-ui-audit-2026-11-26.md`);
  wording belongs to SYNTH-TERM T-9.

## Decisions (recommended options accepted 2026-12-16)
- **Parser:** recommend a minimal fork-owned parser. Alternative: a crate, if one passes deny and
  supports `Include`.
- **Panel placement:** recommend the left panel plus the palette. Alternative: palette only.
- **Passphrase help:** recommend leaving it to the agent only.

## References
- Source spec §5.6, §6 (Zap SSH manager), §6.1 item 4.
- `docs/reports/fork-feature-candidates.md`.
