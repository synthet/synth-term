---
id: SEC-01
title: Keychain, trust boundaries, approvals, redaction and fail-closed defaults
priority: P0
score: 10
effort: L
depends_on: [FND-02]
milestone: M1-M2
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [SEC-01] Keychain, trust boundaries, approvals, redaction and fail-closed defaults

## Problem
Consolidated spec §5.1 requires:
- secrets in an OS credential store with an explicit fallback (never plaintext by default);
- no keys in SQLite, history, arguments, crash reports or exports;
- per-path workspace trust;
- risky actions reviewed before they run, with scoped and revocable grants;
- safe-mode startup;
- untrusted MCP and tool content that can't escalate privilege.

The codebase has strong pieces: platform secure storage, a secret-redaction crate, an execution
denylist and protected paths. But the ACP client approves automatically, two of its policy paths
fail open, the Linux fallback "encryption" uses a key compiled into the binary, and there is no
workspace trust.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | `SecureStorage` trait; macOS Keychain, Linux Secret Service, **Windows DPAPI files** (`CryptProtectData` with flags 0 and no entropy, so any process running as the user can decrypt), registered per platform in `app/src/lib.rs` (`register_with_dir(…, warp_core::paths::state_dir())`) | `crates/warpui_extras/src/secure_storage/{mod,mac,linux,windows}.rs` |
| Partial | (weak) The Linux fallback, used when Secret Service is missing, encrypts with AES-256-GCM, but its key is a constant derived from the string `"https://releases.warp.dev/channel_versions.json"` in `encryption_key()`. That is obfuscation, not protection | `crates/warpui_extras/src/secure_storage/linux.rs` `encryption_key`, `fallback_encrypt` |
| Exists | BYOK keys and custom-endpoint keys in secure storage under `AiApiKeys` and `AiCustomEndpointKeys`; Grok tokens under `GrokOAuthTokens` | `crates/ai/src/api_keys.rs` `SECURE_STORAGE_KEY`, `ApiKeyManager` |
| Exists | The Pi harness writes provider keys to `auth.json` / `models.json` in a run-private agent dir, through `NamedTempFile` | `app/src/ai/agent_sdk/driver/harness/pi.rs` `write_private_pi_json` |
| Exists | Redaction: `redact_secrets` / `find_secrets_in_text`, used on agent inputs, block command/output, grep actions, the terminal view | `crates/secret_redaction/src/lib.rs`; `app/src/ai/agent/redaction.rs`; `app/src/terminal/model/block.rs` |
| Exists | Permission engine: `BlocklistAIPermissions::can_autoexecute_command`, `can_write_files`, `can_read_files`; denylist `agent_mode_command_execution_denylist`; `FileWritePermissionDeniedReason::ProtectedPath` | `app/src/ai/blocklist/permissions.rs`; `app/src/ai/execution_profiles/` |
| Conflict | (fail-open) `answer_permission_request` prefers `AllowAlways`. `PolicyRequest::for_tool_call` returns `None` for Read/Search/Fetch/Other/Unknown, which maps to `Allow`. `PolicyRequest::evaluate` allows when no native conversation is bound. "Would need approval" verdicts are logged and allowed ("Runs are unattended") | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `answer_permission_request`; `app/src/ai/agent_sdk/driver/harness/acp/policy.rs` |
| Missing | Workspace trust: no trust store. The only trust handling is writing Gemini's own `trustedFolders.json` | `app/src/ai/agent_sdk/driver/harness/gemini.rs` `GEMINI_TRUSTED_FOLDERS_FILE_NAME` |
| Partial | Safe mode: `AppExecutionMode::can_autostart_mcp_servers` exists (execution-mode based); there is no user-facing safe mode | `crates/warp_core/src/execution_mode.rs` |
| Missing | Enforcement-boundary labels: "Synth enforced" versus "agent-owned tool, not intercepted" | — |

