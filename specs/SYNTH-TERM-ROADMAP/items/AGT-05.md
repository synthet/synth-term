---
id: AGT-05
title: Native MCP management, workspace context and diff/code review
priority: P1
score: 8
effort: L
depends_on: [AGT-03, SEC-01, UI-01]
milestone: M3
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-05] Native MCP management, workspace context and diff/code review

## Problem
Consolidated spec §5.2 (last three bullets) asks for MCP server profiles with trust, explicit enablement,
per-server credentials and no duplicate tool exposure; context attachments (blocks, files, directories,
selections, diagnostics, git diff) with a preview of what is sent; and native diff review with apply/reject.
On master the MCP stack is shared with Warp Drive, native-agent context is cloud-attachment-shaped, and ACP
file writes land on disk without a review step.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Drive-coupled | `MCPServer` implements `CloudObjectUuid` and `StringModel` (`QueueItem::UpdateMCPServer`, Drive item `WarpDriveMCPServer`) | `app/src/ai/mcp/mod.rs` |
| Exists, local | File-based MCP configs per provider (Warp `.warp/.mcp.json`, Claude `.claude.json`/`.mcp.json`, Codex `.codex/config.toml`, Agents `.agents/.mcp.json`), scanned per working directory; behind Cargo feature `local_fs` | `app/src/ai/mcp/file_based_manager.rs` `FileBasedMCPManager::get_servers_for_working_directory`; `MCPProvider` in `mod.rs` |
| Exists | Templatable servers with OAuth credentials in secure storage | `app/src/ai/mcp/templatable_manager/native.rs` `save_credentials_to_secure_storage` |
| Conflict with SEC-01 | Legacy CLI MCP server static env vars stored as JSON text in SQLite table `mcp_environment_variables` | `app/src/persistence/sqlite.rs` `upsert_mcp_server_environment_variables`; read in `mod.rs` `fill_environment_variables` |
| Exists, reusable | `ResolvedMCPServers` → ACP `McpServer` list passed to `session/new`; tool calls stamped with `McpServerIdentity` | `app/src/ai/agent_sdk/driver/harness/mod.rs` `ResolvedMCPServers`; `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `mcp_server_for_acp`, `tool_call_server_identity` |
| Cloud-shaped | Driver MCP startup for cloud runs | `app/src/ai/agent_sdk/driver/mcp_startup.rs` |
| Cloud-shaped | ACP attachments resolve cloud task attachments via `AIClient` into resource links | `app/src/ai/agent_sdk/driver/harness/acp/attachments.rs` `AttachmentResolver` |
| Exists | Built-in agent context model (blocks, files, selections) | `app/src/ai/blocklist/context_model.rs` |
| Partial | ACP edits are mapped to `ApplyFileDiffs` for display (`first_diff`, `render_diff`) | `app/src/ai/agent_sdk/driver/harness/acp/mapping.rs` |
| Gap | `fs/write_text_file` writes immediately after a deny-only policy check; no review | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `write_text_file` |
| Exists | Git diff / code review UI | `app/src/code_review/code_review_view.rs`; `app/src/ai/blocklist/diff_storage.rs` |
| Gated | MCP servers page is planned to require a backend in OSS | warp-pito4 (LOCAL-FIRST-CLEANUP T-5), `specs/LOCAL-FIRST-CLEANUP/spec.md` AC-10/AC-11 |

## Proposed change
1. **Local MCP profiles without Drive**: build the native agent's MCP list from `FileBasedMCPManager` (Warp and
   Agents providers) plus a Synth-owned profile file (reuse the `.warp/.mcp.json` format; no new store, owner to
   confirm). Each profile: transport (stdio/HTTP), enabled flag, per-workspace trust, timeout, env/header keys
   whose **values** live in secure storage (reuse `write_to_secure_storage`). Convert with the existing
   `JSONMCPServer` → `mcp_server_for_acp` path and pass in `session/new`.
2. **No double exposure**: if the agent has its own MCP config (Claude/Codex configs detected by
   `MCPProvider::Claude`/`Codex`; Goose extensions, verify at pinned version), show those as read-only "agent-owned"
   and do not also pass the same server name through ACP. Deduplicate by server name + command/URL.
3. **SEC-01 fix for legacy env vars**: stop writing new values to `mcp_environment_variables`; migrate existing rows
   to secure storage on first launch, then clear the column (owner accepted migration; PST-01 schema version).
4. **Local context attachments**: a `LocalContextResolver` (`app/src/ai/local_agents/context.rs` (new)) that turns
   selected terminal blocks, files, directories (listing only), editor selection, diagnostics and `git diff` into
   ACP prompt content blocks, honouring `prompt_capabilities`. A preview chip lists every item and byte count before
   send; nothing is attached implicitly. Reuse `context_model.rs` selection state; no `AIClient`.
5. **Diff review**: when policy (AGT-02 broker) says "ask" for `fs/write_text_file` or an edit tool call, render the
   proposed change with the existing diff UI (`ApplyFileDiffs` block + `code_review` components) and offer
   Apply / Reject. Reject answers the agent with an error; Apply writes. "Allow for this session" is scoped to the
   session and path prefix, revocable (SEC-01).

## Scope / non-goals
- In: MCP profiles for native agents, dedupe, legacy env-var migration, context attachments with preview, diff review.
- Not: Drive-synced MCP, MCP gallery, cloud MCP startup (stay as upstream ships them, gated).
- Not: whole-workspace upload or indexing (spec forbids implicit upload).

## Acceptance criteria
- **AGT-05/AC-1**: When a native agent session starts in a trusted workspace, Synth Term shall pass only the MCP servers that are enabled for that workspace.
- **AGT-05/AC-2**: If an MCP server is defined both in the agent's own config and in Synth Term's profiles, then Synth Term shall pass it to the agent at most once.
- **AGT-05/AC-3**: Synth Term shall store MCP env and header secret values only in secure storage, never in SQLite or exported config.
- **AGT-05/AC-4**: When the user attaches context to a prompt, Synth Term shall send exactly the items, with sizes, shown in the preview before sending.
- **AGT-05/AC-5**: When the agent proposes a file write that policy marks as needing approval, Synth Term shall write the file only after the user applies the displayed diff.
- **AGT-05/AC-6**: When the user rejects a proposed write, Synth Term shall return an error result to the agent, leaving the file unchanged.
- **AGT-05/AC-7**: When an MCP server fails to start or times out, Synth Term shall continue the session without that server while naming it in the conversation.
- **AGT-05/AC-8**: While the MCP servers page lists agent-owned servers, it shall mark them read-only, never writing the agent's config.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp -E 'test(mcp)'` (existing `file_based_manager_tests.rs` pattern) + new `test(local_agents) and test(context)`; `fake_agent.mjs` scenario that issues `fs/write_text_file` to assert reject leaves the file unchanged; migration test on a fixture SQLite with a `mcp_environment_variables` row |
| macOS | same |
| Linux | same, in CI |

Manual: Goose session with one stdio MCP server enabled and one disabled; inspect the `session/new` payload in debug log (redacted).

## Security / license review
- MCP tool output and repository instructions are untrusted (spec §5.1); never auto-expand trust from tool output.
- Secret values are never logged; the `session/new` debug log redacts env/header values.
- Migration must be reversible-safe: read old row, write secure storage, verify, then clear.

## Overlaps and existing work
- warp-pito4 (LOCAL-FIRST-CLEANUP T-5): when native local agents are configured, the MCP page is "available"; agree on one predicate. AC-8 restates its AC-11 for native agents; do not duplicate the page work.
- SEC-01 owns trust model and secure storage backends; PST-01 owns the schema version used by the migration.
- UI-01 renders approval and diff blocks; this item supplies the content and decisions.

## Decisions (recommended options accepted 2026-12-16)
- Synth-owned profile file reusing `.warp/.mcp.json` (recommended) vs a new settings section.
- Migrate legacy MCP env vars now (recommended, SEC-01) vs leave them until FND-04.

## References
- Consolidated spec §5.1 (credentials, untrusted content), §5.2 (MCP, context, diff bullets), §8 credential row.
