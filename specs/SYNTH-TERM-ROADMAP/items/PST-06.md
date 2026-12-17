---
id: PST-06
title: VM/host checkpointing research for true process-state continuity
priority: P3
score: 3
effort: XL
depends_on: [PST-05]
milestone: M5
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [PST-06] VM/host checkpointing research for true process-state continuity (spike)

## Problem
Ordinary OS processes do not survive a local reboot. Source spec §5.5 level D lists "VM checkpoint
research (P3), not ordinary OS processes". This spike decides whether any checkpointing approach is
worth building, so the product never implies that a process survives a reboot when it does not.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Missing | Checkpoint or restore of a process. Nothing in the tree uses CRIU, VM snapshots or WSL export | — |
| Partial | The honest baseline: level A layout restore exists (PST-01 hardens it); level B agent-native resume is proposed in PST-02 | `app/src/persistence/sqlite.rs`, `app/src/terminal/cli_agent_sessions/mod.rs` |
| Exists | Shells already run in WSL and in Docker sandbox contexts, which are possible checkpoint targets | `crates/warp_terminal/src/shell/mod.rs` `ShellLaunchData::WSL`, `ShellLaunchData::DockerSandbox` |

## Proposed change
This item is a spike.

- **Question.** Can Synth Term offer process-state continuity across a local reboot for a narrow
  case, at a cost and risk worth paying? The candidate cases are:
  - a WSL2 distro;
  - a Hyper-V, UTM or QEMU VM;
  - CRIU on a Linux host;
  - a remote host (already PST-05).
- **Evidence to collect** (verify each at its pinned version, with no assumed flags):
  1. For each mechanism, what it can checkpoint: TTYs, sockets, GPU, and open files on the host
     filesystem.
  2. Support on Windows 11, macOS and Linux, and whether admin rights are needed.
  3. Checkpoint and restore time and disk cost for a shell running a coding agent, measured, not
     estimated.
  4. Failure modes: an external network peer, a token expiring, clock skew.
  5. License and distribution impact of each tool.
  6. Whether PST-05 (a remote host that stays up) already meets the user need.
- **Decision output.** `docs/reports/pst-06-checkpoint-spike-<date>.md` (new) with a go/no-go per
  mechanism and, if go, a follow-up item with its own ACs. The default expectation is no-go, with
  PST-05 recommended (owner accepted).
- **Timebox.** 3 working days (owner accepted).

## Scope / non-goals
- Research and a measured prototype outside the app tree only.
- No product code, no claims in the UI or docs.

## Acceptance criteria
- **PST-06/AC-1**: The spike report shall state, for each candidate mechanism, what survives a
  reboot, the measured cost and the platforms it supports, with its sources and pinned versions.
- **PST-06/AC-2**: The spike report shall end with a go/no-go decision that the owner records.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | WSL2 `--export`/`--import` or VM snapshot trial (verify commands at pinned version) |
| macOS | VM snapshot trial, if any VM tool is in use |
| Linux | CRIU trial on a throwaway VM |

## Security / license review
- Checkpoints capture memory, which can hold API keys and tokens. Any go decision needs an
  encryption-at-rest and deletion design.
- Record the licenses of the candidate tools in the report.

## Overlaps and existing work
- PST-05: the recommended alternative.
- PST-04: local detach.
- None in the trackers.

## Decisions (recommended options accepted 2026-12-16)
- Whether to run the spike at all before PST-05 ships. Recommend not.

## References
- Source spec §5.5 (level D), §7 M5.
