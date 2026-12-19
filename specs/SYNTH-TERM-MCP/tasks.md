# Delivery plan

One proposed PR per numbered row. Each item defines the referenced acceptance criteria.
The covered row is an external prerequisite. Skip the conditional M3 work while
Level 2 is deferred. The table records dependencies, not a tracker import.

## M0

| ID | Task | Owner role | Files / areas | Depends on | ACs | Verification |
|---|---|---|---|---|---|---|
| MCP-01.1 | Freeze legacy fixtures and add extension negotiation | Protocol | catalog, protocol, metadata | — | MCP-01/AC-1, MCP-01/AC-2 | Old and new decoder matrix |
| MCP-01.2 | Implement scoped storage, migration, revocation and Scripting UI | App | settings, permissions, broker, bridge | MCP-01.1 | MCP-01/AC-1, MCP-01/AC-3, MCP-01/AC-4, MCP-01/AC-5 | Policy matrix and crash fixtures |

## M1

| ID | Task | Owner role | Files / areas | Depends on | ACs | Verification |
|---|---|---|---|---|---|---|
| MCP-02.1 | Separate endpoint types and implement protected discovery | Windows | discovery, client | MCP-01.1 | MCP-02/AC-1, MCP-02/AC-5 | ACL, path and cleanup fixtures |
| MCP-02.2 | Authenticate both pipe ends and gate publication | Windows | client, server, build features | MCP-01.2, MCP-02.1 | MCP-02/AC-2, MCP-02/AC-3, MCP-02/AC-4, MCP-02/AC-5 | Real two-user test and Unix regression |
| MCP-06.1 | Add stdio package, descriptor negotiation and mock bridge | Adapter | workspace, server, client | MCP-01.2 | MCP-06/AC-1, MCP-06/AC-2, MCP-06/AC-3, MCP-06/AC-4 | Frame, schema, timeout and routing fixtures |
| MCP-06.2 | Package console binary and document manual host configuration | Release | packaging, guide | MCP-06.1, MCP-02.2 | MCP-06/AC-3, MCP-06/AC-5 | Three desktop subprocess smokes |

## M2

| ID | Task | Owner role | Files / areas | Depends on | ACs | Verification |
|---|---|---|---|---|---|---|
| MCP-03.1 | Add revisioned workspace snapshots and rich create actions | Workspace | resolver, layout, metadata | MCP-01.2, MCP-06.1 | MCP-03/AC-1, MCP-03/AC-2 | Insertion and directory fixtures |
| MCP-03.2 | Extract ID-based group operations and wire layout tools | Workspace | workspace view, grouping, bridge | MCP-03.1 | MCP-03/AC-2, MCP-03/AC-3, MCP-03/AC-4 | Ordering and selection tests |
| MCP-03.3 | Add close previews and observed outcomes | Workspace | close, group lifecycle, adapter | MCP-03.2 | MCP-03/AC-2, MCP-03/AC-5 | Cancel and partial close tests |
| MCP-04.1 | Implement bounded masked snapshots and block reads | Terminal | terminal model, redaction, bridge | MCP-01.2 | MCP-04/AC-1, MCP-04/AC-2, MCP-04/AC-3, MCP-04/AC-5 | Canaries, huge rows and lock stress |
| MCP-04.2 | Add cursors, literal search, tools and screen resource | Terminal | protocol, reader, adapter | MCP-04.1, MCP-06.1 | MCP-04/AC-1, MCP-04/AC-2, MCP-04/AC-3, MCP-04/AC-4, MCP-04/AC-5 | Search and resource parity fixtures |
| MCP-07.1 | Add draft identity checks and guarded staging tool | Terminal | app_state, input editor, adapter | MCP-01.2, MCP-06.1 | MCP-07/AC-1, MCP-07/AC-2, MCP-07/AC-3, MCP-07/AC-4 | Draft race, denied input and PTY spy |

## M3

| ID | Task | Owner role | Files / areas | Depends on | ACs | Verification |
|---|---|---|---|---|---|---|
| MCP-05.1 | Covered by INT-01.1 in SYNTH-TERM-ROADMAP — decision, schema and session producers | existing | roadmap | — | MCP-05/AC-1 | Check recorded approval and fixtures |
| MCP-05.2 | Integrate approved status projection and notification tools | Agents | adapter, notification model, bridge | MCP-05.1, MCP-01.2, MCP-06.1 | MCP-05/AC-1, MCP-05/AC-2, MCP-05/AC-3, MCP-05/AC-4 | Mixed session and unread fixtures |
