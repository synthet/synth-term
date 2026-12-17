---
id: FND-01
title: Inventory cloud/auth dependencies and reusable ACP/rendering paths
priority: P0
score: 10
effort: M
depends_on: []
milestone: M0
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [FND-01] Inventory cloud/auth dependencies and reusable ACP/rendering paths

## Problem
Consolidated spec §5.1 asks for an inventory of auth, GraphQL/ServerApi, telemetry, crash reporting,
Drive, billing, model catalogs, experiments, update, remote handoff, notifications and onboarding, each
classified keep / abstract / remove / optional. Most of that inventory already exists, but it is split
across two docs, one of which is stale. It also has no rows for the three things M0 needs to unblock
the native-agent track: the server coupling of the ACP harness, the event-rendering path that a local
runner would reuse, and the command-AI entry points.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Surface audit: four gating mechanisms, gated pages, known residue | `docs/architecture/cloud-surface-audit.md` |
| Exists | Fork boundary and BYOK-relay explanation | `docs/architecture/synth-fork.md` § BYOK and the built-in agent |
| Partial | (stale) GraphQL call-site inventory (111 sites, 2026-09-12). Says "nothing today stubs this at the GraphQL layer". Master now has a blackhole guard in `send_graphql_request` | `docs/planning/graphql-call-site-inventory.md`; guard in `crates/warp_server_client/src/graphql_helpers.rs` `send_graphql_request` |
| Missing | The team-scoped path `send_team_scoped_graphql_request` calls `send_graphql_request_with_options` directly and skips the blackhole guard (one caller: `app/src/server/server_api.rs` `send_graphql_request_for_team`) | `crates/warp_server_client/src/graphql_helpers.rs` |
| Missing | Non-GraphQL REST rows. Example: `ServerApi::fetch_channel_versions` builds `server_root_url()/client_version` with no guard (see FND-02) | `app/src/server/server_api.rs`, `app/src/autoupdate/channel_versions.rs` |
| Missing | WebSocket/RTC rows: `ChannelState::ws_server_url()` in `app/src/server/server_api/object.rs` (`GetWarpDriveUpdates` subscription) and `app/src/ai/agent_sdk/driver/harness/mod.rs`; `rtc_http_url()` in `server_api.rs` | as listed |
| Missing | ACP harness coupling: `AcpHarnessRunner` via `build_runner(…, task_id, server_api)`; `create_external_conversation` and transcript upload live in `app/src/server/server_api/harness_support.rs`; launch is PTY plus socket bridge (`app/src/ai/agent_sdk/driver/harness/acp/bridge.rs`); `FeatureFlag::AcpHarness` is in `CLOUD_AGENT_FEATURES` | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs`, `crates/warp_core/src/channel/state.rs` |
| Missing | Rendering path a local runner would reuse: `BlocklistAIController::apply_external_harness_event` | `app/src/ai/blocklist/controller/external_harness.rs` |
| Missing | Command-AI entry points (server-only, gated off in OSS) | `app/src/search/command_search/warp_ai.rs`, `app/src/ai/predict/` |
| Exists | Upstream ACP PRs #16329 and #16331 are on master | commits `08a845f4`, `f386a4cc` |

## Proposed change
No code. Two documents and one upstream check:

1. **Refresh the inventory.** Update `graphql-call-site-inventory.md`: the guard exists, the
   team-scoped path bypasses it, and the counts need re-running. In `cloud-surface-audit.md`, add a
   "Dependency classification" table with one row per §5.1 category. Each row gets an owning module
   and a decision: keep (local value), abstract (behind the FND-02 service policy), remove-from-build
   (FND-04 candidate, only through Cargo features), or optional (opt-in service). Add the transport
   rows (REST, GraphQL, WebSocket/RTC, Firebase auth, Sentry/RudderStack) and the gate each one has.
2. **Map the ACP coupling.** Write a short `docs/architecture/acp-local-coupling.md` (new) that lists
   every `ServerApi`, `task_id`, `AmbientAgentTaskId` and upload call reachable from
   `AcpHarnessRunner` and the `HarnessRunner` trait (`app/src/ai/agent_sdk/driver/harness/mod.rs`). Mark each one "drop for local",
   "replace with local store" (PST-02) or "keep". Also list the UI modules on the render path
   (`AcpTurnMapper` in `app/src/ai/agent_sdk/driver/harness/acp/turn_driver.rs` to `apply_external_harness_event`) and what each one needs.
   AGT-01, AGT-02 and UI-01 take this as input.
3. **Check upstream.** Fetch upstream by URL
   (`git fetch https://github.com/warpdotdev/warp.git master`). List upstream commits that touch
   `app/src/ai/agent_sdk/driver/harness/acp/` after `f386a4cc` (#16905 and later). Record whether each
   is merged. A missing one becomes a sync task, not a gate.

## Scope / non-goals
- In scope: documentation, classification, upstream delta list.
- Not in scope: code changes, deleting anything (unwire, don't delete), the runtime capture
  (warp-qn1be, FND-02).

## Acceptance criteria
- **FND-01/AC-1**: The inventory shall classify every §5.1 category (auth, GraphQL/ServerApi,
  telemetry, crash reporting, Drive, billing, model catalogs, experiments, update, remote handoff,
  notifications, onboarding) as keep, abstract, remove-from-build or optional, with its owning module
  and current gate.
- **FND-01/AC-2**: The inventory shall list each app-owned transport (REST via `http_client`, GraphQL,
  WebSocket/RTC, Firebase) with the guard that covers it on OSS, or "unguarded".
- **FND-01/AC-3**: The ACP coupling map shall list every `ServerApi` or cloud `task_id` use reachable
  from `AcpHarnessRunner`, each with a local-mode disposition.
- **FND-01/AC-4**: The coupling map shall name each UI module on the ACP render path with a
  reuse-unchanged or needs-change verdict.
- **FND-01/AC-5**: When the upstream check runs against a fetched upstream ref, the report shall list
  upstream ACP-harness commits after `f386a4cc` with their merge state in the fork.
- **FND-01/AC-6**: The GraphQL call-site inventory shall describe the current blackhole guard in
  `send_graphql_request` and the `send_team_scoped_graphql_request` bypass.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Re-run the greps the inventory records (`rg -n "send_graphql_request" app/src crates`, `rg -n "ws_server_url\(\)" app/src`); counts match the doc |
| macOS | Not needed (documentation); grep results are platform-independent |
| Linux | Same as Windows; wiki-lint style link check of the edited docs |

## Security / license review
Documentation only. The inventory must not quote secrets. For example, it must not copy the
Firebase API key that `WarpServerConfig::production()` contains.

## Overlaps and existing work
- `docs/architecture/cloud-surface-audit.md` and `docs/planning/graphql-call-site-inventory.md` are the
  base. Extend them; don't fork a third inventory.
- warp-qn1be (LOCAL-FIRST-CLEANUP T-2): the runtime capture. FND-01 is the static map that capture
  checks against.
- `docs/reports/synth-term-ui-audit-2026-11-26.md`:
  user-visible residue, which goes to FND-03.

## Decisions (recommended options accepted 2026-12-16)
- New file `docs/architecture/acp-local-coupling.md`, or a section in `cloud-surface-audit.md`?
  Recommendation: a separate file, because it is agent-track input and changes with AGT-01/02.

## References
- Consolidated spec §5.1, §7 (M0), §9.
- `specs/SYNTH-TERM-ROADMAP/spec.md` §6 M0 exit gate.
- Upstream PRs #16329 (`08a845f4`) and #16331 (`f386a4cc`); #16905 still to check.
