# Synth Term MCP design

Start with the [decisions and example](spec.md), then use the [PR sequence](tasks.md).
All changes are proposed against synthet/warp master 98220b62. Paths in code spans
are repository-relative. Parenthesized new paths identify proposals.

| Milestone | Item | Scope | Baseline | Covered by |
|---|---|---|---|---|
| M0 | [MCP-01](items/MCP-01.md) | Preserve existing grants and negotiate extensions | Global toggle and v1 | MCP-01.1, MCP-01.2 |
| M1 | [MCP-02](items/MCP-02.md) | Publish an authenticated Windows endpoint | Publication blocked | MCP-02.1, MCP-02.2 |
| M1 | [MCP-06](items/MCP-06.md) | Serve typed MCP tools over stdio | Client dependencies only | MCP-06.1, MCP-06.2 |
| M2 | [MCP-03](items/MCP-03.md) | Manage windows, tabs, groups and panes by ID | Layout actions and UI grouping | MCP-03.1, MCP-03.2, MCP-03.3 |
| M2 | [MCP-04](items/MCP-04.md) | Read bounded terminal output and search redacted text | Grid access only | MCP-04.1, MCP-04.2 |
| M2 | [MCP-07](items/MCP-07.md) | Stage commands without submitting them | Editor mutations | MCP-07.1 |
| M3 | [MCP-05](items/MCP-05.md) | Expose agent status and attention without transcripts | Local models, export conditional | INT-01.1 plus MCP-05.2 |

## Related work

- [INT-01](../SYNTH-TERM-ROADMAP/items/INT-01.md) owns the session contract and Level 2 decision.
- [INT-02](../SYNTH-TERM-ROADMAP/items/INT-02.md) and warp-qbc4j cover remote sharing.
- [AGT-05](../SYNTH-TERM-ROADMAP/items/AGT-05.md) covers MCP clients and profiles.
- [Legacy security model](../warp-control-cli/SECURITY.md) defines existing CLI authority.
- Local ticket snapshot references include warp-i9ils and warp-m0pj2 for remote orchestration.
  Check live ownership before scheduling. No tickets were created by this design.
