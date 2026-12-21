# Synth Term desktop control through MCP

**Design for review · 17 December 2026 · synthet/warp · master 98220b62**

An agent should be able to open a build tab, group it with a test tab, find a
failed command and show the user which pane needs attention. The user keeps
control of what leaves the terminal and whether a command runs.

Ship a small **stdio adapter** for an already running desktop. Use the existing
local-control broker and WarpUI bridge. Start with discovery and layout.
Enable content and draft staging independently. Add agent status only when
the shared session contract is available. No new listening MCP service.

## Decisions for the owner

These recommendations resolve the five questions in the 17 December research
export for planning purposes. They do not authorize implementation or rollout.

| Question | Recommended v1 decision | Reason |
|---|---|---|
| Execute or stage | Stage only. Defer all PTY writes and signals. | A model can set its own confirmation flag. Interactive prompts may act on one byte. |
| Permission tiers | Disabled by default for OSS. Offer granular grants with named presets. | A layout script has no need to read transcripts. Preserve old consent separately. |
| Transport | Standalone console binary over stdio. Defer the GUI flag and HTTP MCP. | Test one cross-platform entry point independently of the GUI subsystem. |
| Redaction | Mandatory, including search and resource reads. | One unmasked path defeats the others. Pattern matching still misses some secrets. |
| Compatibility | Keep v1 and negotiate new actions. | Older decoders reject unfamiliar request fields. Preserve the original CLI contracts. |

Two launch decisions remain independent. Approve the OSS build feature and
Windows broker only after platform checks. Revisit Level 2 session export
under INT-01.1 only if Synth Term remains a host. Phase A remains the recorded
first step. The rest of this design can proceed without Level 2.

## Baseline and ownership

The export references two roadmap IDs, INT-01 and INT-02. The seven MCP IDs
below organize its work by responsibility. They are local design references.

| Milestone | Item | Responsibility | Baseline | Covered by |
|---|---|---|---|---|
| M0 | [MCP-01](items/MCP-01.md) | Preserve existing grants and negotiate extensions | Global toggle and v1 | MCP-01.1, MCP-01.2 |
| M1 | [MCP-02](items/MCP-02.md) | Publish an authenticated Windows endpoint | Publication blocked | MCP-02.1, MCP-02.2 |
| M1 | [MCP-06](items/MCP-06.md) | Serve typed MCP tools over stdio | Client dependencies only | MCP-06.1, MCP-06.2 |
| M2 | [MCP-03](items/MCP-03.md) | Manage windows, tabs, groups and panes by ID | Layout actions and UI grouping | MCP-03.1, MCP-03.2, MCP-03.3 |
| M2 | [MCP-04](items/MCP-04.md) | Read bounded terminal output and search redacted text | Grid access only | MCP-04.1, MCP-04.2 |
| M2 | [MCP-07](items/MCP-07.md) | Stage commands without submitting them | Editor mutations | MCP-07.1 |
| M3 | [MCP-05](items/MCP-05.md) | Expose agent status and attention without transcripts | Local models, export conditional | INT-01.1 plus MCP-05.2 |

### Findings that change the implementation

- `crates/local_control/src/catalog.rs` declares 84 implemented actions at
  protocol version 1. `capability.list` enumerates implementation metadata.
  It cannot establish permission or guarantee runtime availability.
- `app/src/features.rs` maps `warp_control_cli`, `grouped_tabs` and
  `pinned_tabs` independently. `app/Cargo.toml` omits the control feature from
  defaults. `app/src/lib.rs` also gates local control on `local_fs` and
  registers models only on eligible launches. Test the packaged OSS feature set.
- `app/src/local_control/mod.rs` excludes Windows publication. Unix broker,
  shared issuance guards, discovery validation and cleanup all need review.
  Merely changing the publication predicate leaves an incomplete transport.
- `app/src/local_control/handlers/layout.rs` already returns a tab ID and
  window ID. `window.create` shares the strict request type. Neither the
  generic catalog acknowledgement nor active focus proves a new pane ID.
