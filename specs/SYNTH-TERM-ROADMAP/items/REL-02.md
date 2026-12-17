---
id: REL-02
title: Reproducible builds, signed installers/updates, isolated namespaces
priority: P1
score: 8
effort: L
depends_on: [REL-01, UI-03]
milestone: M3
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [REL-02] Reproducible builds, signed installers/updates, isolated namespaces

## Problem
Consolidated spec §5.7 asks for:
- builds from lockfiles with a pinned toolchain;
- an SBOM and signed artifacts;
- distinct package IDs, data paths, install entries, URL schemes and update endpoints;
- Authenticode and macOS notarization;
- no auto-download of untrusted harness binaries;
- signed, rollback-capable updates if updates are ever enabled.

Today the Windows app binary is **unsigned**: Smart App Control blocked the installed exe on
2026-11-22 (Code Integrity event 3077). There is no SBOM and no published checksums. Namespace
isolation is fully owned by the SYNTH-TERM rename.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Toolchain pinned (`channel = "1.92.0"`); CI builds use `--locked` | `rust-toolchain.toml`; `.github/workflows/ci.yml` |
| Partial | Windows bundle signs only the Inno engine and uninstaller through `SIGN_TOOL_CMD` (`/Scodesign=…`). `Assert-ValidSignature` runs only on required payload files when `-REQUIRE_SIGNATURES` is set. The app exe isn't signed | `script/windows/bundle.ps1` `Assert-ValidSignature`, `REQUIRE_SIGNATURES`, `SIGN_TOOL_CMD`; `script/windows/windows-installer.iss`, `tui-installer.iss` |
| Partial | (dead) `build_inno_sign_tool_command.ps1` uses `TRUSTED_SIGNING_*` names and nothing calls it | `script/windows/build_inno_sign_tool_command.ps1` |
| Partial | (untracked local file) Windows signing plan: Azure Artifact Signing, Public Trust profile, shared `sign.ps1` contract with `synthet/zed`; order build, sign binaries, package, sign installer, checksums | `.agents/specs/windows-code-signing.md` (untracked, plan only) |
| Partial | (upstream-shaped) macOS bundle codesign/notarization reads passwords from GCP Secret Manager (Warp's infra) or from env with `--read-passwords-from-env` | `script/macos/bundle` |
| Exists | Arch package GPG detach-sign helper | `script/linux/sign_arch_packages` |
| Missing | SBOM, `SHA256SUMS` for release artifacts, provenance publication | — |
| Exists | Off: OSS ships no `autoupdate_config`; FND-02 stops the poll | `app/src/bin/oss.rs` |
| Exists | (owned elsewhere) Package IDs, data dirs, mutex/pipe/scheme, App Paths, Inno AppId, uninstaller scope, one-time data copy | SYNTH-TERM T-5, T-6, T-7 |
| Exists | ACP adapters are resolved from installed programs; a missing adapter only produces install guidance (`npm install -g …` text in `missing_reason`), with no download path. No written rule yet | `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `missing_reason`; decision in `specs/SYNTH-TERM-ROADMAP/spec.md` §9 |

## Proposed change
1. **Windows Authenticode** (follow the untracked plan; owner prerequisites first):
   - Add `script/windows/sign.ps1`, a copy of synthet/zed's `Invoke-TrustedSigning` wrapper using the
     shared `AZURE_*` / `ACCOUNT_NAME` / `CERT_PROFILE_NAME` / `ENDPOINT` contract.
   - In `bundle.ps1`, sign `$BINARY_PATH` right after the build, before Inno, and default
     `SIGN_TOOL_CMD` to `sign.ps1` when the variables are present.
   - Set `-REQUIRE_SIGNATURES` whenever signing is configured, and extend `Assert-ValidSignature` to
     the app exe.
   - Skip with a warning when the variables are absent.
   - Delete `build_inno_sign_tool_command.ps1` once `sign.ps1` replaces it (owner accepted).
   - Check whether the bundled `conpty.dll` / `OpenConsole.exe` are already Microsoft-signed.
2. **macOS / Linux signing** (owner accepted; needs an Apple Developer ID). Make `script/macos/bundle`
   read fork-owned env names, with no GCP Secret Manager for the OSS channel. Keep
   `--read-passwords-from-env` as the only path. Linux: GPG-sign the packages plus `SHA256SUMS`; the
   key is the owner's, never committed.
3. **Reproducibility, SBOM and checksums.** Bundle scripts build with `--locked` and record
   `rustc -V`, `cargo -V` and the protobuf compiler version in `SOURCE.txt` (extend
   `Write-SourceRecord` in `deploy_compliance.ps1`). Generate a CycloneDX or SPDX SBOM per artifact
   with a tool pinned in `script/install_cargo_binstall` (choose and verify the tool and its flags at
   the pinned version). Write `SHA256SUMS` last. Record bit-for-bit reproducibility as a measured
   property, not a promise.
4. **Updates.** Keep OSS updates off. Any future update channel must verify a signature over the
   manifest and the artifact, support rollback to the previous install, and use a fork-owned
   endpoint, never `releases.warp.dev`. Its design is a separate spec (recommend starting after
   signing works; owner accepted).
5. **Harness binaries.** Discover installed agents only. No code path downloads or executes an agent
   binary the user didn't install. A future bundled agent ships with a published hash, license and
   provenance.

## Scope / non-goals
- Namespaces and rename: SYNTH-TERM T-5..T-7. This item verifies, doesn't implement.
- No new GitHub release workflow without the owner's approval (SYNTH-TERM non-goal); signing runs
  locally first.
- Not app-store distribution.

## Acceptance criteria
- **REL-02/AC-1**: When `bundle.ps1 -CHANNEL oss` runs with the signing variables set, the app exe
  and the setup exe shall both verify `Valid` with a timestamp (`signtool verify /pa /v`,
  `Get-AuthenticodeSignature`).
- **REL-02/AC-2**: If the signing variables are absent, then `bundle.ps1` shall complete and print a
  warning.
- **REL-02/AC-3**: Where a macOS Developer ID is configured, the macOS bundle shall be signed and
  notarized without reading any Warp-operated secret store.
- **REL-02/AC-4**: Each release artifact shall ship with an SBOM and a `SHA256SUMS` entry.
- **REL-02/AC-5**: When two clean builds of the same commit run with the pinned toolchain, the
  reproducibility report shall record whether their hashes match and the known sources of difference.
- **REL-02/AC-6**: If an update channel is enabled, then the app shall install only an update whose
  signature verifies.
- **REL-02/AC-7**: The app shall not download or execute an agent harness binary that the user did
  not install.
- **REL-02/AC-8**: When a signed build is installed next to official Warp, the two shall share no
  package id, data directory, URL scheme or install entry (verified by the SYNTH-TERM T-5..T-7
  guards).
- **REL-02/AC-9**: If `-REQUIRE_SIGNATURES` is set and an artifact is unsigned, then `bundle.ps1`
  shall fail.
- **REL-02/AC-10**: Each staged install's `SOURCE.txt` shall record the rustc, cargo and protoc
  versions used.
- **REL-02/AC-11**: If an update channel is enabled, then the app shall keep the previous version
  for rollback.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `powershell -File script/windows/bundle.ps1 -CHANNEL oss` with and without the variables; `signtool verify /pa /v`; launch on a Smart App Control-on machine (tridentx or a fresh VM) and check `Microsoft-Windows-CodeIntegrity/Operational` for no 3033/3077; `deploy.ps1 -WhatIf` identity check |
| macOS | `spctl -a -vv` and `xcrun stapler validate` on the bundle (if a Developer ID exists) |
| Linux | `gpg --verify` on the package signature; `sha256sum -c SHA256SUMS` |

## Security / license review
Signing secrets live in env or `secrets.json` and are never committed or logged. The SBOM must
include the unlicensed warpdotdev git crates flagged by REL-01. Notarization uploads the binary to
Apple, an external export: owner approval is required.

## Overlaps and existing work
- SYNTH-TERM T-5, T-6, T-7 (identity, installer, binary/app-id rename); T-13 (`SOURCE.txt`, landed).
- `.agents/specs/windows-code-signing.md` (untracked; commit it or move it under
  `specs/SYNTH-TERM-ROADMAP/` when approved).
- FND-02 (updates off), REL-01 (license inventory feeds the SBOM).

## Decisions (recommended options accepted 2026-12-16)
- Azure Artifact Signing (recommended in the plan) versus an OV certificate on a hardware token.
- macOS notarization: recommend after M3, because it needs an Apple Developer ID. Alternative: now.
- SBOM format CycloneDX (recommended) or SPDX.

## References
- Consolidated spec §5.7, §8 (distribution).
- `docs/guides/windows-local-deploy.md`; `origin/docs/synth-term-epic:specs/SYNTH-TERM/spec.md`
  (AC-7..AC-11, AC-16, AC-20).
