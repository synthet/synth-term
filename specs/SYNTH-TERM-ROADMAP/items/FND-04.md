---
id: FND-04
title: Prune unused cloud code and dependencies incrementally
priority: P2
score: 5
effort: L
depends_on: [FND-02, REL-01]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [FND-04] Prune unused cloud code and dependencies incrementally

## Problem
The consolidated spec's FND-04 says to "prune unused cloud code and dependencies incrementally". That
**conflicts** with the recorded fork policy, "unwire, don't delete". `docs/architecture/synth-fork.md`
(§ When stripping a cloud surface) says: "Do not delete the surface". `cloud-surface-audit.md`
(§ Conventions) says: "Deletions conflict on every upstream sync; a predicate does not"; the owner
decided this on 2026-11-19, and `origin/docs/synth-term-epic:specs/SYNTH-TERM/spec.md` repeats it. A
pruning plan that deletes code would trade binary size for permanent merge pain. The valid remainder
is smaller binaries and a smaller supply-chain surface. Those can come from **Cargo features and
optional dependencies** that are off in the OSS build, without editing upstream source. (owner to
confirm)

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | (precedent) Sentry is already trimmed this way: `sentry`, `sentry-log`, `minidumper` and `crash-handler` are `optional = true` behind the `crash_reporting` feature. The OSS bundle drops that feature (`$FEATURES = 'release_bundle,gui'`) | `app/Cargo.toml` `[features]` `crash_reporting`; `script/windows/bundle.ps1`; `script/windows/deploy.ps1` `-Features` |
| Exists | Cloud-only crates that are not optional: `cloud_object_client`, `cloud_object_models`, `cloud_objects`, `warp_server_auth`, `channel_versions`, `session-sharing-protocol`, `warp_managed_secrets` (a crate alias; it also names a feature) | `app/Cargo.toml` `[dependencies]`; `cloud_object_persistence` sits under `[target.'cfg(not(target_family = "wasm"))'.dependencies]`; `firebase` appears in `app/Cargo.toml` only under `[dev-dependencies]` (check transitive use with `cargo tree`) |
| Conflict | Wrapping upstream code in `#[cfg(feature = …)]` re-indents upstream lines, against the "hoist, don't re-indent" convention | `docs/architecture/cloud-surface-audit.md` § Conventions when stripping more |
| Missing | (unknown) The binary-size and compile-time share of the cloud crates, and how many fork files a feature split would touch | — |

## Proposed change
Reframed as a spike on Cargo-feature and dependency trimming (owner accepted).

**Question:** which cloud-only dependencies can be made optional and turned off in OSS by changing
only `Cargo.toml` files and fork-owned modules, with zero or near-zero edits to upstream-owned
`.rs` lines? What would each one save?

**Evidence to collect** (no numbers are assumed here; measure at the pinned toolchain
`rust-toolchain.toml` `1.92.0`):
1. For each crate in the table above: the reverse-dependency path into `app`, with
   `cargo tree -p warp -i <crate> -e normal --locked`.
2. How many `use` sites a feature gate would need, and whether they sit in fork-owned or upstream
   files. Check against the SYNTH-TERM T-1 fork registry once it lands.
3. Release binary size and clean-build time with and without the candidate. Use `cargo bloat` or
   size diffs, and verify the tool at the pinned version.
4. `cargo deny check advisories` findings that would disappear with the crate (ties to REL-01).

**Decision output:** a table in `docs/reports/` with one row per crate: candidate yes/no, the edit
footprint (upstream lines touched), the measured saving, and a recommendation. Each approved row
becomes its own ticket. Nothing is deleted.

**Timebox:** 2 days of agent time. Stop early if the first two candidates each need more than ~10
upstream line edits.

## Scope / non-goals
- Non-goal: deleting modules, views, GraphQL operations or settings (unwire, don't delete).
- Non-goal: renaming crates (SYNTH-TERM non-goal).
- In scope: optional dependencies, default-off features in OSS bundle scripts, fork-owned shims.

## Acceptance criteria
- **FND-04/AC-1**: The spike report shall list each candidate cloud-only crate with its reverse
  dependency path, its upstream-line edit footprint and a measured size or build-time effect.
- **FND-04/AC-2**: The spike report shall recommend trim or keep for each candidate crate.
- **FND-04/AC-3**: Where a trim is approved, `cargo clippy --workspace --all-targets --tests -- -D warnings`
  shall pass with that feature both on and off.
- **FND-04/AC-4**: The spike report shall propose no change that deletes upstream source.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo build -p warp --release --locked --features release_bundle,gui` size compared with the candidate feature off (run on tridentx for memory) |
| macOS | `script/macos/bundle` dry run with the feature off; confirm the app starts |
| Linux | `cargo tree` evidence; `script/linux/bundle` dry run |

## Security / license review
Fewer linked crates means fewer advisories and license rows. Keep `deny.toml` and `about.toml` in
sync (`script/check_license_config_sync`).

## Overlaps and existing work
- `docs/architecture/synth-fork.md` and `cloud-surface-audit.md` set the policy.
- SYNTH-TERM T-1 (fork feature registry): every feature split must be registered there.
- REL-01 license and advisory gate.

## Decisions (recommended options accepted 2026-12-16)
- Accept the reframing (Cargo features only, no deletion). Recommendation: yes. Alternative: drop
  FND-04 entirely.

## References
- Consolidated spec §3 (FND-04), §9 (heavy fork divergence).
- `specs/SYNTH-TERM-ROADMAP/spec.md` §9 "Cloud-code pruning (FND-04)".