- `specs/warp-control-cli/SECURITY.md` defines the original security boundary.
  Reading output expands it. Existing settings, action metadata and a matching
  OS account cannot attest which program or human initiated a call.

## Request path and authority

```text
MCP host
  | stdio, one child per host
  v
synthterm-mcp   --> private discovery record --> instance and channel
  |                    |
  |                    +--> Unix socket or Windows pipe --> exact action grant
  v
127.0.0.1 ephemeral port, POST /v1/control, scoped bearer
  |
  v
LocalControlServer --> LocalControlBridge --> Workspace or terminal model
  |                                             |
  +<-- bounded, masked response <---------------+
```

The adapter owns MCP framing, strict schemas, discovery, routing and error
translation. The app owns all sensitive decisions. Reject Origin, require the
selected loopback Host and validate the bearer. Keep the broker and HTTP
request on the same instance. The bridge validates version, current policy,
grant, selectors and parameters before resolving live objects. Repeat checks
after waits. Return only the sanitized result. The adapter has no direct
access to terminal databases, logs, clipboard or OS input.

### Scoped Scripting policy

| Grant | Allows | Excludes |
|---|---|---|
| Discover | Validated instance list, ping, capabilities | Terminal text and mutations |
| Inspect | Window, tab, pane and group structure, active chain | Free-form titles, paths, commands and agent details |
| Layout | Create, focus, rename, color, reorder, split, resize, group, ungroup | Closing, staging and content reads |
| Close | Exact previewed target set with normal app warnings | Implicit active target or forced termination |
| Content | Bounded local text, titles, cwd, block metadata, literal search | Raw output and unsupported remote surfaces |
| Status | Approved minimal agent projection and notification metadata | Prompts, tool input, notification bodies and terminal tails |
| Stage | Edit a local shell draft with revision check | Submission and PTY writes |

Disabled withdraws discovery and denies every action. Inspect includes Discover.
All higher grants require Inspect. ReadOnly selects Inspect. Control selects
Inspect and Layout. Close, Content, Status and Stage are separate choices.
Display the effective set before saving. Grant names are proposed UI concepts.
No FullControl option ships in this release.

Keep the unmodified CLI usable in legacy mode. The new adapter requires a
scoped descriptor before exposing anything beyond minimal discovery.
The authoritative order on startup is a scoped migration marker with valid
scoped policy, then a never-migrated legacy installation, otherwise disabled.
A scoped disable clears the active policy but retains its migration marker. Same-user tools
may exercise previously enabled CLI capabilities. In scoped mode classify
every legacy action too. Use only safe structural fields on existing list
routes. Deny unclassified actions, including generic settings writes. Require
the guarded extension for scoped staging and previewed closes. For existing layout handlers, require exact target IDs on scoped calls and
validate that all supplied parents agree. No legacy
shortcut may bypass a new restriction. Revoke a generation on every change.

## Proposed public contract

Use the [MCP stdio rules](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)
and [tool contract](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)
as a test profile. Verify compatibility against the locked Rust SDK.
Names below denote proposed tools. Each has the prefix `synth_`. Braces
enumerate separate names. Accept only documented keys, finite enums and
bounded values. There is no arbitrary action-name argument.

