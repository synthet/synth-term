---
id: TRM-01
title: Investigate/fix Windows PowerShell and ConPTY lifecycle leaks
priority: P0
score: 9
effort: M–L
depends_on: [FND-01]
milestone: M1
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [TRM-01] Investigate/fix Windows PowerShell and ConPTY lifecycle leaks

## Problem
On Windows, `pwsh.exe` processes built up while Warp ran and stayed after it exited. Two separate
observations exist; keep them apart:
- the user report quoted in source spec §5.6: about 202 `pwsh.exe` after about 38 h, roughly
  23 MB each, root cause unconfirmed;
- `docs/reports/windows-prompt-chip-processes-2026-10-26.md`: about 61 `pwsh.exe` still running
  after their Warp parent had exited, on host ZEPHYR, running git and `kubectl` chip commands.

The source spec asks for profiling of process ownership, chip cancellation and job objects, and for
stress and soak tests. It also requires that unrelated user processes are never killed.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | The app's job object has kill-on-close | `crates/command/src/windows.rs` `init` (`kill_children_on_close`, `assign_current_process`) |
| Exists | **Fixed in e1174267 (2026-11-08):** `LocalCommandExecutor` children stay in the app job (`stay_in_parent_job`), each command gets a nested `ProcessTreeJob`, and cancel calls `TerminateJobObject`. This makes the report's "`terminate_process_group` is empty on Windows" stale | `app/src/terminal/model/session/command_executor/local_command_executor.rs` (`ActiveProcessGroup`, `cancel_active_commands`); `crates/command/src/async.rs` `Command::stay_in_parent_job`; `crates/command/src/windows.rs` `ProcessTreeJob`; tests in `app/src/terminal/model/session/command_executor/local_command_executor_tests.rs`, `crates/command/src/windows_tests.rs` |
| Exists | **Fixed in 49214edb:** the Kubernetes chip is fingerprinted (`KubeconfigFiles`) and backs off on failure | `app/src/context_chips/mod.rs`, `app/src/context_chips/current_prompt.rs` |
| Exists | **Fixed in 1e727953:** git chips use `cmd.exe` variants in local PowerShell sessions and back off on failure | `app/src/context_chips/builtins.rs`, `app/src/context_chips/mod.rs` `git_shell_chip` |
| Exists | 262f41ad (2026-08-18) retries a spawn without breakaway when it is denied. It is a spawn-availability fix, **not** a leak fix | `crates/command/src/windows.rs` `has_breakaway`/`without_breakaway`; `crates/command/src/blocking.rs` `retrying_without_breakaway` |
| Partial | Shell-generator chips still have no timeout: `ChipRuntimePolicy::for_shell_generator` passes `None`, every built-in policy passes `None` (no precedent value), and a test asserts `None` | `app/src/context_chips/context_chip.rs`; `app/src/context_chips/mod.rs`; `app/src/context_chips/current_prompt_tests.rs`; timeout plumbing exists in `app/src/context_chips/current_prompt.rs` `execute_session_command_with_timeout` |
| Partial | Every other `command::r#async::Command` and `command::blocking::Command` spawn still sets `CREATE_BREAKAWAY_FROM_JOB` by default; only `LocalCommandExecutor` opts out. That covers MCP servers, LSP, plugin installers and harness CLIs; no inventory exists | `crates/command/src/async.rs` `new_internal`; `crates/command/src/blocking.rs` |
| Conflict | Terminal shells keep breakaway on purpose, so a tab's shell and its children (agent CLIs, `uv`, `python`, MCP servers) outlive the window and Warp | `crates/warp_terminal/src/local_tty/windows/mod.rs` (the `CREATE_BREAKAWAY_FROM_JOB` comment) |
| Partial | Background-runtime shutdown uses `shutdown_background()`, which does not wait for `kill_on_drop` | `crates/warpui_core/src/async/native/executor.rs` |
| Missing | Stress and soak tests, and a re-measured process and handle count after the fixes | — |
| Conflict | `warp-k7h9k`: the full test suite kills the shells of a **separately running** Synth Term instance, which shows that process-tree termination can reach outside its owner | `warp-k7h9k` notes |

## Proposed change
1. **Re-measure and inventory (M0, no code).**
   - Run master on Windows 11 with the default prompt in 3 to 5 tabs (git repos and non-repos)
     for a fixed period (recommend 8 h, owner accepted).
   - Sample `pwsh.exe`, `cmd.exe`, `conhost.exe` and `git.exe` counts, with parent PIDs, every
     10 min, then once after quitting.
   - Produce a spawn-site inventory: every caller of `command::r#async::Command` and
     `command::blocking::Command` in `app/` and `crates/`, with "breakaway yes/no, owner, killed
     on cancel/exit".
   - Output: `docs/reports/windows-process-lifecycle-<date>.md` (new), which updates the
     2026-10-26 report.
