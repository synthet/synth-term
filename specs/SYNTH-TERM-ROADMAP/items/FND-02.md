---
id: FND-02
title: Account-free startup; local-first service policy and network isolation
priority: P0
score: 10
effort: L
depends_on: [FND-01]
milestone: M1
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [FND-02] Account-free startup; local-first service policy and network isolation

## Problem
Consolidated spec §5.1 requires an account-free install, central denial of Warp-managed egress
(including background retries and WebSockets), no silent rerouting, and an explicit endpoint policy
(HTTPS by default, loopback HTTP allowed, LAN HTTP only with a warning). The OSS build is already
account-free and blocks Warp hosts. But the guard is a **host blocklist**: requests to the disabled
blackhole root `http://192.0.2.0:9` are not blocked by it, and at least one background loop dials that
root on every release build.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | OSS channel ships `WarpServerConfig::disabled()` and `OzConfig::disabled()`, with no telemetry, crash reporting or autoupdate config | `app/src/bin/oss.rs` `main`; `crates/warp_core/src/channel/config.rs` `DISABLED_HTTP_ROOT`, `is_disabled_root_url` |
| Exists | HTTP guard blocks `*.warp.dev` and the Firebase token hosts when `!warp_cloud_enabled()` | `crates/http_client/src/lib.rs` `should_block_hosted_warp_request`; `crates/warp_core/src/channel/state.rs` `is_hosted_warp_cloud_host` |
| Exists | GraphQL guard short-circuits the blackhole root | `crates/warp_server_client/src/graphql_helpers.rs` `send_graphql_request` |
| Missing | (gap) `send_team_scoped_graphql_request` skips the guard | same file |
| Missing | (code-verified) `RELEASE_FLAGS` contains `FeatureFlag::Autoupdate` (`crates/warp_features/src/lib.rs`), and `filter_unsupported_features_for` doesn't strip it for `Channel::Oss`. `deploy.ps1`/`bundle.ps1` build with `release_bundle`. So `AutoupdateState::start_polling` (`app/src/autoupdate/mod.rs`) polls every 10 min. `fetch_version` then calls `fetch_channel_versions` **before** it bails for OSS. `ServerApi::fetch_channel_versions` sends GET `http://192.0.2.0:9/client_version`, which neither guard blocks. It then falls back to `fetch_channel_versions_from_json_storage` with an empty `releases_base_url`. This matches the wiki claim (status *candidate*) that update checks reach `192.0.2.0:9` | `app/src/autoupdate/mod.rs` `check_for_update`, `fetch_version`; `app/src/autoupdate/channel_versions.rs` |
| Missing | TUI updater: `AutoupdateEligibility::determine` (`crates/warp_tui/src/autoupdate.rs`) checks settings, version tag, platform and install method, but not the channel. On a managed `tui-oss` install it may poll with an empty `releases_base_url` (verify) | `crates/warp_tui/src/autoupdate.rs` |
| Exists | The changelog fetch is gated (`ChangelogModel::check_for_changelog` and `get_current_changelog` check `warp_cloud_enabled()`) | `app/src/changelog_model.rs`, `app/src/autoupdate/changelog.rs` |
| Missing | (verify) The Drive WebSocket `get_warp_drive_updates` (`ChannelState::ws_server_url()`) starts when cloud objects or teams exist locally. That is a data condition, not `warp_cloud_enabled()` | `app/src/server/cloud_objects/listener.rs` `start_listener`; `app/src/server/server_api/object.rs` |
| Conflict | `validate_custom_endpoint_url` rejects plain HTTP, loopback and private hosts. §5.1 and AI-02 require loopback HTTP, and LAN HTTP behind an opt-in | `crates/ai/src/api_keys.rs` `validate_custom_endpoint_url`, `is_restricted_host` |
| Missing | A single service-policy object (Independent / Offline / Optional services) and an allowlist view of app-owned egress | — |
| Missing | Automated egress regression test; only the manual audit warp-qn1be is planned | — |

## Proposed change
1. **Close the blackhole gaps.** In `crates/http_client/src/lib.rs`, extend the pre-send check: block
   when `is_warp_server_origin(url)` and the configured root `is_disabled_root_url`. This returns the
   existing `blocked_warp_cloud_error`, so callers get an error with no packet sent. Add the same
   blackhole check to `send_team_scoped_graphql_request`. Mark both with
   `// Synth Warp is local-first:` and test both cases next to the existing
   `should_block_hosted_warp_request` asserts.
2. **Stop the update poll.** Remove `FeatureFlag::Autoupdate` from the OSS flag set. Add it to the
   `Channel::Oss` branch of `filter_unsupported_features_for`. Don't edit `RELEASE_FLAGS`, so the
   upstream line stays byte-identical. Also, or instead (owner accepted), make `start_polling`
   require `ChannelState::show_autoupdate_menu_items()` or `autoupdate_config`. Add a
   `state_tests.rs` case.
3. **Gate WebSockets on policy.** `Listener::start_listener` (`app/src/server/cloud_objects/listener.rs`) and every `ws_server_url()` /
   `rtc_http_url()` caller must return early unless `warp_cloud_enabled()`. Hoist the upstream
   condition into a binding rather than re-indenting it.
