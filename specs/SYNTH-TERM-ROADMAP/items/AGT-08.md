---
id: AGT-08
title: Embedded Goose/oi-kit or custom Rust runtime feasibility
priority: P3
score: 4
effort: L-XL
depends_on: [AGT-03, REL-01]
milestone: M5
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-08] Embedded Goose/oi-kit or custom Rust runtime feasibility

## Problem
Consolidated spec §6.2 rates Goose embedding P3 ("embedding only later") and §6.2/§9 warn against building a new
harness or embedding runtimes before the ACP path is validated. The open question is whether linking Goose (or an
oi-kit-style library) into Synth Term would buy anything the ACP subprocess cannot, at an acceptable build,
licence and maintenance cost. This is a research spike; no product code.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Out-of-process ACP client (hand-written protocol types, no ACP crate dependency) | `app/src/ai/agent_sdk/driver/harness/acp/protocol.rs`, `connection.rs` |
| Exists | Workspace facts relevant to linking: toolchain `1.92.0` (`rust-toolchain.toml`); 1574 packages in `Cargo.lock`; `tokio 1.50.0`, `reqwest 0.13.5`, `rmcp 3.5.0` already locked | `rust-toolchain.toml`, `Cargo.lock` |
| Missing | Any in-process agent loop (upstream has none; fork survey found only man-brain's `local_agent` crate in another fork) | `docs/reports/fork-feature-candidates.md` §3 |
| Pending | Licence inventory gate for new dependencies | REL-01 |

## Proposed change
**Question.** Does embedding Goose (or a custom Rust loop) materially improve latency, approvals, packaging or
offline behaviour over AGT-03's `goose acp` subprocess, and can it be maintained against upstream Warp and Goose?

**Evidence to collect** (at a pinned Goose tag, recorded in the report):
1. Goose crate layout and public API stability: which crates expose the agent loop, provider and tool APIs; semver
   promises; release cadence (from its repo and changelog).
2. Dependency overlap: `cargo tree` of a scratch crate depending on the Goose library vs this workspace's
   `Cargo.lock` (duplicate major versions of `tokio`, `reqwest`, `rmcp`, TLS stacks); added package count.
3. Build cost: clean and incremental build time and binary size delta on the Windows build host (measure; do not estimate).
4. Licence: Goose licence at tag (reported Apache-2.0) and every new transitive licence through the REL-01 tooling;
   confirm compatibility with the AGPL-3.0 app.
5. Behaviour gains: measured ACP round-trip overhead from AGT-03 thin-slice logs (stdio framing cost per turn) vs
   in-process; whether in-process lets Synth Term intercept tool execution that ACP cannot.
6. Windows support and test status of the library form.
7. Custom-loop alternative: size of man-brain's `local_agent` crate approach (files, features) as a lower bound.

**Decision output.** `docs/reports/agt-08-embedding-feasibility-<date>.md` (new) with a recommendation:
stay ACP-only (default unless evidence says otherwise), embed Goose behind a Cargo feature, or prototype a custom
loop; plus follow-up tickets only if not "stay ACP-only".

**Timebox.** 4 working days; stop and report whatever is measured by then.

## Scope / non-goals
- In: reading code, a throwaway scratch crate outside the workspace, measurements, the report.
- Not: merging any dependency, changing `Cargo.toml` of the app, shipping a feature flag.

## Acceptance criteria
- **AGT-08/AC-1**: The report shall state the pinned Goose tag and every measurement with the command used to obtain it.
- **AGT-08/AC-2**: The report shall end with exactly one recommendation and, if it is not "stay ACP-only", list the follow-up items with owners.
- **AGT-08/AC-3**: The spike shall leave the workspace `Cargo.toml` and `Cargo.lock` unchanged.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Build measurements on the Windows build host; scratch crate outside the repo |
| macOS | Optional repeat of the build-size measurement |
| Linux | Not required |

## Security / license review
Licence collection is part of the evidence (item 4). No code executes from Goose beyond building the scratch crate.

## Overlaps and existing work
- AGT-03 provides the baseline numbers; REL-01 provides licence tooling. AGT-09 covers non-Goose runtimes; share the report template.
- SYNTH-TERM T-12 fork survey (man-brain) is prior evidence; cite, do not redo.

## Decisions (recommended options accepted 2026-12-16)
- Whether to run this spike at all before M3 ships (recommendation: defer until AGT-03 is in users' hands).

## References
- Consolidated spec §6.2 (Goose row, final paragraph), §7 M5, §9.
- Goose: https://github.com/aaif-goose/goose (verify crate names at pinned tag).