2. **Chip timeout and in-flight abort.**
   - Give `for_shell_generator` and the built-in shell chips a bounded `shell_command_timeout`
     (recommend 10 s, owner accepted, since no precedent exists).
   - Make sure a fingerprint change or a refresh aborts the in-flight generator. The existing
     `generator_handle.abort()` plus the drop gives `ProcessTreeJob` termination.
   - Update the `None` assertion in `app/src/context_chips/current_prompt_tests.rs`.
3. **Contain auxiliary spawns** found in step 1:
   - Default to `stay_in_parent_job`, and use `ProcessTreeJob` for any process tree Synth Term
     cancels.
   - Keep breakaway only where survival is intended and documented: terminal shells, and the
     installer/updater handoff if any.
   - When the user intentionally closes a tab, terminate that shell's tree through a per-shell
     `ProcessTreeJob` assigned after `CreateProcessW` (owner accepted; this changes what users
     see when an agent CLI is running in a closed tab).
   - Never terminate by image name or by a PID that Synth Term did not spawn.
4. **Soak and stress harness.**
   - `script/windows/soak-chips.ps1` (new) drives chip refresh and tab create/close loops through
     `warpctrl`/local control or a test build.
   - It records process and handle counts with `Get-Process` and `HandleCount`, and fails if they
     stay above baseline after the grace period.
   - A nextest stress test creates and cancels 200 `LocalCommandExecutor` commands and asserts
     that `ProcessTreeJob::active_process_count` returns to 0.

## Scope / non-goals
- In scope: Windows process and handle lifecycle for chips, generators, auxiliary spawns, the shell
  tree on intentional close, and tests.
- Not in scope:
  - A detached-session daemon (PST-04).
  - Changing shell survival on a crash beyond what the owner approves.
  - Fixing `warp-k7h9k` itself, which stays in its ticket (AC-8 adds the regression guard).
- macOS and Linux get the same tests where the code is shared; their process-group path is
  unchanged.

## Acceptance criteria
- **TRM-01/AC-1**: The re-measurement report shall record the process counts by image and parent
  over the soak period and after exit on current master, next to the 2026-10-26 and user-report
  figures.
- **TRM-01/AC-2**: The report shall list every auxiliary spawn site, whether it breaks away, and
  how it is terminated on cancel and on app exit.
- **TRM-01/AC-3**: When a shell-generator chip command exceeds its timeout, Synth Term shall end the
  command's whole process tree and record the chip as failed.
- **TRM-01/AC-4**: When the chip fingerprint changes or a refresh supersedes a running chip command,
  Synth Term shall abort the in-flight command before it starts the next one.
- **TRM-01/AC-5**: When Synth Term exits, no auxiliary process it spawned without a documented
  survival reason shall remain running.
- **TRM-01/AC-6**: When the user intentionally closes a terminal tab, Synth Term shall end that
  shell's process tree within the grace period (owner accepted) while leaving every other shell
  running.
- **TRM-01/AC-7**: While the soak harness runs chip refresh and tab create/close loops, Synth Term
  shall return owned process and handle counts to baseline within the grace period after each
  cycle.
- **TRM-01/AC-8**: While the soak or the test suite runs, processes that Synth Term did not spawn,
  including shells of another Synth Term instance, shall keep running.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p command -p warp -E 'test(local_command_executor) or test(windows) or test(current_prompt)'`; `script/windows/soak-chips.ps1` for 1 h in CI-like conditions and 8 h manually (durations owner accepted); Process Explorer check of tree ownership; a second Synth Term instance running during the soak (AC-8) |
| macOS | The same nextest filter (shared chip logic); a short soak with zsh |
| Linux | The same nextest filter; a short soak with bash; `ps --ppid` check |

## Security / license review
- Termination must be scoped to job objects and process groups that Synth Term created. No
  `taskkill /IM` and no PID guesses.
- Process command lines in reports can contain repo paths; redact the user name before
  committing.
- No new dependencies (`win32job` is already used).

## Overlaps and existing work
- Commits e1174267, 49214edb, 1e727953 and 262f41ad (above). Do not redo them.
- `warp-k7h9k`: cross-instance shell termination. Related, tracked separately; AC-8 is the
  regression check.
- PST-04: the detached daemon is the only place shells may intentionally outlive the UI.
- AGT-02: the `LocalAcpRunner` supervisor must spawn agents with `ProcessTreeJob` ownership (the
  same rules).
- Upstream issue 15894 (polling of non-repo directories; addressed by 1e727953).

## Decisions (recommended options accepted 2026-12-16)
- **Chip timeout value:** recommend 10 s. Alternative: 30 s, the refresh interval.
- **Shell tree on intentional tab close:** recommend terminating the tree. Alternative: keep
  today's breakaway survival.
- **Soak duration and grace period:** recommend 8 h and 5 s, to be set from the re-measurement.

## References
- Source spec §5.6, §8 "PTY lifecycle".
- `docs/reports/windows-prompt-chip-processes-2026-10-26.md`.
- Commits e1174267, 49214edb, 1e727953, 262f41ad.
- `crates/warp_terminal/src/local_tty/windows/conpty_api.rs`.
