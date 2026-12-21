---
id: MCP-03
title: Manage windows, tabs, groups and panes by ID
priority: P1
effort: L
milestone: M2
depends_on: [MCP-01, MCP-06]
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-03] Manage windows, tabs, groups and panes by ID

## Problem

An agent opens two tabs for a build and groups them while the user works
in another tab. Tab order, selection and focus can change between calls.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Exists | `create_tab` returns nested window.id and tab.id with counts using the active index | `app/src/local_control/handlers/layout.rs` |
| Conflict | Window and tab creation share strict `TabCreateParams` containing only tab_type | `crates/local_control/src/protocol.rs` |
| Partial | UUID, optional name, color, collapsed and pinned state | `app/src/workspace/tab_group.rs` |
| Gap | Selection-driven grouping and inline rename | `app/src/workspace/view/tab_grouping.rs` and `app/src/workspace/view.rs` |

## Proposed change

### Identify and create

Use the pane-group ID already emitted by `tab_list` as tab identity. Resolve
window → tab → pane through `app/src/local_control/resolver.rs`. For extended
mutations require an opaque layout revision from the proposed `workspace.snapshot`.
Change it on structural edits and changes to relevant names or properties.
Recheck on the UI thread. Reject moved or missing members before touching state.

Keep the basic create path. Negotiate `tab.create_with_options` and
`window.create_with_options` for rich creation. Only local terminal creation
accepts cwd. Reject shell, args, environment and startup commands. Require an
absolute existing directory inside an app-approved local root. Canonicalize
off the UI thread, reject network/device paths and revalidate identity before
use. Disable cwd when root checks cannot be enforced. Creating a shell can
trigger directory hooks, so surface this risk at opt-in.

Use `NewTerminalOptions` with the approved directory. Accept a bounded plain
title, a palette value and an optional same-window group on tab creation.
Capture the inserted tab and pane directly. Return the resulting revision
and IDs. Keep the active tab unless activation was requested for rich creation.
A shell that fails after insertion leaves a visible tab with an explicit
startup failure. Never automatically create a replacement.

### Group invariants

Extract ID-based operations from `new_tab_group_from_selected_tabs` and
`move_selected_tabs_to_group`. Validate the whole list before changing it.
Maintain display order, contiguous membership and `pinned_boundary_index`.
Preserve unrelated selection and restore active identity using
`restore_active_tab_index`. Create with members or an explicit new terminal.
An empty list alone cannot authorize spawning a shell.

Reuse `finish_tab_group_rename` logic without opening the editor. A null name
clears it. Apply collapsed and pinned as desired states. A relative move must
be a separate update. Gate pinning independently. Adding expands a group.
Removing the last member invokes `prune_empty_tab_group`. Ungroup retains tabs.

### Close and reconcile

`app/src/local_control/handlers/close.rs` acknowledges cancellable window
closure. `Workspace::close_tab_group` uses `close_tabs` and returns no result.
Bind a destructive request to the exact IDs shown in the preview. Recheck
membership after any warning. Preserve the native dialog. Observe removal or
cancellation before claiming completion. Report survivors after partial closure.
Leave a pending result when confirmation is outstanding. Reconcile via a fresh
snapshot after timeout. Never close a new member as part of an older request.

## Acceptance criteria

- **MCP-03/AC-1** Rich creation shall return the inserted identity even when active selection changes.
- **MCP-03/AC-2** Invalid options and stale or cross-window membership shall produce no layout changes.
- **MCP-03/AC-3** Group edits shall preserve order, pin boundaries and unaffected focus.
- **MCP-03/AC-4** Ungroup shall retain all tabs and dissolve the empty group.
- **MCP-03/AC-5** A cancelled close shall report surviving IDs without retrying.

## Test plan

| Fixture | Expected result |
|---|---|
| Duplicate titles and changed active tab | Only explicit IDs change. |
| Invalid member mixed with valid members | Layout, focus and selection remain unchanged. |
| Pin feature off, repeated collapse, final removal | Unsupported pin, no toggle drift, empty group pruned. |
| Window warning and group cancellation | No false completion or automatic retry. |

## Security and scope

Bound group lists to 100 unique IDs and names to 128 Unicode scalar values.
Reject control characters. Treat titles and paths as untrusted content.
Do not expose arbitrary workspace actions.

## Existing work and owner decision

Reuse existing workspace grouping and close-warning behavior. Owner to confirm
approved roots and whether to ship multi-tab close after preview testing.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