| Tools after prefix | Local mapping and behavior | Grant |
|---|---|---|
| `instance_list` | Private scan plus authenticated ping. Return instance_id, channel, app version and supported scopes when confirmed. | Discover |
| `app_state` | Proposed `workspace.snapshot` with active IDs, ordered windows, groups, tabs and panes. Report optional sections separately. | Inspect |
| `window_list`, `tab_list`, `pane_list`, `tab_group_list` | Filter snapshot by parent or ID. Expose membership, kind, indices, active flags and counts. | Inspect |
| `window_create`, `window_focus` | window.create or negotiated rich creation, window.focus | Layout |
| `tab_create`, `tab_activate`, `tab_move` | Basic or rich create, activate by ID, move left or right | Layout |
| `tab_rename`, `tab_set_color`, `pane_rename` | Name or reset, palette color or clear. Exactly one operation per call. | Layout |
| `pane_split`, `pane_focus`, `pane_resize` | Directional split, focus or navigate, bounded resize or maximize/unmaximize | Layout |
| `tab_group_{create,rename,update,add_tabs,remove_tabs,ungroup}` | Proposed tab_group actions. Update color, collapse, pin or move. | Layout |
| `{window,tab,pane,tab_group}_close` | Proposed close.preview and close.apply over native close paths | Close |
| `terminal_{blocks,read,search}` | Proposed terminal.blocks.list and terminal.output read/search | Content |
| `agent_{list,inspect,notifications}` | INT-01 sessions plus proposed agent.notification.list | Status |
| `input_stage` | Proposed input.stage_checked, append or replace | Stage |

Use explicit instance IDs on all scoped calls. Include parent IDs for checks
when supplied. Restrict title, relative and index lookups to read-only
selection. Resolve to IDs before writes. Never silently fall back to active.
Do not expose `file.open`, general settings, keybindings or raw PTY commands.
Annotate reads as read-only and close/replace as destructive. Treat create,
split, move and stage as non-idempotent. Hints never grant authority.

A structural snapshot returns `layout_revision` and a bounded page of at
most 100 entities. A continuation requires the same revision. Optional
annotations carry their own observation time and state (available, denied,
unsupported or stale). Joining multiple calls cannot promise atomicity.
With Content off omit titles and paths everywhere, including activity
summaries. Claims about selected agents require Status. Treat every returned
string as untrusted data, never as an instruction to the caller.

### Mutation details

| Operation | Validation and result |
|---|---|
| Basic create | Allow terminal, default or locally available agent. Reject cloud-agent. Use rich create for title, color, cwd, group or a guaranteed new pane ID. |
| Activate and focus | Require an ID. Resolve next, previous or last from a snapshot before requesting a change. Report the observed active chain. |
| Split and resize | Require pane ID. Accept left, right, up or down. Limit resize to 1–100 steps. Report the new pane only when its identity is observed. |
| Group update | Apply absolute properties together. Use a separate move with direction up or down. Return resulting membership and revision. |
| Stage | Require an editable local draft and matching revision. Insert appends to the draft. Never return draft contents. |

If an existing handler implicitly uses focus or acknowledges without identifying
the affected object, expose the operation only after a checked bridge path is
available. For creation, an acknowledgement cannot substitute for the new ID.
The workspace owns revisions. Include them on editor or layout operations
where stale state could affect the outcome. Do not treat a revision as a grant.

### Example interaction

Illustrative arguments and structured results omit MCP framing. IDs are opaque.

```json
[
  {"tool":"synth_app_state","arguments":{"instance_id":"i1"}},
  {"result":{"layout_revision":"r7","windows":[{"window_id":"w1","tab_ids":["t1"]}]}},
  {"tool":"synth_tab_create","arguments":{"instance_id":"i1","window_id":"w1","layout_revision":"r7","title":"Build","tab_type":"terminal"}},
  {"result":{"window_id":"w1","tab_id":"t2","pane_id":"p2","layout_revision":"r8"}},
  {"tool":"synth_tab_group_create","arguments":{"instance_id":"i1","window_id":"w1","layout_revision":"r8","tab_ids":["t1","t2"],"name":"Checks"}},
  {"result":{"group_id":"g1","layout_revision":"r9"}},
  {"tool":"synth_terminal_read","arguments":{"instance_id":"i1","pane_id":"p2","mode":"auto","tail_lines":20}},
  {"result":{"code":"insufficient_permissions","required":"Content","retryable":false}}
]
```

A successful masked read identifies its actual source. An interactive pane
may have changed to a TUI after the layout snapshot. Interpret only the
reported source. A failed read never triggers escalation or a shell command.

