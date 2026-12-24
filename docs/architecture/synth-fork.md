---
type: Technical Reference
title: Synth Warp fork boundary
description: Local-first fork — no billing, Drive, or hosted Warp AI. AGPL app, MIT warpui.
resource: architecture/synth-fork.md
tags: [docs, architecture, fork]
timestamp: 2026-12-24T18:00:00Z
okf_version: 0.1
---

# Synth Warp fork boundary

Product claims live in [README.md](../../README.md) and [FAQ.md](../../FAQ.md). This page is the wiki pointer.

**This fork is:** a commercial-free, local-first Warp client. Terminal and local tooling stay; billing, upgrades, credits, referrals, Warp Drive cloud sync, and hosted Warp-credit AI flows are removed or disabled. Local terminal use does not require a Warp account.

**This fork is not:** Warp’s server, Drive backend, or hosted agent inference. It does not unlock paid Warp cloud services against Warp’s servers.

Licenses: AGPL v3 for the app; MIT for `warpui` / `warpui_core`.

Legal surface: the fork credits Denver Technologies, Inc. as the original copyright holder and states
it is not affiliated with Warp ([legal/synth-warp-notice.md](../../legal/synth-warp-notice.md)). OSS
builds do not ask users to agree to Warp's Terms of Service, the `oss` installer and Linux package
metadata name the fork as publisher and `AGPL-3.0-only AND MIT` as the license, and the Privacy page
links the fork's local-first page under its own label. Still upstream: the two-panel Warp glyph in the
app icons and installer bitmaps, and the Windows deploy overlay onto the official install.

Bundle IDs are `io.github.synthet.Warp` (OSS GUI) and `io.github.synthet.Warp*` for other binaries — not `dev.synth.*` / `synth.dev`. Parse rules: [technical/app-id.md](../technical/app-id.md).

OSS `ChannelState` ships without remote telemetry destinations, crash reporting, or automatic updates.
Incoming channel configuration is sanitized: RudderStack credentials and Sentry configuration are
removed, while an optional local telemetry filename is retained. The process-wide
`TELEMETRY_POLICY` forbids remote export; `ChannelState::telemetry_remote_export_enabled()` delegates
to that policy. Privacy setting defaults are off. In-process recording and optional local log files
can still exist. Installing OSS next to official Warp on Windows:
[guides/windows-local-deploy.md](../guides/windows-local-deploy.md).

### Local telemetry transport boundary

Local OTLP is separate from remote telemetry export. When configured for the cloud-agent bridge, it
accepts only `http` or `https` URLs with a literal loopback IP and explicit port. Hostnames (including
`localhost`), URL userinfo, and non-loopback addresses are rejected. Its dedicated HTTP client ignores
environment/system proxies, does not follow redirects, and fails closed if those transport properties
cannot be configured.

RudderStack send/flush paths, Sentry initialization, and the Sentry minidump worker all check the
process policy. These are defense-in-depth guards around the known remote paths; do not describe the
implementation as a complete proof that all future telemetry egress is impossible. That stronger claim
still requires a Sentry no-transport regression test, application-level socket/black-box verification,
and removing or compile-time-gating remote exporters from the local-only service composition.

OSS server URLs use `WarpServerConfig::disabled()` (`http://192.0.2.0:9`, TEST-NET-1 + discard port) so leftover URL interpolation cannot hit Warp production. Logged-out Windows GUI `[WARN]` lines from that sinkhole, missing secure-storage user, and unset personal Drive are expected: [guides/oss-windows-runtime-warnings.md](../guides/oss-windows-runtime-warnings.md).

Which cloud, paid, and vendored surfaces are gated, by which of the four mechanisms, and what is
still exposed: [cloud-surface-audit.md](cloud-surface-audit.md).

Shipped behavior summary: [features/implemented/local-first.md](../features/implemented/local-first.md). Hybrid constraints that depend on this boundary: [zed-warp/constraints/synth-fork.md](../zed-warp/constraints/synth-fork.md).

## BYOK and the built-in agent

