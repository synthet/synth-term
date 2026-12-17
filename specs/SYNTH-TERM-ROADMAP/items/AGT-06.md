---
id: AGT-06
title: "Additional native adapters: OpenCode, Gemini CLI, Hermes, others"
priority: P2
score: 6
effort: M per adapter
depends_on: [AGT-02, AGT-04]
milestone: M4
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-06] Additional native adapters: OpenCode, Gemini CLI, Hermes, others

## Problem
Consolidated spec §5.2 ("OpenCode, Gemini CLI, Hermes and others follow based on capability matrix") and §6.2
list more ACP-capable runtimes. Each one should be a small, versioned adapter entry, not new plumbing, and should
only ship once its capabilities are measured.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Gemini built-in ACP launch `gemini --experimental-acp` and `prepare_gemini_environment_config` | `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `default_adapter`; `app/src/ai/agent_sdk/driver/harness/gemini.rs` |
| Not drivable | `Harness::OpenCode` is `HarnessKind::Unsupported` over PTY and rejected by `acp_harness_kind`; no `default_adapter` arm | `app/src/ai/agent_sdk/driver/harness/mod.rs` `harness_kind`, `acp_harness_kind` |
| PTY detection only | `CLIAgent::OpenCode`, `CLIAgent::Hermes`, `CLIAgent::Goose` and others (Amp, Droid, Copilot, Auggie, Cursor, Vibe, Kiro, ...) | `app/src/terminal/cli_agent.rs` `CLIAgent` |
| Exists, reusable | Strict manifest schema v1 (`schema_version`, `harness`, `acp { program, args }`, `auth`) with bare-filename program check | `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs` `read_manifest`, `resolve_sidecar_program` |
| Missing | User-declared ACP agents; capability matrix document | — |

## Proposed change
1. **Adapter table entries** in `app/src/ai/local_agents/` (new; AGT-01 `LocalAgentId`) for:
   - Gemini CLI: reuse `gemini --experimental-acp` and `prepare_gemini_environment_config` (verify flag name at pinned version).
   - OpenCode: ACP subcommand (verify `opencode acp` exists at pinned version).
   - Hermes Agent: only if it ships an ACP mode at the pinned version; otherwise it stays a PTY CLI agent.
2. **Custom ACP agent** (recommended, owner accepted): a user file in the Synth Term config dir using the
   existing manifest schema v1 shape (program resolved on PATH or absolute, args, optional auth check), loaded
   with the same strict `serde(deny_unknown_fields)` rules. Marked "unverified agent" in UI; same fail-closed
   approvals as built-ins. This covers "others" without per-agent code.
3. **Capability matrix** `docs/features/planned/native-agent-capabilities.md` (new): per agent and pinned version,
   the `initialize` capabilities observed (resume/load, prompt types, steering, model select, MCP, fs, permissions
   routed to client or not), Windows/macOS status, licence. Generated from a probe run with the AGT-02 runner
   against each installed adapter; no numbers invented.
4. Each adapter ships behind `NativeLocalAgents` and is listed in the selector (UI-02) only when its probe passes.

## Scope / non-goals
- In: Gemini, OpenCode, Hermes evaluation and entries; custom-agent manifest; capability matrix.
- Not: OpenClaw gateway/orchestration (AGT-07/INT-01), cloud runner changes, bundling any adapter.

## Acceptance criteria
- **AGT-06/AC-1**: When a supported additional adapter is installed at or above its pinned version, Synth Term shall start it as a native conversation through the same runner as Goose.
- **AGT-06/AC-2**: When the user declares a custom ACP agent with a valid manifest, Synth Term shall list it as unverified and start it with fail-closed approvals.
- **AGT-06/AC-3**: If a custom agent manifest has unknown fields, an unsupported `schema_version` or a non-resolvable program, then Synth Term shall reject it with the reason, without starting any process.
- **AGT-06/AC-4**: The capability matrix shall list, for each adapter shown in the selector, the version tested and each capability observed.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp -E 'test(local_agents) and test(manifest)'` (pattern `app/src/ai/agent_sdk/driver/harness/acp/manifest_tests.rs`); probe script output committed to the matrix |
| macOS | same |
| Linux | same, in CI |

## Security / license review
Licences are "reported" in the spec (Hermes MIT, OpenCode unspecified); verify each at pinned version before listing.
Custom agents run arbitrary local programs the user named; no download, no shell, explicit "unverified" label.

## Overlaps and existing work
- AGT-04 provides the capability struct and gating; this item only adds entries and data.
- The cloud `default_adapter` table stays upstream-owned; local entries live in the fork module to avoid sync conflicts.

## Decisions (recommended options accepted 2026-12-16)
- Ship the custom-agent manifest (recommended) vs built-ins only.
- **Still open:** which of Gemini/OpenCode/Hermes first (recommend by probe results).

## References
- Consolidated spec §5.2, §6.2 (OpenCode, Hermes rows).
- Hermes Agent: https://github.com/NousResearch/hermes-agent; OpenCode: https://github.com/anomalyco/opencode.
