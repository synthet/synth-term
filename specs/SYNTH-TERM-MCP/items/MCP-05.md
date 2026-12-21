---
id: MCP-05
title: Expose agent status and attention without transcripts
priority: P2
effort: M
milestone: M3
depends_on: [MCP-01, MCP-06]
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-05] Expose agent status and attention without transcripts

## Problem

A user wants to know which agent is blocked and where to find it. An empty
list must be distinguishable from an unavailable source or denied permission.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Exists | Pane-associated CLI sessions with optional external session IDs | `app/src/terminal/cli_agent_sessions/mod.rs` · `CLIAgentSessionsModel::session` |
| Partial | Selected status may describe ambient activity | `app/src/terminal/view/pane_impl.rs` · `selected_conversation_status` |
| Exists | History and notifications | `app/src/ai/blocklist/history_model.rs` and `app/src/ai/agent_management/agent_management_model.rs` |
| Conditional | Phase A first, Level 2 only if Synth Term remains a host | `specs/SYNTH-TERM-ROADMAP/items/INT-01.md` |

## Proposed change

### Contract ownership

INT-01.1 owns the Level 2 decision, AgentSession v1 schema and
`agent.session.list` and `agent.session.inspect` producers. Consume that
contract only after approval and availability. Keep session tools and related
resources disabled otherwise. Never scrape terminal text to simulate status.
A missing source yields an unavailable section in `synth_app_state`.

### Proposed projection

Bind the stable session reference from the producer to the instance and
source kind. A pane ID alone can identify multiple sessions. Accept it for
inspection only if exactly one session matches. Never treat a missing provider
ID as a global key. Preserve distinct native and CLI identities in one pane.

Validate the schema major before reading any record. Accept additive fields
within a known major through an allowlisted projection. Expose opaque IDs,
source kind, agent label, status, blocked source, attention flag, update time
when known and nullable window, tab, group and pane references. Omit prompt,
response, tool arguments, path, branch, host and free-form errors. Apply the
projection inside the app before transmission. Negotiate a status-only
projection with INT-01 if the full producer includes sensitive fields.

| CLI observation | Projected state | Attention rule |
|---|---|---|
| InProgress | in_progress | No inference from elapsed time |
| Blocked | blocked | Preserve source, request attention |
| Success | success | No automatic acknowledgement |
| Failed | failed | Indicate failure without error body |
| Cancelled | cancelled | A later turn may resume |

For native sessions use authoritative conversation identities and normalized
events. Ambient command activity alone cannot create an agent session.
Represent missing status as unknown. Never convert an unavailable source to
success. Filters on status, agent and attention apply after projection.

### Notifications and reconciliation

Propose `agent.notification.list` over `AgentNotificationsModel::notifications`.
Return stable ID, category, read flag, timestamp if known and verified optional
location references. Leave detached notifications unlinked. Keep unread flags
unchanged. Bound pages to 100, default 20. Bind continuations to snapshot and
policy generation. Refresh after a notification disappears or a session moves.
Expose a separate terminal read only with the independent content grant.

## Acceptance criteria

- **MCP-05/AC-1** Without Level 2 support the adapter shall mark agent status unavailable.
- **MCP-05/AC-2** The adapter shall reject unknown major versions before exposing data.
- **MCP-05/AC-3** Mixed and resumed sessions shall retain distinct identities and observed states.
- **MCP-05/AC-4** Listing notifications shall preserve read flags without returning transcripts or terminal output.

## Test plan

| Fixture | Expected result |
|---|---|
| Mixed CLI and native sessions, duplicate provider IDs | No merge by title or provider alone. |
| Cancelled then resumed, unknown status, ambient command | Live transitions preserved, no synthetic session. |
| Missing Level 2 or unknown schema major | No session payload, clear diagnostic. |
| Detached unread notification | Unlinked, still unread, no message body. |

## Security and scope

Treat every agent label as untrusted. A blocked request cannot authorize a
response. Exchange schemas across projects without copying implementation.

## Existing work and owner decision

Respect INT-01.1 and its AGT-01 and AGT-07 inputs. Owner to confirm Level 2
remains desirable before scheduling this milestone. INT-02 owns remote access.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
