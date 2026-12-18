---
id: MCP-01
title: Preserve existing grants and negotiate extensions
priority: P0
effort: L
milestone: M0
depends_on: []
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-01] Preserve existing grants and negotiate extensions

## Problem

The original Scripting toggle predates access to scrollback. An upgrade must preserve
what a user previously authorized. A client must know whether the running app can
honor every requested option before any window changes.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Exists | Version 1 and 84 implemented actions | `crates/local_control/src/catalog.rs` |
| Partial | Private, never synced, secure storage with owner-only fallback | `app/src/settings/local_control.rs` · `LocalControlModeSetting` |
| Gap | One enabled check for all actions | `app/src/local_control/permissions.rs` · `ensure_settings_allow_action` |
| Conflict | Static implemented catalog, independent of current grants | `app/src/local_control/handlers/metadata.rs` · `capability_list` |

## Proposed change

### Separate support from consent

Keep the v1 envelope and strict legacy parameter types intact. Add a proposed
`control.describe` action. Probe support first through `capability.list`, reading
action names as strings. Never deserialize a peer's whole list into a closed enum.
Keep old list shapes and entries compatible. If adding a descriptor breaks a
recorded legacy decoder, freeze its list and probe `control.describe` directly
with a read-only request. Absence means no extension support.

The descriptor returns instance ID, extension major, policy generation, allowed
action names and per-action options and limits. It excludes bearer material.
Intersect this with the adapter's own allowlist. A descriptor can be stale by
dispatch time, so it only informs presentation.

### Migrate without silently broadening access

Keep the existing secure mode key as the master switch. Store a versioned private
policy alongside it, bound to the installation and existing Scripting state.
Read real serializer fixtures for Disabled and Enabled. Never assume lowercase.
A legacy enabled installation keeps the frozen legacy set only, including its
existing staging privileges. Do not enrich those responses with new content.
Offer an explicit switch to the scoped policy in Settings > Scripting.
Write and verify policy before enabling it. A missing or corrupt scoped policy
must fail closed. Use an explicit migration marker to distinguish it from legacy.
Persist a disabled legacy value before activating scoped mode so a downgrade
cannot interpret a read-only choice as unrestricted legacy access.
For scoped mode the new record becomes authoritative. Test crash recovery at
each write and clear. Never let a stale record override a later disable.

### Enforce on the server

Classify every `ActionKind` exhaustively. Apply the table in the shared contract
at `issue_credential` and again in `LocalControlBridge::handle_request`.
The original `CredentialGrant` is action and instance scoped. A five-minute
grant can be looked up multiple times. Bind an internal policy generation to
each issuance, capture it before asynchronous work and validate before dispatch
and before releasing sensitive results. Rotate on every change, clear the
credential store and abort queued work. Keep the existing 128-entry bound.
A change cannot recall data already delivered.

Expose scope descriptions and a disable shortcut in Settings and Command Palette.
Keep enablement subject to the same local review. Exclude generic settings writes,
cloud changes and project configuration from grant paths.

## Acceptance criteria

- **MCP-01/AC-1** A legacy installation shall gain no new action or response field containing sensitive data on upgrade.
- **MCP-01/AC-2** An unsupported extension shall cause zero mutating dispatches.
- **MCP-01/AC-3** A scoped user shall be denied every action outside the effective policy at issuance and dispatch.
- **MCP-01/AC-4** A policy change shall invalidate issued and queued authority even after re-enabling.
- **MCP-01/AC-5** A failed migration or downgrade shall leave scoped permissions disabled.

## Test plan

| Fixture | Expected result |
|---|---|
| Old client × new app | Old requests and result decoding still work in legacy mode. |
| New client × old app | Unsupported rich create fails before mutation. |
| Paused bridge, downgrade, re-enable | Neither a queued action nor a completed sensitive read crosses generations. |
| Direct HTTP with wrong grant | No handler call, including with valid loopback headers. |

## Security and scope

A same-user process can also call the broker. Label this explicitly in the UI.
A deny result contains a stable code and a neutral explanation. Never include
content, grant secrets or paths in diagnostics.

## Existing work and owner decision

Keep the upstream security contract in `specs/warp-control-cli/SECURITY.md` as
the legacy baseline. Owner to confirm scoped opt-in and the OSS build change.
Coordinate the feature registration with warp-l13wp.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
