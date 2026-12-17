---
id: PST-02
title: Native and CLI agent session identity and safe resume
priority: P0
score: 9
effort: L
depends_on: [PST-01, AGT-01]
milestone: M2
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [PST-02] Native and CLI agent session identity and safe resume

## Problem
After a restart, the layout comes back but every agent conversation in it is gone. A Claude Code or
Codex session that ran in a pane cannot be resumed from Synth Term, because the agent's native
session id was only ever held in memory. The existing resume code for third-party harnesses fetches
transcripts from the Warp server. Source spec §5.5 (level B) asks for the following:
- an `AgentResumeDescriptor` per pane;
- resume policies, with "ask" as the default;
- typed argv;
- no replay of in-flight actions or of stored escalation flags;
- no duplicate launch;
- manual recovery when a session or executable is missing.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | CLI agents send structured events (OSC 777, versioned JSON) that carry `session_id`, `cwd` and `project` | `app/src/terminal/cli_agent_sessions/event/mod.rs` `CLIAgentEvent`, `parse_event`; `app/src/terminal/cli_agent_sessions/event/v1.rs` |
| Partial | `session_id` is held in memory only, in `CLIAgentSessionContext`, inside a model keyed by the in-memory `EntityId` of the terminal view, so it is lost on exit | `app/src/terminal/cli_agent_sessions/mod.rs` `CLIAgentSessionsModel::register_listener`, `CLIAgentSessionsModel::update_from_event`, `CLIAgentSession::apply_event` |
| Partial | Only agents with a plugin manager report `session_id`: Claude, plus Codex, OpenCode and Gemini behind flags. Goose and the other detected agents have no source for it | `app/src/terminal/cli_agent_sessions/plugin_manager/mod.rs` `plugin_manager_for_with_shell`; `app/src/terminal/cli_agent.rs` `CLIAgent` |
| Exists | Windows Claude hooks send `session_id` | `scripts/claude-warp-hooks/WarpCommon.ps1` |
| Exists | A precedent for per-pane restore ids: `conversation_ids_to_restore` and `active_conversation_id` in `terminal_panes` | `app/src/app_state.rs` `TerminalPaneSnapshot`; `app/src/persistence/sqlite.rs` `read_node` |
| Conflict | `ResumePayload::{Claude,Codex}` is built from the **server** transcript endpoint (`fetch_transcript_envelope` via `HarnessSupportClient`) | `app/src/ai/agent_sdk/driver/harness/mod.rs`, `app/src/ai/agent_sdk/driver/harness/claude_code.rs` and `app/src/ai/agent_sdk/driver/harness/codex.rs` `fetch_resume_payload` |
| Conflict | The resume command lines are shell strings that carry bypass flags: `claude --resume <id> --dangerously-skip-permissions`, `codex resume --dangerously-bypass-approvals-and-sandbox ...`. They are evidence of the syntax only, not builders to reuse | `app/src/ai/agent_sdk/driver/harness/claude_code.rs` `claude_command`; `app/src/ai/agent_sdk/driver/harness/codex.rs` `codex_command` |
| Partial | ACP `session/resume` planning (`plan_session`, `open_session`, `supports_resume`) exists, but it rehydrates from an uploaded CLI transcript | `app/src/ai/agent_sdk/driver/harness/acp/resume.rs` `rehydrate_cli_session` |
| Exists | Local agent conversation records with a retention cap of 200 | `app/src/persistence/agent.rs` `MAX_PERSISTED_CONVERSATION_COUNT` |
| Missing | A descriptor table, a resume policy setting, a resume prompt and duplicate-launch protection | — |
| Exists | Reference: upstream orchestration restore, server-side and not reusable as is | `specs/replay-agent-events-on-restore/TECH.md`, `specs/REMOTE-1373`, `specs/REMOTE-1503` |

## Proposed change
1. **Descriptor table.** Add a new diesel migration with `agent_resume_descriptors`:
   - Columns: `pane_uuid` (the same bytes as `TerminalPaneSnapshot.uuid`), `backend_id`
     (`CLIAgent` serialized name or ACP manifest id), `native_session_id`, `working_directory`,
     `executable` (resolved path), `execution_context` (local, WSL, SSH host alias), the optional
     `provider_profile_id`, `last_seen`, `state` (`active`, `interrupted`, `archived`), `pinned`,
     `resume_policy` and `schema_version`.
   - It is **not** in `save_app_state`'s delete list. Rows are pruned only when the pane uuid is gone
     from every retained generation (PST-01) or when PST-03 archives them.
   - It has no columns for credentials, env, argv or flags.
2. **Capture.** In `CLIAgentSessionsModel::update_from_event` and `register_listener`, upsert the
   descriptor through a new `ModelEvent::UpsertAgentResumeDescriptor` whenever `session_id`,
   `cwd` or status changes. The pane uuid is resolved from the terminal view. The model keeps
   `EntityId` as its in-memory key.
3. **Restore flow.**
   - On restore, every descriptor in `active` becomes `interrupted`. The pane shows a banner
     ("Claude Code session <short id> was running here. Resume / Dismiss").
   - The default policy is **ask** (spec.md §9). Settings offer terminal only, ask, auto for pinned
     agents and auto for all (an explicit opt-in).
   - The banner and the pane menu have a "Pin agent" toggle, which sets `pinned`.
