---
title: Synth Term roadmap — local-first native agents, persistence and release
status: draft
owner: synthet (Synth Term)
created: 2026-11-27
source: synth-term-consolidated-spec-2026-11-26.md (v0.1, 2026-11-26)
baseline: master 0e6fd3ac (2026-11-27)
---

# Synth Term roadmap

This is the consolidated spec of 2026-11-26, elaborated against the code. The original is a
product direction written without a source audit. This version checks each backlog ID against
`master` at `0e6fd3ac`, corrects the assumptions the code contradicts, links the work that
already exists, and splits the backlog into one detailed item file per ID
([items/](items/)) and PR-sized tasks ([tasks.md](tasks.md)). [README.md](README.md) is the index.

> **Product direction.** Synth Term is a local-first, GPU-accelerated developer terminal with
> native agent experiences that don't depend on any one provider, and with durable workspaces. It
> keeps Warp's terminal and editing strengths and replaces the mandatory proprietary services with
> explicit local interfaces. A normal terminal works without AI, an account, an internet
> connection or a subscription.

## Summary

The repo is further along than the consolidated spec assumed:

- The OSS build already starts without an account.
- Warp hosts are blocked through two guards.
- An ACP client with tests ships in the tree.
- Windows session tabs survive an OS shutdown.

Three facts reshape the agent track:

