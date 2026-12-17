---
id: AGT-04
title: Native Codex and Claude Code adapters; capability negotiation
priority: P1
score: 8
effort: L
depends_on: [AGT-02, UI-01]
milestone: M3
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-04] Native Codex and Claude Code adapters; capability negotiation

## Problem
Consolidated spec §5.2 ("Next: Codex app-server or validated ACP adapter; Claude Code supported SDK/ACP
adapter") and §6.2 want structured Codex and Claude Code conversations next to Goose, with features
hidden or marked when an agent does not support them. The CLI-in-terminal path must keep working.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Built-in ACP adapters on PATH: Claude `claude-code-acp` (alt `claude-agent-acp`, npm `@agentclientprotocol/claude-agent-acp`, wraps `claude`); Codex `codex-acp`; Gemini `gemini --experimental-acp` | `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `default_adapter` |
| Exists | Per-harness environment prep reused by ACP: `prepare_claude_environment_config`, `prepare_codex_environment_config`, `publish_skills_for_codex` | `app/src/ai/agent_sdk/driver/harness/claude_code.rs`, `app/src/ai/agent_sdk/driver/harness/codex.rs` (imported in `app/src/ai/agent_sdk/driver/harness/acp/mod.rs`) |
| Exists | PTY harnesses with transcript-based resume (`ClaudeResumeInfo`, `CodexResumeInfo`) | `app/src/ai/agent_sdk/driver/harness/claude_code.rs`, `app/src/ai/agent_sdk/driver/harness/codex.rs`, `app/src/ai/agent_sdk/driver/harness/mod.rs` `ResumePayload` |
| Exists | PTY fallback when no adapter is found (Claude/Codex only) | `app/src/ai/agent_sdk/driver/harness/mod.rs` `apply_transport_fallback`, `TransportFallbackReason` |
| Exists | Capability data from `initialize`: `load_session`, `prompt_capabilities`, `session_capabilities`, steering, extra keys (logged only) | `app/src/ai/agent_sdk/driver/harness/acp/protocol.rs` `InitializeResponse`; logged in `AcpHarnessRunner::start` |
| Missing upstream fix | #16905 (2026-11-18) starts Claude ACP sessions in Manual (`default`) permission mode; without it `claude-agent-acp` ≥ 0.101.0 starts in Auto and decides tool calls itself, bypassing client approvals | not on master (last upstream sync `a2fa9ec4` = upstream `abb3fe33`) |
| Missing | Codex app-server integration (no `app-server` code in `app/src`) | — |
| Missing | Capability matrix surfaced in UI | — |
| Windows gap | Local child harnesses reject PowerShell ("require bash, zsh, or fish") | `app/src/pane_group/pane/local_harness_launch.rs` `validate_local_harness_shell` |
| Exists (PTY) | CLI-agent session tracking, plugins and hooks for PTY agents | `app/src/terminal/cli_agent_sessions/` |

## Proposed change
1. **Claude Code over ACP locally**: `LocalAgentId::ClaudeAcp` uses the existing default adapter names; spawn via
   AGT-02 (no shell, so the PowerShell restriction does not apply). Call `prepare_claude_environment_config` and,
   after the upstream sync, the #16905 `permissions.defaultMode = "default"` step so Claude asks before acting.
   Auth stays with the user's own Claude login or API key (verify supported auth and distribution terms for
   `claude-agent-acp` at pinned version; spec §9 provider terms row).
2. **Codex over ACP locally**: `LocalAgentId::CodexAcp` via `codex-acp` (recommended first). Set Codex's own
   approval policy to ask (verify config key at pinned version) so approvals reach the client. Codex app-server
   is a follow-up spike only if `codex-acp` lacks needed features (owner accepted).
3. **Capability negotiation**: a `LocalAgentCapabilities` struct (new, in `app/src/ai/local_agents/` (new)) filled from
   `InitializeResponse` + `NewSessionResponse` config options: resume/load, image/resource prompts, steering,
   model selection, modes, fs read/write. UI-01/UI-02 read it to hide or disable unsupported controls, with a
   tooltip naming the missing capability.
4. **Fallback**: when the adapter binary is missing, offer "Run <agent> in terminal" (existing PTY path) instead of
   failing; never silently switch.
5. **Adapter health**: on start, log adapter name/version from `initialize.agent_info`; refuse adapters below a
   fork-pinned minimum per agent (versions verified at pinned version, not invented).

## Scope / non-goals
- In: Claude and Codex native sessions, capability struct, UI gating hooks, PTY fallback offer.
- Not: OpenCode/Gemini/Hermes (AGT-06), MCP management (AGT-05), subscription/OAuth flows beyond what the
  vendor CLI already supports (spec §9).
- Not: removing PTY CLI-agent support or its plugins.

## Acceptance criteria
- **AGT-04/AC-1**: When the user starts a Claude Code native conversation with `claude-agent-acp` installed, Synth Term shall open the session in a permission mode that sends tool approvals to the client.
- **AGT-04/AC-2**: When the user starts a Codex native conversation with `codex-acp` installed, Synth Term shall stream its turn as native blocks and route its approval requests to the client.
- **AGT-04/AC-3**: When an agent's `initialize` response lacks a capability (resume or load, image prompts, steering, model selection), Synth Term shall hide or disable the matching control and name the missing capability.
- **AGT-04/AC-4**: If the adapter for the selected agent is not installed, then Synth Term shall offer to run the agent's CLI in the terminal, starting it only on the user's choice.
- **AGT-04/AC-5**: While the default shell is PowerShell on Windows, starting a native Claude or Codex conversation shall succeed.
- **AGT-04/AC-6**: If the adapter reports a version below the fork-pinned minimum, then Synth Term shall refuse the start and show the required version.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp -E 'test(local_agents) and test(capabil)'` with `fake_agent.mjs` variants that omit `loadSession` / steering; manual: real `claude-agent-acp` and `codex-acp` under PowerShell as default shell |
| macOS | same unit tests; manual with both adapters |
| Linux | unit tests in CI |

Regression: `cargo nextest run -p warp -E 'test(/agent_sdk::driver::harness::(acp|claude_code|codex)::/)'` stays green after the upstream sync.

## Security / license review
- Claude Code is proprietary; `claude-agent-acp` and `codex-acp` licences, auth methods and redistribution terms
  must be checked at pinned versions. Synth Term only launches user-installed binaries.
- Approval bypass risk: verify each adapter's default mode actually asks the client (AC-1/AC-2 tests with a
  write-file prompt), otherwise label "agent-enforced approvals" in UI.

## Overlaps and existing work
- AGT-02.1 (upstream ACP sync) delivers #16905; this item depends on it.
- warp-w211k (Claude update-plugin chip on PowerShell hooks) concerns the PTY plugin path, not this one.
- warp-i06tj (LOCAL-FIRST-CLEANUP T-7, capability-aware toolbar chips, done) uses the same "hide what is unsupported" rule for CLI-agent chips; reuse its helper pattern.
- UI-01/UI-02 own the rendering and selector; this item provides capability data.

## Decisions (recommended options accepted 2026-12-16)
- Codex via `codex-acp` first (recommended) vs app-server first.
- **Still open:** minimum adapter versions (verify at pinned versions).

## References
- Consolidated spec §5.2, §6.2 (Codex, Claude Code rows), §9 (provider terms).
- Upstream #16905 "Start Claude ACP sessions in Manual permission mode by default" (merge `7599c843` upstream; not on master).
- Codex: https://github.com/openai/codex.
