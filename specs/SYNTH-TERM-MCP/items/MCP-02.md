---
id: MCP-02
title: Publish an authenticated Windows endpoint
priority: P0
effort: L
milestone: M1
depends_on: [MCP-01]
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-02] Publish an authenticated Windows endpoint

## Problem

A Windows user needs to connect to the intended running app. Protect both discovery and credential exchange before enabling publication.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Blocked | `local_control_publication_supported` excludes Windows, credential functions have Unix/test guards | `app/src/local_control/mod.rs` |
| Partial | Home directory fallback, socket filename checks, cleanup and tasklist liveness | `crates/local_control/src/discovery.rs` |
| Missing | Non-Unix broker exchange | `crates/local_control/src/client.rs` · `request_credential_over_socket` |

## Proposed change

### Discovery lifecycle

1. Resolve the OS per-user LocalAppData location. Fail if unavailable. Use a
   product-specific directory and per-instance random identifier.
2. Create the directory and temporary record with protected DACLs at creation.
   Verify ownership and access on opened handles. Reject reparse points,
   unexpected inherited grants and non-local paths. Use bounded JSON and
   an atomic same-directory replace. Readers apply the same checks.
3. Model Unix socket basenames and Windows pipe identities separately. Derive
   the pipe name from a validated instance ID. Never join a pipe name to a
   directory or pass it to socket deletion or orphan sweeping.
4. Bind the loopback listener and establish a protected broker before publishing.
   Roll back both on failure. Withdraw discovery and revoke grants on stop.
   Drop only owned handles and records. A PID liveness check can prune stale
   entries only on positive evidence of exit. Access denied means unknown.

### Broker handshake

Use a local-only pipe. Reserve the first instance, reject remote clients and
retain a server handle across accepts. Supply an explicit security descriptor,
limit connection rights and prevent clients creating sibling pipe instances.
See [Microsoft's access rights guidance](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights).

Validate server process identity against protected registration, including user,
process lifetime and session, before sending a fixed, bounded nonsecret hello.
Use identification-level client quality of service. The server reads only that
hello before inspecting the connected token. PID alone is insufficient.

On a dedicated synchronous thread, follow the
[Windows impersonation contract](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-impersonatenamedpipeclient).
Compare token user and logon session to the app owner. Revert on every path
before parsing a credential request or entering async work. Treat failure to
revert as fatal. Reject identity errors with no grant. Time out incomplete
frames and bound concurrent connects. Route authenticated requests into
the same policy and credential functions as Unix.

### Enablement

Change Unix-only guards for shared code deliberately. Limit publication to
tested desktop platforms. Keep Unix peer UID checks, socket paths and file
permissions intact. Gate the Windows release on packaged, two-account tests.

## Acceptance criteria

- **MCP-02/AC-1** An unsafe discovery path or ACL shall prevent publication and client use.
- **MCP-02/AC-2** A failed server identity check shall prevent the client from requesting a credential.
- **MCP-02/AC-3** Remote, malformed, expired and wrong-user connections shall receive zero grants.
- **MCP-02/AC-4** On shutdown the instance shall withdraw only its own record and reject prior grants.
- **MCP-02/AC-5** Unix builds shall retain peer and private-file enforcement.

## Test plan

| Fixture | Expected result |
|---|---|
| Windows 11, two local users | Only the owning logon can obtain a grant. |
| Occupied pipe, remote peer, recycled PID | Fail closed without forwarding a request. |
| Shutdown during publication | No discoverable partial record or orphaned listener. |
| Linux and macOS | Existing private directory and peer credential checks still pass. |

## Security and scope

Authentication establishes an OS principal. It cannot distinguish trusted apps
from other programs under that principal. Never serialize a bearer to disk.

## Existing work and owner decision

This supplies the Windows prerequisite called out by INT-01.1. The owner must
confirm the Windows publication change before rollout. The proposed replacement
of tasklist is a liveness optimization independent of the trust decision.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