## Proposed change
SEC-01 owns the **policy and storage layers**. The approval *prompt UI* belongs to UI-01, which
consumes the `Ask` decision defined here. No SEC-01 task depends on AGT or UI tasks.

1. **Secret store hardening.**
   - Linux: replace the constant fallback key. Recommendation (owner accepted): with no Secret
     Service, refuse to persist and report `Unavailable` until the user explicitly opts into an
     owner-only (0600) file fallback, labelled "not encrypted at rest". Alternative: a random
     per-install key in a 0600 file, which is equally readable by the user and adds no real
     protection.
   - Windows: keep DPAPI and document it as user-scoped. Optional entropy (for example, the data
     domain) stops a casual cross-app read but not malware running as the user. Credential Manager
     stays an option.
   - Add `SecureStorage::backend_kind()` so Settings can say where keys live.
2. **Leak gates.** Add a sentinel-key test harness: store `sk-test-SENTINEL…`, run the keyed flows
   (settings save, conversation export, log export, Pi launch), then assert the sentinel is absent
   from the SQLite file under `warp_core::paths::state_dir()`, the log file
   (`ChannelState::logfile_name()`), exports and the child argv. Child processes started for agents
   get an explicit env: inherited `*_API_KEY` / `*_TOKEN` variables are removed unless their profile
   names them (AI-01 passes the selected profile).
3. **Workspace trust.** Add `app/src/ai/trust/` (new): `TrustStore` keyed by the canonical path, from
   `dunce` / `std::fs::canonicalize` (verify which helper `warp_util::path` already provides). Remote
   entries are keyed by `(host, path)`. States are `Untrusted` (default), `Trusted` and `Restricted`.
   It persists in the existing SQLite (a new Diesel migration under `crates/persistence`); grants are
   revocable from Settings. Untrusted workspaces disable agent auto-execution, MCP autostart and
   repository instruction files (`AGENTS.md`, rules) as privileged input.
   **Safe mode** is a launch flag plus a setting: native agents, MCP autostart and plugins/hooks are
   disabled for one session.