1. **The ACP client is built for unattended cloud runs.**
   - `FeatureFlag::AcpHarness` is in `CLOUD_AGENT_FEATURES` (`crates/warp_core/src/channel/state.rs`), so OSS strips it.
   - `build_runner` takes `ServerApi` and a cloud `task_id`.
   - It launches agents through the terminal PTY with a socket bridge (`app/src/ai/agent_sdk/driver/harness/acp/bridge.rs`).
   - It **auto-approves** permission requests (`app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `answer_permission_request`; `app/src/ai/agent_sdk/driver/harness/acp/policy.rs`: "Runs are unattended"). It also fails open when a tool kind is unknown or `Other`, when no conversation is bound, when an agent offers no allow option (the first option is picked), and on `fs/read_text_file`, which has no policy check.
   - The fork's last upstream sync was `a2fa9ec4` (upstream `abb3fe33`, 2026-11-06). About 12 upstream ACP PRs since then are missing, including #16839 (a `session/load` fallback) and #16905 (Claude starts in Manual permission mode). #16329 and #16331 are present. The sync is the first M2-track task (AGT-02.1, run in M0).
2. **BYOK keys are relayed, not used.** `crates/ai/src/api_keys.rs` keys and custom endpoints
   travel as request settings to Warp's server (`app/src/ai/agent/api.rs`). The client has no
   inference path. A native agent such as Goose owns its inference loop, so BYOK for it means
   handing a provider profile to the runtime. `app/src/ai/agent_sdk/driver/harness/pi.rs` already does that for Pi.
3. **No Goose ACP adapter.** Goose is recognised only as a CLI agent in a PTY
   (`app/src/terminal/cli_agent.rs` `CLIAgent::Goose`). `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `default_adapter()`
   has no Goose arm.

So the M2 native-agent MVP needs four things:

- a local ACP runner: a direct child process, no `ServerApi`, behind a new flag;
- a Goose adapter;
- an interactive, fail-closed approval flow;
- provider profiles passed to the runtime.

It doesn't need a new protocol stack.

## Users and stakeholders

- **The owner.** Runs Synth Term every day on Windows 11 (zephyr, tridentx) and also targets
  macOS and Linux. Uses Claude Code, Codex and other CLI agents inside it.
- **Agents working in this repo.** Zephyr owns the SYNTH-TERM rename/identity epic; strix holds
  its T-10/T-11 and the branding audit follow-ups. Every agent must know which roadmap item is
  already covered so it doesn't duplicate tickets.

## Goals

1. An independent terminal: account-free, no Warp egress, settings that are honest about what
   works, and restoration that survives a shutdown (M1).
2. A native Goose conversation with direct OpenAI/Anthropic keys or a loopback model: streaming,
   tool calls, approve/deny, cancel and resume, all without Warp (M2).
3. Further ACP backends (Codex, Claude Code, then others) added without redesigning the UI (M3+).

## Non-goals

- Rebuilding a universal provider router, or a client-side model loop for the *built-in* Warp
  agent. That agent stays inert in OSS unless a self-hosted backend is configured.
- Deleting upstream cloud code. The fork policy is "unwire, don't delete"
  (`docs/architecture/synth-fork.md`, decided 2026-11-19). See FND-04.
- Promising process survival across a local reboot (persistence level D).
- Renaming internal crates or types. Identity and rename are owned by the SYNTH-TERM epic.
- Any change to `warpdotdev/warp`. Upstream is read-only.

## Baseline at master 0e6fd3ac

| Area | Exists | Gap that drives the roadmap |
|---|---|---|
| Account / egress | `app/src/bin/oss.rs` (`Channel::Oss`, `WarpServerConfig::disabled()`, telemetry/crash/autoupdate config off); `http_client` `should_block_hosted_warp_request`; `graphql_helpers` `send_graphql_request` blackhole guard; login never forced | Blocklist, not allowlist; no end-to-end egress test. **Confirmed residue:** `FeatureFlag::Autoupdate` stays on for OSS, so `fetch_version` calls `ServerApi::fetch_channel_versions` against `192.0.2.0:9`. `send_team_scoped_graphql_request` skips the blackhole guard. The Drive WebSocket (`app/src/server/cloud_objects/listener.rs`) does not check `warp_cloud_enabled()` (FND-02) |
| Capability UI | Boolean predicates in `crates/warp_core/src/channel/state.rs` (`warp_cloud_enabled`, `cloud_agents_enabled`, `warp_hosted_ai_enabled`…); `SettingsSection::is_hidden_in_local_only_build` | No capability registry or "unavailable with a reason" state; residue listed in `docs/architecture/cloud-surface-audit.md`; cleanup epic `warp-8jj9z` is open |
| Secrets | `crates/warpui_extras/src/secure_storage/` (macOS Keychain, Linux, **Windows DPAPI files**); `crates/secret_redaction` | No workspace trust; ACP approvals auto-allow. The Linux fallback encrypts with a constant key, which is only obfuscation. Legacy MCP env vars sit in plain text in SQLite (`mcp_environment_variables`). The secure-storage service name is the app id (`data_domain()`), so the rename strands saved keys unless migration covers them (SEC-01, UI-03) |
| ACP | `harness/acp/{connection,protocol,turn_driver,mapping,resume,policy,bridge,launch,manifest,model_config,attachments}.rs` + tests + `app/src/ai/agent_sdk/driver/harness/acp/testdata/fake_agent.mjs`; upstream #16329/#16331 merged | Cloud-only flag (the `acp_harness` Cargo feature is compiled in; OSS removes it at runtime); `ServerApi` coupling; PTY bridge launch; no Goose; about 12 upstream ACP PRs since `a2fa9ec4` not merged |
| BYOK | `ApiKeyManager`, `CustomEndpoint`, `validate_custom_endpoint_url`; custom inference modal | Relayed to Warp's server; model list from the server. `validate_custom_endpoint_url` **rejects loopback, private hosts and plain HTTP**, so local endpoints need their own validator and store (AI-02). Pi credentials come from cloud `ManagedSecretValue` task secrets, so Goose needs a local credential source (AI-01) |
| Command AI | `app/src/search/command_search/warp_ai.rs`, `app/src/ai/predict/` | Server-only; gated off in OSS |
| Persistence | `app_state.rs` snapshots; `app/src/persistence/sqlite.rs` `save_app_state` (single generation, delete + re-insert in one transaction); diesel migrations (`crates/persistence/migrations`); `app/src/system/shutdown.rs` `is_session_ending` (4c371ee6) | No last-known-good generation, no pre-migration backup, no reboot test. `read_sqlite_data` silently drops tabs that fail to read. `is_session_ending` is always false on Linux. CLI-agent session IDs live only in memory, and the output of a running agent is not saved |
| PTY lifecycle | `crates/command` `ProcessTreeJob`; chip fixes e1174267, 49214edb, 1e727953 (262f41ad only retries a refused spawn) | Only `LocalCommandExecutor` stays in the app job; other spawns break away. No chip has a timeout (a test asserts `None`). Shells keep `CREATE_BREAKAWAY_FROM_JOB`. No soak test |
| SSH | `app/src/terminal/warpify/settings.rs`, `crates/remote_server` | No `~/.ssh/config` import or host manager; tmux wrapper deprecated; `SshRemoteServer` compiled out on Windows; `host_picker.rs` picks cloud worker hosts, not SSH hosts |
| Release | `ci.yml` (Linux tests, deny, license sync), `about.toml`, `legal/`, `deploy_compliance.ps1` | macOS/Windows test jobs manual only; no signing; `.warp*` dirs and `Warp.dev` registry keys collide with upstream |

## 1. Executive decisions

| Decision | Direction | Grounding at 0e6fd3ac |
|---|---|---|
| Agent integration | ACP-first, local managed subprocess | Reuse `harness/acp/*`. Add a local runner that spawns the child through `crates/command` (job object on Windows) instead of the PTY bridge, behind a new flag outside `CLOUD_AGENT_FEATURES` (owner accepted the name; working name `NativeLocalAgents`) |
| First native harness | Goose | New `default_adapter()` arm and launch spec for `goose acp`; verify the command and protocol version at the pinned Goose release |
| Other coding agents | Codex and Claude Code, then OpenCode | The ACP adapters (codex-acp, claude-agent-acp) are already in `manifest.rs`; the PTY harnesses stay |
| Provider ownership | The native agent owns inference; a small separate interface for command AI | Provider profiles reuse `ApiKeyManager` secure storage. Cloud endpoints keep `validate_custom_endpoint_url`; loopback and LAN endpoints get a separate validator (AI-02). Profiles go to the runtime as config/env, in a private per-run dir like `app/src/ai/agent_sdk/driver/harness/pi.rs`. No Warp relay |
| Cloud policy | Independent by default; strict offline mode available | Build on the existing guards and add an allowlist service policy (FND-02) |
| Persistence | Local snapshots plus agent-native session IDs | Extend the existing SQLite (`app/src/persistence/sqlite.rs`) with versioned last-known-good generations and a resume-descriptor table; no second DB (owner accepted) |
| Fork strategy | Current upstream plus selective patches | Merge-based sync with unwire-don't-delete; fork registry and guards land through SYNTH-TERM T-1..T-4 |
| Distribution | Native builds, Synth branding, upstream attribution | Identity per the rename decision: `synth-term`, `sterm`, `synthterm://`, `io.github.synthet.term`, a one-time copy of the Synth Warp data (SYNTH-TERM T-5..T-7) |

## 2. Priority model

This is unchanged from the source. Scores are engineering judgment of value and urgency, not ease.
Tiers: **P0** 9–10 (release gate for the native-agent MVP), **P1** 7–8, **P2** 5–6, **P3** 1–4.
Effort is S/M/L/XL and relative. P0 gates the MVP only; ordinary terminal fixes ship whenever
they are ready.

## 3. Master backlog with baseline

Baseline column: **E** exists, **P** partial, **M** missing, **C** conflicts with a recorded
decision. "Covered" names work that already holds part of the item.

| ID | Pri | Score | Item | Eff | Depends on | MS | Baseline | Covered by / overlaps |
|---|---|---:|---|---|---|---|---|---|
| [FND-01](items/FND-01.md) | P0 | 10 | Inventory cloud/auth dependencies and reusable ACP/rendering paths | M | — | M0 | P | `cloud-surface-audit.md`, `graphql-call-site-inventory.md` (no harness/command-AI rows) |
| [FND-02](items/FND-02.md) | P0 | 10 | Account-free startup; service policy and network isolation | L | FND-01 | M1 | P | warp-qn1be (runtime audit) |
| [FND-03](items/FND-03.md) | P0 | 10 | Honest capability-driven UI; no silent cloud fallback | M | FND-01, FND-02 | M1 | P | epic warp-8jj9z (T-1..T-9) |
| [SEC-01](items/SEC-01.md) | P0 | 10 | Keychain, trust, approvals, redaction, fail-closed defaults | L | FND-02 | M1–M2 | P | — |
| [AGT-01](items/AGT-01.md) | P0 | 10 | Shared native agent interface, normalized events, lifecycle | L | FND-01 | M2 | P | `ThirdPartyHarness`, `AcpTurnMapper`, `TurnState` |
| [AGT-02](items/AGT-02.md) | P0 | 10 | Local ACP client and process supervisor | L | AGT-01, SEC-01 | M2 | P | `app/src/ai/agent_sdk/driver/harness/acp/connection.rs`, `ProcessTreeJob` |
| [AGT-03](items/AGT-03.md) | P0 | 10 | Native Goose integration (not a PTY wrapper) | L | AGT-02 | M2 | M | — |
| [AI-01](items/AI-01.md) | P0 | 10 | Direct OpenAI and Anthropic BYOK for the native agent | M | AGT-03, SEC-01 | M2 | P | `api_keys.rs` storage; Pi config pattern |
| [AI-02](items/AI-02.md) | P0 | 10 | Direct localhost/LAN endpoints, no public tunnel | M | AGT-03, FND-02 | M2 | P | `validate_custom_endpoint_url`, `is_restricted_host` |
| [UI-01](items/UI-01.md) | P0 | 9 | Native conversation rendering, streaming, cancel, tools, approvals | L | AGT-01, AGT-02, SEC-01 | M2 | P | `apply_external_harness_event`; approvals auto |
| [PST-01](items/PST-01.md) | P0 | 10 | Durable snapshots, shutdown-safe last-known-good | L | FND-01 | M1 | P | warp-mj4v3 (shutdown guard, review) |
| [PST-02](items/PST-02.md) | P0 | 9 | Native and CLI agent session identity and safe resume | L | PST-01, AGT-01 | M2 | P | `cli_agent_sessions`, `ResumePayload` (server-bound) |
| [TRM-01](items/TRM-01.md) | P0 | 9 | Windows PowerShell/ConPTY lifecycle leaks | M–L | FND-01 | M1 | P | report 2026-10-26; four fixes landed; warp-k7h9k |
| [REL-01](items/REL-01.md) | P0 | 9 | Cross-platform gates, license audit, upstream maintenance | L | FND-01 | M0–M1 | P | SYNTH-TERM T-1..T-4, T-13; warp-ckxfj |
| [UI-02](items/UI-02.md) | P1 | 8 | Backend/model/profile selector, local conversation manager | M–L | UI-01, PST-02 | M2–M3 | P | `app/src/ai/agent_management/`, `app/src/workspace/view/conversation_list/`; IA via warp-j6opu |
| [AGT-04](items/AGT-04.md) | P1 | 8 | Native Codex and Claude Code adapters, capability negotiation | L | AGT-02, UI-01 | M3 | P | ACP adapters in `manifest.rs` |
| [AGT-05](items/AGT-05.md) | P1 | 8 | MCP management, workspace context, diff review | L | AGT-03, SEC-01, UI-01 | M3 | P | `app/src/ai/mcp/` (`CloudObjectUuid` coupling), `app/src/ai/agent_sdk/driver/harness/acp/attachments.rs` |
| [PST-03](items/PST-03.md) | P1 | 8 | Project workspaces, archive, export/import, pinned sessions | L | PST-01, PST-02 | M3 | P | `save_project`, pin state |
| [AI-03](items/AI-03.md) | P1 | 8 | Command AI: generation, search, predictions | M | FND-02, SEC-01 | M3 | M (local) | server-only today |
| [AI-04](items/AI-04.md) | P1 | 8 | Provider expansion, base URLs, model capabilities, usage | M | AI-01, AI-02 | M3 | P | `llms.rs` (server model list) |
| [TRM-02](items/TRM-02.md) | P1 | 8 | SSH host manager, keychain, profiles, tmux reconnect | L | SEC-01, PST-01 | M3 | M | Zap `ssh_manager` (reference only) |
| [TRM-03](items/TRM-03.md) | P1 | 8 | CLI-agent toolbelt parity, notifications, history restore | M–L | PST-02 | M3 | P | `cli_agent_sessions` events; warp-w211k |
| [UI-03](items/UI-03.md) | P1 | 8 | Rebrand all surfaces, safe configuration migration | M–L | REL-01 | M1–M3 | P | **SYNTH-TERM T-5..T-11** (zephyr/strix) |
| [UI-04](items/UI-04.md) | P1 | 7 | Notebooks/workflows, keybindings, editor/LSP, IME, rendering | M–L | FND-03 | M3 | P (creating a notebook is gated on Drive; LSP install reaches GitHub with no offline gate) | warp-fomua, warp-3st0e |
| [REL-02](items/REL-02.md) | P1 | 8 | Reproducible builds, signed installers/updates, isolated namespaces | L | REL-01, UI-03 | M3 | P | `.agents/specs/windows-code-signing.md`; SYNTH-TERM T-5..T-7 |
| [AGT-06](items/AGT-06.md) | P2 | 6 | Further adapters: OpenCode, Gemini CLI, Hermes | M each | AGT-02, AGT-04 | M4 | P | `gemini.rs` (`--experimental-acp`), `pi.rs` |
| [AGT-07](items/AGT-07.md) | P2 | 6 | Local subagents, task queue, orchestration bridge | L | AGT-03, AGT-05, PST-02 | M4 | P | `local_harness_launch.rs` (server-bound children) |
| [PST-04](items/PST-04.md) | P2 | 6 | Optional local detached daemon | XL | PST-01, PST-02, SEC-01 | M4 | M | `crates/remote_server` as a pattern |
| [PST-05](items/PST-05.md) | P2 | 6 | Remote durable execution, host affinity | L–XL | TRM-02, PST-02 | M4 | P | `crates/remote_server` reconnect |
| [UI-05](items/UI-05.md) | P2 | 5 | Localization, accessibility, refinement | M | UI-04 | M4 | M (`set_accessibility_contents` is a stub on Windows and Linux; only macOS reaches VoiceOver) | Zap Fluent i18n (reference) |
| [AI-05](items/AI-05.md) | P2 | 5 | Editable prompts, personas, context/usage controls | M | UI-02, AGT-05 | M4 | P | `agent_profiles_page.rs` |
| [FND-04](items/FND-04.md) | P2 | 5 | Trim unused cloud dependencies | L | FND-02, REL-01 | M4 | **C** | conflicts with unwire-don't-delete |
| [INT-01](items/INT-01.md) | P2 | 5 | Shared agent/session interfaces with Synth Code | L | AGT-01, AGT-07 | M4 | M | `docs/zed-warp/` |
| [INT-02](items/INT-02.md) | P2 | 5 | Synth Term Remote, self-hosted remote control | XL | PST-04, SEC-01 | M4 | E (shipped; re-verify) | `specs/self-hosted-remote-control`, synthet/synth-term-remote (was warp-remote) |
| [AGT-08](items/AGT-08.md) | P3 | 4 | Embedded Goose / custom Rust runtime feasibility | L–XL | AGT-03, REL-01 | M5 | spike | — |
| [AGT-09](items/AGT-09.md) | P3 | 4 | Evaluate alternate runtimes (Codewhale, ZeroClaw, LibreFang, Rig) | M each | AGT-02 | M5 | spike | — |
| [PST-06](items/PST-06.md) | P3 | 3 | VM/host checkpointing research | XL | PST-05 | M5 | spike | — |

There are 37 IDs. P0 items gate the independent native-agent MVP, not ordinary bug fixes.

## 4. Target architecture, mapped to modules

```mermaid
flowchart TD
  UI["Synth Term UI (app/)"] --> TERM["Terminal / PTY (crates/warp_terminal)"]
  UI --> CONV["Conversation blocks (ai/blocklist/controller/external_harness.rs)"]
  CONV --> CORE["Harness core (harness/mod.rs: ThirdPartyHarness, HarnessRunner)"]
  CORE --> LOCAL["NEW LocalAcpRunner (no ServerApi)"]
  CORE --> CLOUD["Existing cloud AcpHarnessRunner (Oz, gated off)"]
  LOCAL --> ACP["harness/acp: connection, protocol, turn_driver, mapping"]
  LOCAL --> SUP["Supervisor: crates/command ProcessTreeJob"]
  SUP --> GOOSE["goose acp (child process)"]
  SUP --> EXT["codex-acp / claude-agent-acp / gemini"]
  GOOSE --> PROV["Configured providers"]
  UI --> CMD["NEW command_ai provider interface"]
  CMD --> PROV
  CORE --> STORE["persistence/sqlite.rs + NEW resume descriptors"]
  TERM --> STORE
  ACP --> POLICY["acp/policy.rs → NEW interactive, fail-closed approvals"]
  CORE --> SECRETS["warpui_extras secure_storage + ai/api_keys.rs"]
  UI --> CAPS["NEW capability registry over channel/state.rs predicates"]
```

| Spec component | Where it lives or goes |
|---|---|
| `agent_core` | `app/src/ai/agent_sdk/driver/harness/mod.rs`. Extract a backend-capabilities type and a state enum (initializing → ready → running/awaiting-permission → completed/cancelled/failed/interrupted) from `TurnState`/`TurnOutcome` (AGT-01) |
| `agent_acp` | `app/src/ai/agent_sdk/driver/harness/acp/`, as is (protocol v1) |
| `agent_supervisor` | New local runner on `crates/command`. `ProcessTreeJob` alone is not enough: it assigns after spawn, dropping it kills nothing, and the async `Command` breaks away from the job by default on Windows. Unix has no parent-death kill. AGT-02 adds explicit kill-on-close ownership. Stdio framing comes from `app/src/ai/agent_sdk/driver/harness/acp/connection.rs`, which needs a bounded notification channel and a line-length cap |
| `agent_adapters` | `harness/acp/manifest.rs` `default_adapter()`, `claude_code.rs`, `codex.rs`, `gemini.rs`, `pi.rs`. Goose has no `warp_cli::agent::Harness` variant (that enum is matched in about 37 files), so a fork-owned `LocalAgentId` is proposed (AGT-03) |
| `agent_ui_bridge` | `BlocklistAIController::apply_external_harness_event`, `AcpTurnMapper` (UI-01) |
| `service_policy` | `crates/warp_core/src/channel/state.rs`, `crates/http_client`, `crates/warp_server_client/src/graphql_helpers.rs` (FND-02) |
| `workspace_store` | `app/src/app_state.rs`, `app/src/persistence/sqlite.rs`, `app/src/system/shutdown.rs` (PST-01/02) |
| `command_ai` | New small module; today's entry points are `app/src/search/command_search/warp_ai.rs` and `app/src/ai/predict/` (AI-03) |

## 5. Network modes

| Mode | Warp-owned traffic | Configured inference and integrations | Enforcement |
|---|---|---|---|
| Independent (default) | Blocked: `WarpServerConfig::disabled()` plus host guards | Explicitly configured endpoints allowed | App-owned HTTP/GraphQL only (FND-02) |
| Offline | Blocked | Loopback only for app-managed inference | App-owned networking. Third-party runtimes (Goose, MCP servers, shells) are **not** contained unless an OS mechanism is added; the UI says so (SEC-01) |
| Optional services | Off by default | Individual opt-in (self-hosted remote control already exists) | Per service |

## 6. Milestones and exit gates

| Milestone | Work | Exit gate |
|---|---|---|
| **M0 Discovery** | FND-01 (adds the harness, command-AI and rendering rows); map `AcpHarnessRunner`'s server coupling; **upstream sync to bring in the ACP PRs merged after `a2fa9ec4`** (AGT-02.1); REL-01 baseline; re-measure TRM-01 | A server-coupling map exists for `harness/acp`; a pinned upstream revision; the process baseline re-measured against the 2026-10-26 report |
| **M1 Independent terminal** | FND-02/03 (with warp-8jj9z), the SEC-01 foundation (trust store, fail-closed default), PST-01, TRM-01, REL-01 gates; the UI-03 essentials through SYNTH-TERM | Egress test shows no app-initiated Warp calls; no dead enabled commands; a last-known-good snapshot survives a shutdown race and a real reboot; chip/process soak returns to baseline |
| **M2 Native Goose MVP** | AGT-01/02/03, AI-01/02, UI-01, the rest of SEC-01, PST-02, the essentials of UI-02 | The §6.1 thin slice passes on Windows 11 and macOS with Warp endpoints blocked |
| **M3 Multi-agent release** | AGT-04/05, UI-02/03/04, AI-03/04, PST-03, TRM-02/03, REL-02 | Codex/Claude over ACP with capability gating; MCP and diffs; archive; SSH manager; signed builds |
| **M4 Differentiation** | AGT-06/07, PST-04/05, UI-05, AI-05, FND-04, INT-01/02 | Chosen by measured need; daemon/remote security tests before shipping |
| **M5 Research** | AGT-08/09, PST-06 | A written decision per spike |

### 6.1 First thin vertical slice (M2 gate)

1. Behind the new local-agents flag, from a fresh workspace, a `LocalAcpRunner` spawns `goose acp`
   as a supervised child process. There is no PTY and no `ServerApi`.
2. `initialize` negotiates protocol v1 and its capabilities (`app/src/ai/agent_sdk/driver/harness/acp/protocol.rs`).
3. `session/new` opens a native conversation. Events flow through `AcpTurnMapper` →
   `apply_external_harness_event`.
4. A prompt goes to a loopback model (Ollama or LM Studio) using a provider profile that Goose's
   config/env receives.
5. A tool permission request shows an interactive prompt. Deny blocks it; Approve once runs it.
6. Cancel; close the app; reopen; `session/load` or `session/resume` if Goose advertises it, else the
   conversation is marked interrupted and its history is kept.
7. Warp hosts are blocked for the whole run (proxy plus DNS sinkhole), and no request reaches them.
8. Record which existing UI modules needed adaptation (input to AGT-01 and UI-01).

## 7. Spec-level acceptance criteria

Each item file carries its own ACs (`<ID>/AC-n`). These are the cross-cutting gates.

- **SPEC/AC-1**: When Synth Term starts on a fresh profile with Warp hosts unreachable, it shall
  open a working terminal without a login prompt. (FND-02)
- **SPEC/AC-2**: While Synth Term runs in the OSS channel, the app shall make no network request to
  a Warp-operated host, measured by proxy and process-attributed capture. (FND-02)
- **SPEC/AC-3**: The OSS build shall show no enabled command, menu item, shortcut or setting whose
  action can't run in that build. (FND-03)
- **SPEC/AC-4**: When a native agent requests a permission that local policy doesn't explicitly
  allow, Synth Term shall ask the user, and it shall reject the request if the prompt is dismissed
  or the runtime disconnects. (SEC-01, UI-01)
- **SPEC/AC-5**: When the user starts a Goose conversation with an OpenAI, Anthropic or loopback
  profile, Synth Term shall stream the reply in a native conversation without a Warp request or a
  visible Goose TUI. (AGT-03, AI-01, AI-02, UI-01)
- **SPEC/AC-6**: If the agent process exits or sends malformed data, then Synth Term shall mark the
  turn failed and keep the UI and terminals responsive. (AGT-02)
- **SPEC/AC-7**: When Synth Term restarts after a clean exit, a force-kill or an OS restart, it shall
  restore the last-known-good layout and offer, not perform, resumption of each agent
  conversation. (PST-01, PST-02)
- **SPEC/AC-8**: No API key shall appear in SQLite metadata, logs, exports, crash reports or
  command arguments. (SEC-01)

## 8. Verification matrix

| Suite | Key cases | Command or method | Gate |
|---|---|---|---|
| Network independence | First launch, DNS blocked, idle, denied Warp hosts, local model, direct cloud provider | `cargo nextest run -p http_client -p warp_server_client`; proxy and process capture per `warp-qn1be` report shape | M1/M2 |
| Credential handling | Locked/missing store, bad key, profile switch, logs/export, cross-host redirect, child env scope | `cargo nextest run -p ai -E 'test(api_keys)'`; secure_storage tests | M1/M2 |
| ACP contract | Capability mismatch, ordering, backpressure, malformed frames, crash, cancel, allow/deny, resume | `cargo nextest run -p warp -E 'test(acp)'` with `app/src/ai/agent_sdk/driver/harness/acp/testdata/fake_agent.mjs` | M2 |
| Agent behaviour | Real Goose tool call, file edit and diff, interrupted turn; live BYOK opt-in only | Manual on Windows 11 and macOS; CI uses mocks | M2 |
| Workspace recovery | Clean exit, kill, real reboot, shutdown race, corrupt latest generation, duplicate agent | `cargo nextest run -p warp -E 'test(shutdown) or test(app_state) or test(sqlite)'`; manual reboot with log grep "OS session is ending" | M1/M2 |
| PTY lifecycle | Chip create/cancel stress, ConPTY close, child cleanup, unrelated shells untouched | Soak script (TRM-01) plus a process/handle count before and after | M1 |
| UI capability | Unconfigured/configured/unavailable/offline states across menus, palette, shortcuts, settings | `oss_exposure` test (warp-gmong) plus item tests | M1–M3 |
| Distribution | Clean build, SBOM, signing, install/update/rollback, coexistence with Warp, migration | `deploy.ps1 -WhatIf`; signtool verify; SYNTH-TERM identity guard | M3 |

Cross-platform support isn't claimed from a CI compile. Each release lists the OS versions it was
tested on, the agents and capabilities it supports, the sandbox limits and known regressions.

## 9. Decisions (accepted by the owner on 2026-12-16)

Each open decision from the source §9 is resolved by its recommendation.

| Open decision | Recommendation | Alternative |
|---|---|---|
| Persistence schema ownership | Extend the existing SQLite: a snapshot generation column or table, plus `agent_resume_descriptors` keyed by pane | A separate DB file for agent state |
| Provider/agent configuration ownership | Synth stores the profiles (secure storage for keys, settings for metadata) and writes runtime config/env at launch, like `pi.rs` | Let each runtime own its config; Synth only reads it |
| Minimum agent versions | Pin per adapter in `manifest.rs`; refuse with an actionable error below the minimum (like the Codex plugin minimum of 0.4.3) | Warn only |
| Bundle or discover Goose | Discover an installed binary and verify its version; no auto-download (REL-02) | Opt-in verified download later |
| Upstream ACP renderer | Reuse `apply_external_harness_event` and `AcpTurnMapper`; `TurnHost` is the seam for the local runner; no new renderer | — |
| Goose identity in code | A fork-owned `LocalAgentId` enum for native local agents | Add `Harness::Goose` to `warp_cli` (touches about 37 upstream files) |
| INT-02 dependency on PST-04 | Drop it. Self-hosted remote control already ships (`synthet/synth-term-remote`); INT-02 is re-verification plus server-side revocation and audit | Keep it |
| Offline enforcement for third-party agents | Document it as not enforced; show a warning badge in offline mode; OS containment stays research | Windows Firewall per-exe rule (later) |
| Windows secret store | Keep DPAPI per-user files (`crates/warpui_extras/src/secure_storage/windows.rs`) and state it is user-scoped | Move to Credential Manager |
| Cloud-code pruning (FND-04) | Keep unwire-don't-delete; trim only through Cargo features that are default-off in OSS | Delete crates (conflicts on every sync) |
| New feature-flag name | `NativeLocalAgents`, local-only, not in `CLOUD_AGENT_FEATURES` | Lift `AcpHarness` out of the cloud list (also enables cloud code paths) |
| Default resume policy | Ask before resuming agents | Resume pinned agents automatically |

Items that had no single recommendation, proposed by the agent and accepted by the owner on 2026-12-16:

| Open decision | Working choice | Why |
|---|---|---|
| Goose identity (UI-02 disagreed with AGT-01) | `LocalAgentId` everywhere; UI-02 is aligned | `Harness` is sent to the server and matched in about 37 upstream files |
| PR #31 (re-enables `AcpHarness` in OSS) | Hold until ACP approvals fail closed (SEC-01) | The current harness auto-approves permission requests |
| macOS notarization (REL-02) | After M3 | Needs an Apple Developer ID |
| Update-channel design (REL-02) | Start after signing works | Updates must be verified by signature |
| `build_inno_sign_tool_command.ps1` (REL-02) | Delete once `sign.ps1` replaces it | Nothing calls it |
| Subagent concurrency cap (AGT-07) | 2, for the spike | Bounded until there is usage evidence |
| Unlicensed git crates (REL-01) | Decide each after the license inventory | No per-crate facts yet |

Still open, because no recommendation exists yet: minimum Goose and adapter versions (AGT-03, AGT-04), which
built-in agent comes first after Goose (AGT-06), `warp_control_cli` in OSS (INT-01), per-device tokens on the
self-hosted server (INT-02), and each unlicensed crate (REL-01).

## 10. Risks

| Risk | Mitigation |
|---|---|
| The harness code assumes a cloud task (`task_id`, transcript upload, `create_external_conversation`) | M0 coupling map; `LocalAcpRunner` implements `HarnessRunner` without `ServerApi` |
| Goose tools run inside its own runtime, beyond Synth's approvals | Show which approvals Synth enforces; set Goose permission mode through config; no sandbox claims |
| Agent children outlive the UI | `ProcessTreeJob` ownership; explicit detach only in PST-04 |
| Resume repeats side effects | Resumed conversations are interrupted; nothing replays automatically |
| Upstream churn in `app/src/ai/agent_sdk/driver/harness/` (active upstream area) | Keep the new runner in fork-owned files; register it in the fork feature registry (SYNTH-TERM T-1) |
| Fork namespace collisions with upstream Warp | SYNTH-TERM T-5..T-7 identity guard and rename |
| AGPL/MIT boundaries | `cargo deny`, `about.toml`, per-file review before release; not legal advice |

## 11. References

- Source: `synth-term-consolidated-spec-2026-11-26.md`, kept by the owner, not in this repo (§10 holds the
  external references for Warp, forks, ACP, Goose and Codex).
- In repo: `docs/architecture/cloud-surface-audit.md`, `docs/architecture/synth-fork.md`,
  `docs/features/implemented/local-first.md`, `docs/planning/graphql-call-site-inventory.md`,
  `docs/reports/windows-prompt-chip-processes-2026-10-26.md`,
  `docs/reports/synth-term-branding-audit-2026-11-21.md`, `docs/reports/upstream-sync-2026-10-18.md`,
  `specs/self-hosted-remote-control/`, `specs/replay-agent-events-on-restore/`,
  `specs/byok-byoe-enterprise/PRODUCT.md`.
- Merged since the baseline: `specs/LOCAL-FIRST-CLEANUP/spec.md`,
  `docs/reports/synth-term-ui-audit-2026-11-26.md`, `docs/reports/fork-feature-candidates.md`.
- On an unmerged branch: `origin/docs/synth-term-epic:specs/SYNTH-TERM/spec.md`.
- Local only (untracked): `.agents/specs/windows-code-signing.md`.

## Definition of success

Synth Term is useful on its own as a terminal. A user can open a **native Goose conversation**
with their own OpenAI or Anthropic key, or with a local model. They can inspect and approve tool
actions, cancel, and later restore the conversation. None of this needs a Warp account, a
proprietary backend or an inference proxy. Restoration is reliable on Windows and macOS,
settings show what really works, and new ACP backends need no UI redesign.