4. **Safe launch.** `resume_argv(backend, session_id) -> Option<Vec<OsString>>`, in
   `app/src/terminal/cli_agent_sessions/resume.rs` (new), returns typed argv with no permission-bypass
   flags. Claude is `claude --resume <id>`; Codex is `codex resume <id>` (syntax taken from the
   existing harness builders; verify at pinned version). OpenCode and Gemini are
   added only after their syntax is verified at the pinned versions.
5. **Checks before launch.**
   - The executable resolves and its version meets the minimum in the plugin manager.
   - The cwd exists; otherwise show "moved repo, pick directory".
   - The execution context is reachable.
   - No other pane holds the same `(backend_id, native_session_id)` in `active`.
   - On failure, keep the history and show manual instructions.
6. **Native ACP.** When AGT-02/03 lands, `LocalAcpRunner` writes the same descriptor with
   `backend_id = goose` (or another manifest id). On resume it uses `session/load` or
   `session/resume` only if `initialize` advertised it (reuse `plan_session`/`open_session`
   without the server transcript); otherwise it shows the conversation as interrupted with its
   history kept. A turn that was in flight is never re-sent.

## Scope / non-goals
- In scope: level B for local CLI agents that report a session id, and for the native ACP runner.
- Not in scope:
  - Reconstructing a conversation from scrollback.
  - Resuming agents without a session-id source (Goose PTY, Amp and others), which get
    "terminal only".
  - Remote and SSH resume beyond recording `execution_context` (PST-05).
- No server transcript fetch on any OSS path.

## Acceptance criteria
- **PST-02/AC-1**: When a CLI agent event carries a `session_id`, Synth Term shall persist a
  descriptor keyed by the pane uuid before the next snapshot save completes.
- **PST-02/AC-2**: The descriptor store shall contain no API key, token, environment value, argv or
  permission flag, as checked by a schema test and a redaction test.
- **PST-02/AC-3**: When Synth Term restores a pane whose descriptor was `active`, it shall mark the
  descriptor `interrupted` and show a resume prompt without launching the agent.
- **PST-02/AC-4**: When the user accepts resume, Synth Term shall launch the agent with typed argv
  from `resume_argv` that contains no `--dangerously-*` or sandbox-bypass flag.
- **PST-02/AC-5**: If the executable, cwd or session is missing, then Synth Term shall keep the
  pane history and show manual recovery steps instead of launching.
- **PST-02/AC-6**: If another pane already has the same backend and session id active, then
  Synth Term shall refuse a second launch and focus the existing pane.
- **PST-02/AC-7**: Where the resume policy is "auto for pinned agents", Synth Term shall resume
  only descriptors the user pinned.
- **PST-02/AC-8**: When a native ACP conversation is reopened, Synth Term shall reattach it
  through `session/load` or `session/resume` without contacting a Warp server if the agent
  advertised either, or else show it as interrupted with its history.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Manual: Claude Code through the PowerShell hooks in 2 panes in the same repo; reboot; resume one and dismiss the other; check that `claude` gets `--resume <id>` with no bypass flag (Process Explorer command line) |
| macOS | The same with Codex and Claude; force-kill instead of reboot; missing-cwd case (rename the repo dir) |
| Linux | Unit and integration only |
| All | `cargo nextest run -p warp -E 'test(cli_agent_sessions) or test(resume_descriptor) or test(sqlite)'`: descriptor upsert from `CLIAgentEvent`; restore turns active into interrupted; `resume_argv` table test per backend; duplicate refusal; redaction. ACP: `cargo nextest run -p warp -E 'test(acp) and test(resume)'` against `app/src/ai/agent_sdk/driver/harness/acp/testdata/fake_agent.mjs`, with and without the resume capability |

## Security / license review
- Resume launches user-installed binaries:
  - Resolve them through PATH and the same discovery as `plugin_manager`.
  - Record the resolved path in the descriptor and refuse if it changed, unless the user confirms.
- No shell string interpolation of a session id: validate ids as UUIDs or an agent-specific
  pattern before argv.
- Permission-bypass flags are never persisted or re-applied (source spec: "never replay stored
  escalation flags").
- Session ids are not secrets, but they do identify local transcripts, so keep them out of
  telemetry.

## Overlaps and existing work
- PST-01: the generations decide pruning.
- AGT-01/AGT-02/AGT-03: the native runner; only PST-02.4 depends on them.
- UI-02: the conversation manager lists descriptors.
- TRM-03: the restored pane shows agent identity and status.
- SYNTH-TERM T-9 renames CLI-agent prompts in `app/src/terminal/cli_agent_sessions/`, so
  coordinate edits to the same files.
- Upstream: warpdotdev/warp PR #14956 and design #14960 (agent restoration);
  supersistence/warp-claude-resume (GitHub) and Herdr as references only.

## Decisions (recommended options accepted 2026-12-16)
- **Default policy:** recommend ask. Alternative: auto-resume pinned.
- **Agents without a plugin:** recommend detecting Codex and Claude session ids from their own
  session stores at pinned versions only if hooks prove insufficient (verify at pinned version).
  Alternative: terminal only.
- **Descriptor retention:** recommend following PST-01 generations, plus a 30-day archive in
  PST-03 (owner accepted).

## References
- Source spec §5.5 (level B, data model, resume policies, CLI adapter candidates).
- `specs/replay-agent-events-on-restore/PRODUCT.md` (cursor and dedupe ideas).
- Upstream PR #14956 and #14960 (read-only).
