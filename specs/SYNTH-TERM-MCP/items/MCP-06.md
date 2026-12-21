---
id: MCP-06
title: Serve typed MCP tools over stdio
priority: P0
effort: L
milestone: M1
depends_on: [MCP-01]
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-06] Serve typed MCP tools over stdio

## Problem

An MCP host needs a stable process even when no desktop instance is running.
Each call must pick the intended live process without inheriting the user's
current selection or exposing an unconstrained command dispatcher.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Exists | Workspace rmcp 3.5 requirement and schemars 1 | `Cargo.toml` |
| Different role | Explicit client and transport features | `crates/mcp/Cargo.toml` |
| Partial | Blocking HTTP client and broker exchange | `crates/local_control/src/client.rs` · `send_request` |
| Constraint | Pre-GUI CLI path attaches Windows console, release GUI uses Windows subsystem | `app/src/lib.rs` and `app/src/bin/oss.rs` |

## Proposed change

### Process contract

Add `crates/warp_mcp_server/` (new) as a separate workspace package producing
a console binary named `synthterm-mcp`. Keep WarpUI and the GUI executable
out of the dependency graph. Verify the required server, schema and stdio
features against the workspace lockfile. Keep the existing GUI and CLI parsers
unchanged. Do not promise the export's startup time or binary size.

On initialize negotiate protocol and advertise only supported MCP capabilities.
Process UTF-8 newline-delimited JSON-RPC on standard streams. Keep diagnostics
on stderr. On EOF cancel queued work, close transports and exit. Never launch
a desktop, open a port, modify client config or print a startup banner.

### Routing

1. Discover live records for the selected channel. Show only validated peers.
   Return an empty list if none is published. A disabled listener and a closed
   application may be indistinguishable. Do not claim to know which occurred.
2. Require instance ID for all scoped calls. Validate the selected endpoint,
   query capabilities, check strict tool inputs and resolve the mapped action.
   Reject mismatched parent IDs. Never select a sibling after restart.
3. Acquire a fresh action grant for each underlying request. Use bounded async
   broker I/O and HTTP with proxies and redirects disabled. Enforce loopback,
   exact host, deadlines, bounded response streaming and request ID matching.
   Start with eight outstanding calls and one mutation at a time per instance.
4. Use 5 seconds for ordinary calls. Fail a full queue immediately. Check
   deadlines again before dispatch. A dropped response after dispatch leaves
   an unknown result. A caller must inspect live state before trying again.
5. Convert typed failures into sanitized tool errors. Return structured content
   and a compatible text representation from the same sanitized object. Test
   serialized size after duplication and escaping.

### Discovery and resource parity

Maintain a static safe core for discovery. For optional tools use the union of
negotiated features across current peers and recheck the selected peer on every
call. Notify capable hosts when the list changes. Reconnect hosts that cache it.
Invalidate descriptors on failure, policy transition and instance replacement.
Never use MCP annotations, hidden tools or URI prefixes as access controls.

## Acceptance criteria

- **MCP-06/AC-1** The standalone process shall initialize and list instances with no GUI running.
- **MCP-06/AC-2** A stale or unspecified scoped instance shall cause no redirect to another process.
- **MCP-06/AC-3** Every tool and resource shall enforce its mapped grant and bounded schema.
- **MCP-06/AC-4** A timed-out mutation shall cause no automatic retry.
- **MCP-06/AC-5** Packaged subprocesses shall emit only valid MCP frames on stdout and exit on EOF.

## Test plan

| Fixture | Expected result |
|---|---|
| Mocked peer with partial capabilities | Unknown inputs rejected, missing optional actions absent. |
| Two instances, one restarted | Stale ID rejected, no rerouting. |
| Packaged Windows, Linux and macOS subprocess | Clean initialize, list, call, read resource and EOF. |
| Slow broker and lost create response | Bounded wait, no duplicate mutation. |

## Security and scope

Bound request frames and result frames to 1 MiB. An oversized frame cannot
reach the app. Log coarse codes only. Run the server locally without any
remote telemetry or credential-bearing command line.

## Existing work and owner decision

AGT-05 covers outbound client profiles. This server is independently configured
by its host. Coordinate executable naming with warp-n0zqz. Owner to confirm
standalone stdio first. Defer the GUI alias until inherited-pipe tests pass.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