4. **Service policy.** Add `crates/warp_core/src/channel/service_policy.rs` (new), with
   `ServiceMode { Independent, Offline, OptionalServices }` (default Independent) and
   `EndpointPolicy::check(url, purpose) -> Result<(), EndpointDenied>`:
   - Warp hosts and the blackhole: always denied on OSS.
   - HTTPS: allowed for user-configured endpoints.
   - `http://` loopback: allowed.
   - `http://` RFC 1918 / link-local: allowed only with a per-endpoint LAN opt-in, which the UI shows
     as a warning.
   - Offline: loopback only.
   The policy also selects a redirect rule for app-owned clients: same-origin only, or strip
   credentials on a cross-origin redirect. Verify reqwest's redirect and header-stripping behavior at
   the pinned version. `validate_custom_endpoint_url` then delegates to `EndpointPolicy`; the
   loopback/LAN relaxation is AI-02's user-facing change. Third-party runtimes (Goose, MCP servers,
   shells) are out of the policy's reach; SEC-01 documents that.
5. **Egress test.** Add a nextest integration test in `crates/http_client` (or `app`) that sets the OSS
   `ChannelState` and points it at a local listener that counts connections. It drives the autoupdate
   check, a team-scoped GraphQL call and a channel-versions fetch, and asserts zero connections.
   Process-attributed capture stays manual, in warp-qn1be.

## Scope / non-goals
- Not deleting the autoupdate, Drive or GraphQL code (unwire, don't delete).
- Not containing third-party agent processes (SEC-01 documents the limit; OS containment is research).
- Not the UI for modes (FND-03 / UI settings IA, warp-j6opu).

## Acceptance criteria
- **FND-02/AC-1**: When Synth Term starts on a fresh profile with no network, it shall open a working
  terminal with no login prompt and no subscription or entitlement check.
- **FND-02/AC-2**: While the OSS channel has the disabled server root, the HTTP client shall refuse,
  without opening a socket, any request whose origin is the disabled root or a hosted Warp host.
- **FND-02/AC-3**: While the OSS channel runs, the app shall start no autoupdate poll or daily update
  check.
- **FND-02/AC-4**: While `warp_cloud_enabled()` is false, the app shall open no WebSocket or SSE
  connection to `ws_server_url()` or `rtc_http_url()`, including on reconnect and retry.
- **FND-02/AC-5**: When an app-owned request to a user-configured endpoint fails, the app shall
  return an actionable error that names the endpoint.
- **FND-02/AC-6**: The endpoint policy shall allow HTTPS endpoints and loopback HTTP endpoints.
- **FND-02/AC-7**: If an app-owned request is redirected to another origin, then the client shall not
  forward the Authorization header or provider key to the new origin.
- **FND-02/AC-8**: While Offline mode is selected, the endpoint policy shall deny every app-owned
  request whose destination isn't a loopback address.
- **FND-02/AC-9**: When the egress regression test runs, it shall observe zero connections to the
  sinkhole or Warp hosts while driving the autoupdate, team-scoped GraphQL and channel-versions paths
  under OSS.
- **FND-02/AC-10**: If an endpoint uses plain HTTP to a private or link-local address, then the
  endpoint policy shall deny it unless the user has opted in for that endpoint.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p http_client -p warp_server_client`; `cargo nextest run -p warp_core -E 'test(service_policy) or test(filter_unsupported)'`; installed build: 30 min idle with `netstat -ano` filtered on the app PID, expecting no `192.0.2.0:9` SYN_SENT (heavy `warp` tests run on tridentx) |
| macOS | Same nextest set; Little Snitch or `nettop -p <pid>` during the warp-qn1be walk |
| Linux | Same nextest set; `ss -tnp` plus a DNS sinkhole for `*.warp.dev` during first launch |

## Security / license review
The guard is defense in depth: a deny decision must not log URLs with tokens in their query. The
policy covers app-owned clients only (`http_client`, `reqwest` in `app/src/server/telemetry/mod.rs`,
the MCP transports in `crates/mcp/src/runtime.rs`); list any client built outside `http_client` in
FND-01. Don't claim an air gap.

## Overlaps and existing work
- warp-qn1be (LOCAL-FIRST-CLEANUP T-2): the manual runtime audit; FND-02/AC-9 automates part of it.
- warp-d5ncl (T-6): hides the updater and changelog *UI*. FND-02/AC-3 stops the background poll
  those surfaces would trigger.
- AI-02 uses `EndpointPolicy` for its loopback/LAN UX; SEC-01 owns the credential side of redirects.
- `docs/planning/conversation-backlog.md` item #10 (quiet leftover GraphQL to `192.0.2.0:9`).

## Decisions (recommended options accepted 2026-12-16)
- Autoupdate: strip the flag in the OSS filter (recommended; one-line fork change), or gate
  `start_polling` on `autoupdate_config` (more general, touches upstream code).
- Default mode Independent (recommended), with Offline as a setting.

## References
- Consolidated spec §5.1, §8 (network independence); `specs/SYNTH-TERM-ROADMAP/spec.md` §5, SPEC/AC-1/2.
- `docs/architecture/synth-fork.md`, `docs/guides/oss-windows-runtime-warnings.md`.
- Wiki claim "Requests to 192.0.2.0:9 are update checks…" (llmwiki, status candidate, 2026-11-06).
