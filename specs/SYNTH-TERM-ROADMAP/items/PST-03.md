---
id: PST-03
title: Project workspaces, searchable archive, export/import and pinned sessions
priority: P1
score: 8
effort: L
depends_on: [PST-01, PST-02]
milestone: M3
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [PST-03] Project workspaces, searchable archive, export/import and pinned sessions

## Problem
When a user closes a pane on purpose, its history is deleted at once. There is no way to find an
earlier terminal or agent session, to pin one for later, or to carry a workspace to another machine.
Source spec §5.5 says intentional closures go to an archive and are not resurrected automatically.
Users want "project conversations" (upstream #14720) and project tab layouts (samithaj
project-tabs-layout branch).

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Conflict | Closing a pane on purpose (`DetachType::Closed`) clears its conversations and sends `ModelEvent::DeleteBlocks`. Cmd-K also deletes blocks | `app/src/pane_group/pane/terminal_pane.rs` (`delete_blocks`, `Event::BlockListCleared`); `app/src/pane_group/pane/mod.rs` `DetachType` |
| Exists | `DetachType::HiddenForClose` is the temporary hide used for undo-close | `app/src/pane_group/pane/mod.rs` |
| Partial | History is capped at the newest 100 blocks per pane. The doc comment names `MAX_BLOCK_COUNT_PER_SESSION`, but the constant is `MAX_TERMINAL_BLOCKS_TO_PERSIST_PER_SESSION` | `app/src/persistence/block_list.rs` `get_all_restored_blocks` |
| Exists | Saving a layout as a YAML launch config, built from a snapshot | `app/src/launch_configs/launch_config.rs` `LaunchConfig::from_snapshot`; `app/src/launch_configs/save_modal.rs` |
| Exists | Pinned tabs and tab groups are persisted | `app/src/app_state.rs` `TabSnapshot.pinned`, `TabGroupSnapshot.pinned` |
| Partial | A projects table (`path`, `added_ts`, `last_opened_ts`) and its model; the events are marked "#pod-code-mode wip" | `crates/persistence/src/schema.rs` `projects`; `app/src/projects.rs` `ProjectManagementModel`; `app/src/persistence/sqlite.rs` `save_project` |
| Exists | `workspace_metadata` (repo_path, navigated/modified/queried timestamps) | `crates/persistence/src/schema.rs` |
| Partial | An agent conversation list and query, built for built-in and cloud conversations | `app/src/ai/agent_conversations_model.rs`, `app/src/ai/agent_conversations_model/query.rs` `query_conversation_entries` |
| Missing | An archive for closed panes, a search over terminal history across sessions, pinned sessions, and export/import of history or descriptors | — |

## Proposed change
1. **Archive on close.**
   - On `DetachType::Closed`, move the pane's blocks and its PST-02 descriptor to the archive,
     instead of deleting them, when the setting "Keep closed sessions in archive" is on (recommend
     on, 30 days or 50 panes, owner accepted).
   - Implementation: an `archived_at` column on `terminal_panes`, and an `archived_panes` table
     (pane uuid, title, cwd, project path, closed_at, pinned). Blocks keep their `pane_leaf_uuid`.
   - Cmd-K clearing still deletes, because it is an explicit erase.
2. **Archive view.**
   - A panel or palette entry lists archived and pinned sessions, grouped by project (the
     `projects` path prefix of cwd).
   - Search is plain text over block commands and the `pwd`/`git_branch` columns. Full-text
     search of output is optional (SQLite FTS5; verify the build flags at the pinned
     libsqlite3-sys).
   - "Reopen" restores the pane with its history into a new tab. The agent is not resumed until the
     PST-02 prompt.
3. **Pinned sessions.** Pinning exempts a pane or descriptor from archive retention and from
   PST-01 pruning. Reuse the existing pinned-tab UI idiom.
4. **Project workspaces.** Bind a launch config to a project path and offer "Open project
   workspace", reusing `LaunchConfig` and `ProjectManagementModel`. No new layout format.
5. **Export/import.**
   - Export writes a versioned bundle: the launch-config YAML, block history as JSON with
     stylized output decoded to text, and descriptors without paths outside the project
     (owner accepted).
   - Import is additive and never overwrites the current session.

## Scope / non-goals
- In scope: local archive, search, pinning, project layout and file export/import.
- Not in scope:
  - Cloud sync.
  - Warp Drive objects (gated off in OSS).
  - Merging agent-native transcript stores, which stay owned by their harness.
- Archived agents are never resurrected automatically.

## Acceptance criteria
- **PST-03/AC-1**: When the user closes a terminal pane while archiving is on, Synth Term shall keep
  its blocks and descriptor as an archived session instead of deleting them.
- **PST-03/AC-2**: When an archived session passes the retention limit and is not pinned, Synth Term
  shall delete its blocks and descriptor.
- **PST-03/AC-3**: When the user searches the archive, Synth Term shall return the matching archived
  and pinned sessions by command text, cwd or branch.
- **PST-03/AC-4**: When the user reopens an archived session, Synth Term shall restore its history
  in a new tab without launching any agent process.
- **PST-03/AC-5**: When the user exports a workspace, Synth Term shall write a versioned bundle with
  no credentials and no environment values.
- **PST-03/AC-6**: When the user imports a bundle, Synth Term shall add its tabs and history
  without changing the current session or existing archive rows.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Manual: close 3 panes, search the archive, reopen one, check the history; export, then import on a second profile |
| macOS | The same, with the bundle moved across machines |
| Linux | Unit and integration only |
| All | `cargo nextest run -p warp -E 'test(sqlite) or test(launch_config) or test(archive)'`: archive-on-close versus Cmd-K delete; retention pruning that respects pins; a round trip through `LaunchConfig::from_snapshot`; an import that leaves existing rows intact; a credential scan of the exported bundle |

## Security / license review
- An export can contain command output with secrets typed into the terminal. Run the existing
  secret redaction (`crates/secret_redaction`) over the bundle and warn before saving.
- The import parser must reject unknown versions and oversized files.
- No new licenses.

## Overlaps and existing work
- PST-01: generations and pruning.
- PST-02: descriptors.
- UI-02: the local conversation manager, which should share the archive list instead of building a
  second one.
- LOCAL-FIRST-CLEANUP T-10 (`warp-j6opu`, the settings IA spec): the "Sessions & Workspaces"
  settings group (`specs/LOCAL-FIRST-CLEANUP/tasks.md`).
- Zap fork: CLI and subagent history fixes, reference only
  (`docs/reports/fork-feature-candidates.md`).

## Decisions (recommended options accepted 2026-12-16)
- **Archive default:** recommend on, 30 days or 50 panes. Alternative: off by default.
- **Full-text search of output:** recommend commands only first, with FTS5 later.
- **Export format:** recommend a directory or zip of YAML and JSON. Alternative: a single SQLite
  file.

## References
- Source spec §5.5 ("intentional closures go to archive").
- Upstream #14720 (project conversations, read-only).
- samithaj/warp `project-tabs-layout` branch (reference only).
