---
id: AGT-09
title: Evaluate Codewhale, ZeroClaw, LibreFang, Rig as alternate runtimes
priority: P3
score: 4
effort: M per candidate
depends_on: [AGT-02]
milestone: M5
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-09] Evaluate Codewhale, ZeroClaw, LibreFang, Rig as alternate runtimes

## Problem
Consolidated spec §6.2 lists four Rust projects as P3 alternatives (Codewhale: coding runtime; ZeroClaw:
autonomous daemon; LibreFang: multi-agent orchestration; Rig: LLM framework), all with "reported" licences, and
warns "do not equate a Rust LLM framework with a production coding harness". Before anyone integrates one, each
needs a short, evidence-based fit check against the ACP runner from AGT-02. Research spike only.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | ACP runner and manifest schema that any ACP-speaking runtime could plug into | `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `read_manifest`; AGT-02/AGT-06 local runner (planned) |
| Missing | Any evaluation of these four projects in the repo or reports | `docs/reports/` |

## Proposed change
**Question.** For each candidate: is it a usable agent runtime for Synth Term today, through ACP (preferred) or
otherwise, on Windows and macOS, under a compatible licence?

**Evidence to collect per candidate** (pinned commit or tag recorded):
1. Repository identity: canonical repo, owner, whether it is the project the spec names (names collide often).
2. Licence file at the pinned commit (spec values are "reported").
3. Interface: ACP server mode? stdio JSON-RPC? library only? (Rig is expected to be library-only; then it is only
   relevant to AGT-08.)
4. Platforms: Windows build and run status; macOS.
5. Maturity: release cadence, open critical issues, tests, last commit date.
6. Fit: run it through the AGT-02 runner with a custom manifest (AGT-06) if it speaks ACP and record the
   `initialize` capabilities; otherwise state what an adapter would need.

**Decision output.** One table in `docs/reports/agt-09-runtime-candidates-<date>.md` (new): candidate, pinned
version, licence, interface, Windows, maturity, verdict (adopt as ACP agent via AGT-06 / revisit later / reject),
one-line reason.

**Timebox.** 1 working day per candidate (4 days total); stop early on a clear reject.

## Scope / non-goals
- In: reading repos, running ACP-capable candidates locally through the existing runner, the report.
- Not: writing adapters, adding dependencies, bundling binaries.

## Acceptance criteria
- **AGT-09/AC-1**: The report shall give, for each of the four candidates, a pinned version, verified licence, interface type and verdict.
- **AGT-09/AC-2**: For each candidate marked "adopt", the report shall include its observed `initialize` capabilities from a real run.
- **AGT-09/AC-3**: The spike shall leave the workspace `Cargo.toml` and `Cargo.lock` unchanged.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Run ACP-capable candidates through the local runner with a custom manifest |
| macOS | Same, if the candidate supports it |
| Linux | Not required |

## Security / license review
Run candidates only from source or official releases, in a throwaway directory, with no credentials beyond a
loopback model endpoint.

## Overlaps and existing work
- AGT-06 custom-agent manifest is the integration path for any "adopt" verdict. AGT-08 owns library embedding (Rig).

## Decisions (recommended options accepted 2026-12-16)
- Whether to evaluate all four or only the ACP-capable ones (recommendation: screen all on items 1-3, deep-check only ACP-capable).

## References
- Consolidated spec §6.2 (Codewhale, ZeroClaw, LibreFang, Rig rows and final paragraph), §7 M5.
- https://github.com/codewhale-hq/Codewhale, https://github.com/zeroclaw-labs/zeroclaw, https://github.com/librefang/librefang, https://github.com/0xPlaygrounds/rig (verify identity).