The built-in Warp Agent has no client-side inference path. BYOK provider keys and custom endpoints are
serialized as *request fields* (`crates/ai/src/api_keys.rs`) and relayed by whatever backend
`ChannelState::server_root_url()` names — the client never calls Anthropic/OpenAI directly. Only the
CLI-agent harness (`app/src/ai/agent_sdk/`) talks to providers locally, through the third-party CLI
(Claude Code, Codex, Gemini CLI) over PTY or ACP; that path needs no Warp server
([cloud-surface-audit.md § Local third-party harness runs](cloud-surface-audit.md#local-third-party-harness-runs)).

So the fork ungates the UI but does not fabricate a backend:

- `AISettings::is_any_ai_enabled()` no longer requires a Warp login — the credential that matters is
  the user's own provider key, not a warp.dev account.
- `SYNTH_WARP_SERVER_ROOT_URL` (read in `app/src/bin/oss.rs`) points the client at a self-hosted
  MAA-compatible backend. Warp production hosts are rejected; the override is ignored with a message.
- `warp_cloud_enabled_for(Channel::Oss, …)` is `false` for the shipped blackhole root and for
  `*.warp.dev`, and `true` only for a user-supplied root. With no override, the agent still fails at
  send time — by design, since this fork ships no inference server.
- `ChannelState::oz_enabled()` is permanently `false`: Warp-hosted cloud agents (Oz) are a paid
  warp.dev service with no self-hosted equivalent. `oz_enabled_for` returns `false` for
  `Channel::Oss` regardless of the Oz root, and `cloud_agents_enabled_for` does the same, so Oz
  session types, CLI commands, deeplinks, and skills stay hidden
  ([cloud-surface-audit.md § Oz platform](cloud-surface-audit.md#gated-oz-platform-entry-points)).

## How the fork is maintained

The fork follows upstream by merging it. It is not a patch series, and it is not rebased.

| Part | What it does | Status |
|---|---|---|
| [Merge sync](#merge-sync) | brings upstream changes in | in use |
| [Feature registry](#fork-feature-registry) | records the fork's changes, their markers and their guard tests | checked by `script/fork-check` |
| [`script/fork-check`](#fork-check) | runs the registry check, the commercial-string check and the guard tests | in use; `script/presubmit` calls it |
| [Frozen specs](#frozen-specs) | keeps an agreed spec from changing silently | rule only, no check yet (`warp-nyg8u`) |
| [Sync report](#sync-report) | shows what an upstream merge puts at risk | not built yet (`warp-x2vkn`) |
| [Identity rules](#identity-rules) | keep the fork's identifiers apart from upstream's | partly met, no check yet (`warp-h5x7e`) |

### Merge sync

- Upstream is `warpdotdev/warp`, and it is read-only for us. Changes come in from there; branches,
  pull requests and issues go only to our own repository, `synthet/synth-term` (its old name,
  `synthet/warp`, redirects there). Rule: [fork-remotes](../../.claude/rules/fork-remotes.md).
- Fetch upstream by URL and merge it on a `sync/upstream-<date>` branch, never on `master`. The
  [`sync-upstream-fork`](../../.claude/skills/sync-upstream-fork/SKILL.md) skill is the procedure.
- Unwire, don't delete: switch a surface off at its gate and keep its code compiling, so that later
  merges stay small. See [When stripping a cloud surface](#when-stripping-a-cloud-surface).
- Where upstream changed the shape of a function whose behavior the fork changed, take upstream's
  signature and keep the fork's behavior.
- Name the merged upstream commit in the merge's commit message. To find the last sync merge:
  `git log -1 --merges --grep='^merge(upstream)'`.

## Fork feature registry

Every fork change is registered in [`fork/features.toml`](../../fork/features.toml) so an upstream
merge cannot silently undo it. Each entry has a stable `id`, the `files` it claims, the `anchors`
that must carry a `// SYNTH-FORK(<id>): …` comment at the gate, any upstream files it deletes
(`absent`), the guard `tests` that assert the fork's behavior, and a `reapply` recipe.

Two scripts enforce it. [`script/fork-check`](#fork-check) runs both. During an upstream merge, also
run the first one with `--upstream`, as the
[`sync-upstream-fork`](../../.claude/skills/sync-upstream-fork/SKILL.md) procedure says:

| Script | Fails when |
|---|---|
| `python -I scripts/ci/check_fork_features.py` | a marker, guard test or docs page is missing, a deleted file is back, or a marker names an unknown ID. `--upstream <last merged upstream commit>` also lists every diverged file no feature claims and every claimed file a merge returned to upstream, and counts the files only `[[incidental]]` entries claim (`--list-incidental` names them); `--require-tests` fails on unguarded features |
| `python -I scripts/ci/check_fork_boundary.py` | a sign-up, upgrade, credits or Warp-feedback string literal appears that is not in the reviewed [`fork/boundary-baseline.txt`](../../fork/boundary-baseline.txt) |

A fork change is not done until it has a registry entry, a marker at its gate, and a guard test
that asserts the fork's value, so a merge that takes upstream's side fails a test. Put the marker
on the gate line itself, or prefix the existing `// Synth Warp is …:` comment there. A bare `SYNTH-FORK:` without an ID is not checked.

### Fork check

Run `script/fork-check` after every fork change and after every upstream merge. On Windows, run it from
Git Bash: `bash script/fork-check`. CI does not run it. It exits non-zero if any of these fails:

1. `check_fork_features.py --require-tests`
2. `check_fork_boundary.py`
3. every guard test the registry names: Python, PowerShell (on Windows) and Rust

It does not compare the tree with upstream. After an upstream merge, also run
`check_fork_features.py --upstream <merged commit>`, which finds registered files that went back to
upstream's version.

If one of the first two fails, it stops there, because the Rust tests take long to compile. It uses no
network: cargo runs with `--offline --locked`, so run `cargo fetch` once on a new machine.

The names of the Rust tests come from the registry. [`fork/guard_filter.txt`](../../fork/guard_filter.txt)
only says which cargo build runs the tests of which source folders. The builds are separate because the
workspace test command skips some guards without saying so:

- `crates/warp_core/src/channel/state_tests.rs` compiles only without `test-util`, which building
  `warp` turns on. So `warp_core` is built with no other package.
- `app/src/tui/mod_tests.rs` needs the `tui` feature.

A registered test that fits no build fails the check. So does one that was not compiled, on Windows;
other systems only list it, because some guards are Windows-only.

Always give your own `-p warp` runs a filter (`-E 'test(...)'`): the full `warp` suite can close open
Synth Term windows (`warp-k7h9k`). `script/presubmit` still runs that full suite.

## Frozen specs

A fork spec whose front matter says `status: frozen` records a decision that code already relies on.
Don't edit it. Write a new spec that says which one it supersedes, and why. A spec with
`status: draft` can still change.

No script checks this yet, and no spec on `master` is frozen. `warp-nyg8u` will store a hash of each
frozen spec and make `check_fork_features.py` fail when the text no longer matches it.

## Sync report

Before a merge, find out what it puts at risk. For now this is step 1 of
[`sync-upstream-fork`](../../.claude/skills/sync-upstream-fork/SKILL.md), done by hand: count the new
upstream commits and list the predicted conflicts with `git merge-tree`. Reports on past syncs are in
[reports/](../reports/INDEX.md).

`warp-x2vkn` will record the last merged upstream commit in `fork/upstream.toml`, and add
`scripts/fork/sync_report.py` to list the commits since then, the registered features they touch and the
predicted conflicts. Neither file exists yet.

## Identity rules

Synth Term must be able to run beside official Warp and other forks. So:

- Every identifier that the operating system or an installer uses to tell apps apart must be the fork's
  own, never upstream's value.
- User-visible text says "Synth Term". "Warp" stays only where it names the upstream project. This is
  not finished: `warp-q1xwh` and `warp-r9ptd` cover the text that is left.
- Internal crate, module and type names (`warp_core`, `Channel::Oss`) stay as upstream has them, which
  keeps merges small.

| Identifier | Now | Fork's own? |
|---|---|---|
| App ID and bundle ID | `io.github.synthet.Warp` ([app-id.md](../technical/app-id.md)) | yes |
| Folder used by `deploy.ps1` | `%LOCALAPPDATA%\Programs\SynthTerm` | yes |
| URL scheme | `warposs` | no |
| Windows single-instance mutex and URI pipe | named after the `Oss` channel | no |
| Program name, and the Windows App Paths key made from it | `warp-oss.exe` | no |
| Inno Setup `AppId` | `warp-terminal-<channel>` | no |
| Inno Setup registry root | `SOFTWARE\Warp.dev\<app name>` | no |
| Linux desktop ID | `dev.warp.WarpOss` | no |

Planned: `warp-h5x7e` adds a check that fails while an identifier equals upstream's, and gives the fork
its own scheme, mutex and pipe. `warp-z7sdl` does the same for the Windows installer. `warp-n0zqz` renames
the program, the app ID and the Linux desktop ID. Until those land, use the values in the table.

## When stripping a cloud surface

Keep the client compiling after billing/Drive/hosted-AI removals:

- `app/src/features.rs` `enabled_features()` is a `HashSet<FeatureFlag>`. Omit a variant to leave it off. Never insert `false` (or any non-flag) as a placeholder. See [technical/feature-flags.md](../technical/feature-flags.md).
- If a view no longer implements `TypedActionView`, construct it with `ctx.add_view`, not `ctx.add_typed_action_view`.
- `Appearance::as_ref(ctx)` needs `use warpui::SingletonEntity` in that module (`crate::appearance::Appearance` is a re-export of `warp_core`'s type).
- Onboarding login checks: `AuthStateProvider::as_ref(ctx).get().is_logged_in()` — do not assume a local `is_logged_in` binding exists.
- Unused imports: remove them. Unused bindings/params: prefix `_` (keep lock calls such as `let _model = self.model.lock()`).
- Keep unused cloud types, methods, fields, and variants compiling with `#[allow(dead_code)]` on the unused item (or its `impl` when many associated items are unused together). Do not delete the surface, and do not add crate-level `#![allow(dead_code)]`.