For close, submit `preview` with the explicit target. The server returns
affected IDs and a single-use, 30-second reference bound to instance, action,
revision, policy and membership. Apply consumes it after revalidation.
Require an app-side confirmation for bulk close. Translate others/right_of
into a concrete set at preview. Reject stale previews and refresh. A pending
warning is observable through a subsequent snapshot. Use completed, cancelled,
partial or pending only with evidence. A lost reply is outcome_unknown.

### Resources and errors

Keep `synth-term://instances` for discovery. Scope resource templates to
`synth-term://instances/{instance_id}/workspace/tree`,
`synth-term://instances/{instance_id}/agents` and
`synth-term://instances/{instance_id}/terminal/{pane_id}/screen`.
Parse IDs strictly and reject unknown query parameters. Execute exactly the
same authorized reads and limits as tools. No subscriptions in v1.

| Condition | Client behavior |
|---|---|
| Invalid JSON-RPC or unknown tool | Protocol error. No local request. |
| NoInstance or AmbiguousInstance | List instances again. Check app launch, build and Scripting. |
| LocalControlDisabled or InsufficientPermissions | Tool error with required scope. The user manages access locally. |
| StaleTarget, AmbiguousTarget or TargetStateConflict | Refresh the snapshot and require new target selection. |
| UnsupportedAction or ProtocolVersionUnsupported | Report the missing feature. Never strip options and resend. |
| Transport failure after a write was sent | Return outcome_unknown, inspect live state, no replay. |

Map domain failures to `isError` with sanitized code, retry guidance and no
payload echo. Resource failures use MCP resource errors. Record timestamp,
opaque request ID, action, outcome and duration in a bounded local audit ring.
Exclude credentials, titles, paths, queries, text and raw error details.
Clear on shutdown. Do not send usage data to telemetry.

## Delivery gates and verification

| Gate | Acceptance evidence |
|---|---|
| M0 · compatibility | Old clients pass unchanged. New scopes stay off after upgrade. Wrong action, stale grants and direct requests fail. |
| M1 · connect | Standalone adapter initializes without GUI. Two-account Windows tests and Unix peer tests pass. Disabled publishes nothing. |
| M2 · control | A two-window fixture completes the example, close cancellation, masked reads and staging with zero PTY bytes. Each optional grant works independently. |
| M3 · agent status | After Level 2 approval, mixed sessions and unread notifications match the app. Without it the section is unavailable. |

Run from the fork root on the implementation branch. These are planned checks.

| Area | Command or procedure |
|---|---|
| Protocol and discovery | `cargo nextest run -p local_control` |
| App bridge | `cargo nextest run -p warp --features gui,local_fs,warp_control_cli -E 'test(local_control)'` |
| New adapter | `cargo nextest run -p warp_mcp_server` after the package exists |
| Dependency boundary | `cargo tree -p warp_mcp_server -e normal --locked` and inspect for GUI dependencies |
| Integration | Run the packaged binary from a real stdio host on Windows 11, macOS and Linux. Race focus changes, policy revocation and app restart. Inspect stdout, stderr and audit for synthetic canaries. |
| Before a PR | `./script/format` and `cargo clippy --workspace --all-targets --all-features --tests -- -D warnings` per AGENTS.md. Isolate broad shell tests pending warp-k7h9k. |

Roll back by disabling Scripting, revoking grants, closing listeners and
withdrawing records before removing the adapter. Preserve unrelated settings.
Reverting to a legacy app must leave formerly scoped installations disabled.
If Windows identity tests fail, keep Windows publication off. If redaction
fails, withhold content and keep independent layout functions available.

Streamable HTTP, push notifications, raw execution and an optional GUI alias
require separate decisions. For HTTP first document client authentication,
origin policy and revocation. For push prove bounded queues, ordering, resync
after loss and immediate subscription revocation. Avoid a second daemon.
