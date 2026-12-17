---
id: REL-01
title: Cross-platform regression gates, license audit and upstream maintenance
priority: P0
score: 9
effort: L
depends_on: [FND-01]
milestone: M0-M1
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [REL-01] Cross-platform regression gates, license audit and upstream maintenance

## Problem
Consolidated spec §5.7 asks for:
- a pinned upstream revision with a recorded baseline;
- a small reviewed patch queue with provenance;
- rerere and narrow merge rules, without a blanket `ours` driver;
- preserved copyright and per-file AGPL/MIT review;
- CI on Windows, macOS and Linux;
- upstream security fixes assessed even in fork-owned code.

Most of the fork-maintenance part is the SYNTH-TERM epic (zephyr). What remains here is three things:
the license/supply-chain gate, the honest cross-platform test baseline, and the provenance and
security-review rule for upstream syncs.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | CI: pushes and PRs run Linux tests and lint, plus release-flag compilation on Linux/Windows/wasm. macOS and Windows tests, and Windows clippy, run only on `workflow_dispatch` | `.github/workflows/ci.yml` "Determine job matrices" |
| Exists | License check `cargo deny -L error check licenses` plus `script/check_license_config_sync` (deny/about allow-lists in sync). **Advisories, bans and sources are not checked in CI**, although `deny.toml` configures them | `.github/workflows/ci.yml` "Check licenses for dependencies"; `deny.toml`; `about.toml` |
| Missing | (gap) `about.toml` excludes six warpdotdev git crates that have no license field (`command-corrections`, `session-sharing-protocol`, `warp-command-signatures`, `warp-completion-metadata`, `warp-workflows`, `warp-workflows-types`). `deny.toml` `[sources]` allows the whole `warpdotdev` GitHub org | `about.toml`; `deny.toml`; root `Cargo.toml` git deps |
| Exists | (landed) Release compliance in deploy: source commit recorded in `SOURCE.txt`; fails when `LICENSE-AGPL`, `LICENSE-MIT`, the fork notice or `THIRD_PARTY_LICENSES.txt` is missing. This is SYNTH-TERM T-13 (AC-16, AC-20), commit `655a3be8` | `script/windows/deploy_compliance.ps1` `Assert-StagedCompliance`, `Write-SourceRecord`; `script/windows/test_deploy_compliance.ps1` |
| Exists | (landed) CI fmt/deny fix (warp-ckxfj, merged as `081315e7` via PR #17) | `deny.toml` |
| Exists | Legal notice and non-affiliation (warp-q43z0, in review) | `legal/synth-warp-notice.md` |
| Exists | Upstream sync reports with accepted failures; last merge `a2fa9ec4` (upstream `abb3fe33`, 2026-11-06) | `docs/reports/upstream-sync-2026-10-18.md`; `.claude/skills/sync-upstream-fork/SKILL.md` |
| Missing | (missing on master) Fork registry, boundary guard, `script/fork-check`, `fork/upstream.toml` pin and sync report (SYNTH-TERM T-1..T-4). The three registry branches (`feat/fork-feature-registry`, `feat/agent-page-trim`, `feat/fork-guard-tests`) are **not in this checkout**: no local or remote ref, and commits `dad71a24` / `1dcb4a22` / `a4251ec8` are absent here. Memory says they were verified on tridentx | `script/presubmit` exists, `script/fork-check` doesn't |
| Missing | Merge rules: `.gitattributes` has only LFS lines and `merge=union` for `.agent-flow/tickets.jsonl`; rerere isn't enabled | `.gitattributes` |
| Missing | Patch provenance record for imported third-party or fork patches | — |

## Proposed change
1. **Deferred to SYNTH-TERM.** These are T-1..T-4: the registry, fork-check, upstream pin and sync
   report, and frozen specs. Don't re-plan them. Release compliance is T-13 and has landed.
2. **Supply-chain gate.** Run the full `cargo deny check` (licenses, advisories, bans, sources) from
   `script/presubmit` only. Advisories need a network fetch of the advisory DB, and SYNTH-TERM T-2
   defines `script/fork-check` as network-free and zephyr-owned, so it is not added there. The
   SYNTH-TERM non-goal "no new GitHub workflows" means CI at most *calls* the same command in the
   existing `general-lint` job (owner accepted). Narrow `[sources] allow-org` to the explicit warpdotdev repos the lockfile
   uses (owner accepted). Add `docs/reports/license-inventory-<date>.md` with:
   - the AGPL-3.0-only app versus the MIT `crates/warpui` / `crates/warpui_core`;
   - the six unlicensed git crates and their redistribution status (owner to confirm per crate);
   - bundled binaries under `app/assets/windows/x64` and `arm64`: `conpty.dll` and `OpenConsole.exe` (`LICENSE-WINDOWS-TERMINAL`), `dxcompiler.dll` and `dxil.dll` (`LICENSE-DXC`), and the VC++ runtime DLLs.
   This is an engineering gate, not legal advice.
3. **Honest cross-platform baseline.** Add `docs/reports/test-baseline-<date>.md`, in the shape of
   `upstream-sync-2026-10-18.md`. Record the nextest totals per OS at a pinned commit: Linux from CI,
   Windows on tridentx (zephyr runs out of memory building the `warp` test crate), macOS from a
   `workflow_dispatch` run if runners are available. Add the accepted-failure list and the tested OS
   versions and architectures. Release notes cite this file; no support claim rests on compilation
   alone.
4. **Sync provenance and security review.** Extend `.claude/skills/sync-upstream-fork/SKILL.md` and
   `docs/architecture/synth-fork.md`:
   - Every cherry-picked or imported patch records source repo, commit, rationale, license and
     regression test in a provenance table, `fork/patches.toml` next to the T-1 registry
     (owner accepted).
   - Use rerere per invocation (`git -c rerere.enabled=true merge FETCH_HEAD`) or the owner's global
     config. Never write `.git/config`.
   - No `merge=ours` for whole directories.
   - The sync report gets a "security-relevant upstream commits" section: commits whose message or
     paths match `security`, `CVE`, `RUSTSEC`, `auth` or `secure_storage`, or that touch registry-listed
     fork-owned files. Each one gets a recorded disposition, even if the fork excluded the area.

## Scope / non-goals
- Not the rename/identity work (SYNTH-TERM T-5..T-11), signing (REL-02), or a new workflow file.
- Not legal advice; trademark and license questions go to the owner.

## Acceptance criteria
- **REL-01/AC-1**: The fork shall pin the last merged upstream revision with its baseline build,
  feature flags and runtime dependencies (SYNTH-TERM T-3 `fork/upstream.toml` plus the REL-01
  baseline report).
- **REL-01/AC-2**: When `script/presubmit` runs, it shall exit non-zero if `cargo deny check` reports
  an error for licenses, advisories, bans or sources.
- **REL-01/AC-3**: The license inventory shall list the license of each first-party component, the
  redistribution status of each unlicensed git dependency, and each bundled third-party binary.
- **REL-01/AC-4**: `deny.toml` `[sources]` shall allow only the git repositories the lockfile uses
  (owner accepted).
- **REL-01/AC-5**: The test baseline report shall record, per OS, the commit, nextest totals, accepted
  failures and the tested OS version and architecture.
- **REL-01/AC-6**: A release shall claim support only for an OS with a baseline entry newer than the
  previous upstream sync.
- **REL-01/AC-7**: When a third-party or upstream patch is cherry-picked, the provenance table shall
  record its source repository, commit, rationale, license and regression test.
- **REL-01/AC-8**: When an upstream sync report is generated, it shall list each security-relevant
  upstream commit with the fork's disposition, including commits in fork-owned areas.
- **REL-01/AC-9**: Each staged build shall contain `LICENSE-AGPL`, `LICENSE-MIT`, the fork notice,
  `THIRD_PARTY_LICENSES.txt` and a source-commit record (met by SYNTH-TERM T-13, `655a3be8`).

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `bash script/presubmit` (Git Bash) with a deliberately yanked or advisory crate fixture, expecting non-zero; baseline nextest on tridentx: `cargo nextest run --no-fail-fast --workspace --exclude command-signatures-v2 --locked` |
| macOS | `workflow_dispatch` run of `ci.yml` (if runners are assigned); otherwise recorded as "not tested" |
| Linux | CI `general-lint` calls the same script; `cargo deny check` locally |

## Security / license review
This item *is* the license gate. AGPL source-offer obligations: `SOURCE.txt` already points at the
commit. The unlicensed warpdotdev crates are the open risk; flag it to the owner before any public
binary release.

## Overlaps and existing work
- SYNTH-TERM T-1, T-2, T-3, T-4 (fork tooling) and T-13 (release compliance, landed `655a3be8`);
  T-14 documents the model.
- warp-ckxfj (CI fmt/deny, merged). warp-q43z0 (legal hygiene, review).
- warp-94u9h (TUI flaky test) and warp-k7h9k (test suite kills shells in a running app) are
  baseline-report inputs.

## Decisions (recommended options accepted 2026-12-16)
- Add the deny/presubmit call to the existing CI job (recommended), or keep it local-only per the
  SYNTH-TERM non-goal.
- Where the provenance table lives: `fork/patches.toml` (recommended) or a section in
  `synth-fork.md`.

## References
- Consolidated spec §5.7, §8 (distribution), §9 (AGPL/MIT, divergence).
- `origin/docs/synth-term-epic:specs/SYNTH-TERM/tasks.md` (T-1..T-4, T-13, T-14).
- Zap merge-rule reference: https://github.com/zerx-lab/zap/blob/main/.gitattributes (inspect before
  adopting).