4. **Fail-closed local approval policy.** Add a local-mode evaluator next to `app/src/ai/agent_sdk/driver/harness/acp/policy.rs`. Keep
   the unattended cloud path compiling and unchanged (unwire, don't delete). The evaluator returns
   `Allow` / `Deny` / `Ask`:
   - no bound conversation: `Deny`;
   - unknown or `Other` kinds: `Ask`;
   - Read/Search inside a trusted workspace: `Allow`; elsewhere: `Ask`;
   - Execute/Edit/Delete/Move: the engine's verdict, with "needs approval" mapped to `Ask`, never
     `Allow`.
   A remembered grant is scoped to (workspace, tool kind, command prefix or path glob). It has an
   expiry, is revocable, and is **never** restored as `AllowAlways` after restart. `Ask` with no
   answer (dismissed, runtime disconnected, timeout) resolves to reject. The local runner never
   picks `AllowAlways` on the agent's behalf.
5. **Untrusted content.** Tool output, MCP results and repository files can't change the trust state
   or grants. The policy reads only user-originated settings. Diagnostics and conversation export go
   through `redact_secrets`. Every tool call carries an enforcement-boundary label
   (`EnforcedBySynth` / `AgentOwned`), so UI-01 can show which approvals are real. In Offline mode,
   third-party runtimes are labelled "network not contained" (FND-02 scope note).

## Scope / non-goals
- Not the approval UI (UI-01), provider profiles (AI-01) or endpoint/redirect rules (FND-02 AC-7).
- Not an OS sandbox; no claim of universal interception.
- Not changing Warp's unattended cloud ACP path.

## Acceptance criteria
- **SEC-01/AC-1**: If no OS secret store is available, then Synth Term shall not persist a secret
  until the user opts into the labelled file fallback.
- **SEC-01/AC-2**: The Linux fallback shall not encrypt secrets with a key that is compiled into the
  binary.
- **SEC-01/AC-3**: When the sentinel-key test runs the keyed flows, the sentinel shall be absent from
  SQLite, logs, shell history, exports, crash-report payloads and child command arguments.
- **SEC-01/AC-4**: When Synth Term starts an agent child process, the child environment shall contain
  only the credentials named by the selected profile.
- **SEC-01/AC-5**: When a workspace path is opened for the first time, the trust store shall treat it
  as Untrusted, keyed by canonical path (and host for remote).
- **SEC-01/AC-6**: While a workspace is Untrusted, the app shall not auto-execute agent actions,
  autostart MCP servers, or treat repository instruction files as privileged input.
- **SEC-01/AC-7**: When a local native agent requests a permission that local policy doesn't
  explicitly allow, the policy shall return Ask.
- **SEC-01/AC-8**: If no native conversation is bound, or the tool kind is unknown, then the local
  policy shall not return Allow.
- **SEC-01/AC-9**: A remembered grant shall cover only its workspace, tool kind and command or path
  scope.
- **SEC-01/AC-10**: When Synth Term starts in safe mode, it shall start no native agent, MCP server
  or plugin hook.
- **SEC-01/AC-11**: If tool output, MCP content or repository files request a trust or grant change,
  then the policy shall ignore the request.
- **SEC-01/AC-12**: Each native tool call shall carry an enforcement-boundary label (`EnforcedBySynth`
  or `AgentOwned`).
- **SEC-01/AC-13**: Settings shall show which secret-store backend holds the user's keys.
- **SEC-01/AC-14**: If an Ask is dismissed, times out, or the runtime disconnects before an answer,
  then the policy shall resolve it to reject.
- **SEC-01/AC-15**: When the user revokes a remembered grant, the policy shall stop applying it
  before the next permission request.
- **SEC-01/AC-16**: When Synth Term restarts, the policy shall restore no grant as AllowAlways.
- **SEC-01/AC-17**: While Offline mode is selected, the app shall label third-party agent runtimes as
  not network-contained.
- **SEC-01/AC-18**: When diagnostics, logs or a conversation are exported, the export shall pass
  through `redact_secrets`.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warpui_extras -E 'test(secure_storage)'`; `cargo nextest run -p warp -E 'test(acp::policy) or test(trust) or test(sentinel)'` on tridentx with `app/src/ai/agent_sdk/driver/harness/acp/testdata/fake_agent.mjs` sending Execute/Other/Unknown permission requests; DPAPI file under `state_dir()` checked |
| macOS | Keychain locked: expect a `Unavailable` state, not a silent drop; same nextest |
| Linux | Secret Service absent (no D-Bus session): expect the fallback opt-in prompt state; `linux_tests.rs` updated for the new fallback |

## Security / license review
This is the security gate for M1/M2. Review the threat model with the owner: a same-user process can
read DPAPI and 0600 files, so the protection is against other users and casual leaks, not malware. The
sentinel test must use a fake key. No license impact.

## Overlaps and existing work
- UI-01: renders `Ask`, approve-once/reject, and the labels. AGT-02: wires the local evaluator into
  the local runner. AI-01: profiles and the child env.
- FND-02: redirect and endpoint policy.
- warp-qbc4j: sharing gating (a separate trust concern, not duplicated).
- `specs/cloud-mode-auth-secrets/`: upstream secret handling for cloud mode, reference only.

## Decisions (recommended options accepted 2026-12-16)
- Linux fallback: refuse plus opt-in plaintext (recommended), or a per-install key file.
- Trust default for the home directory and `C:\Projects\*`: recommendation Untrusted, with a
  one-click "trust this folder".
- Grant expiry default: recommendation the session only; alternative 24 h.

## References
- Consolidated spec §5.1, §8 (credential handling), §9; `specs/SYNTH-TERM-ROADMAP/spec.md` SPEC/AC-4,
  SPEC/AC-8.
- ACP spec `session/request_permission` (https://agentclientprotocol.com/), at the pinned protocol v1.
