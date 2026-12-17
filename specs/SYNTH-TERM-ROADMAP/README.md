# Synth Term roadmap — index

Elaborated from `synth-term-consolidated-spec-2026-11-26.md` against `master` at `0e6fd3ac`
(2026-11-27).

| File | What |
|---|---|
| [spec.md](spec.md) | Product direction, the baseline, decisions (owner to confirm), architecture mapped to modules, milestones, cross-cutting ACs, verification matrix |
| [tasks.md](tasks.md) | 108 task rows (one PR each), AC traceability, execution order |
| [tasks-import.md](tasks-import.md) | The same tasks renumbered `T-n` with global `AC-n` for `flow_import_tasks`; covered rows left out |
| [items/](items/) | One spec per backlog ID (37) |

## Items by milestone

- **M0**: [FND-01](items/FND-01.md)
- **M0-M1**: [REL-01](items/REL-01.md)
- **M1**: [FND-02](items/FND-02.md), [FND-03](items/FND-03.md), [PST-01](items/PST-01.md), [TRM-01](items/TRM-01.md)
- **M1-M2**: [SEC-01](items/SEC-01.md)
- **M1-M3**: [UI-03](items/UI-03.md)
- **M2**: [AGT-01](items/AGT-01.md), [AGT-02](items/AGT-02.md), [AGT-03](items/AGT-03.md), [AI-01](items/AI-01.md), [AI-02](items/AI-02.md), [UI-01](items/UI-01.md), [PST-02](items/PST-02.md)
- **M2-M3**: [UI-02](items/UI-02.md)
- **M3**: [AGT-04](items/AGT-04.md), [AGT-05](items/AGT-05.md), [PST-03](items/PST-03.md), [AI-03](items/AI-03.md), [AI-04](items/AI-04.md), [TRM-02](items/TRM-02.md), [TRM-03](items/TRM-03.md), [UI-04](items/UI-04.md), [REL-02](items/REL-02.md)
- **M4**: [AGT-06](items/AGT-06.md), [AGT-07](items/AGT-07.md), [PST-04](items/PST-04.md), [PST-05](items/PST-05.md), [UI-05](items/UI-05.md), [AI-05](items/AI-05.md), [FND-04](items/FND-04.md), [INT-01](items/INT-01.md), [INT-02](items/INT-02.md)
- **M5**: [AGT-08](items/AGT-08.md), [AGT-09](items/AGT-09.md), [PST-06](items/PST-06.md)

## Overlap map (existing work: reuse it, don't duplicate)

| Existing work | Where it is | Roadmap items |
|---|---|---|
| Local-first cleanup epic `warp-8jj9z` (11 tickets) | local agent-flow; spec in `specs/LOCAL-FIRST-CLEANUP/spec.md` | FND-02 (`warp-qn1be`), FND-03, UI-02/UI-04 (`warp-j6opu` settings IA, `warp-fomua`, `warp-3st0e`), AI-01 (`warp-zh416`), INT-02 (`warp-qbc4j`) |
| SYNTH-TERM fork hardening and rename (T-1..T-14) | the zephyr agent's tracker; spec on `origin/docs/synth-term-epic` | UI-03, REL-01, REL-02 |
| `warp-mj4v3` Windows tabs survive OS shutdown | local agent-flow, review | PST-01 |
| `warp-k7h9k` test suite kills shells in the running app | local agent-flow | TRM-01 |
| `warp-w211k` Claude update-plugin chip | local agent-flow | TRM-03 |
| Fork feature survey (T-12) | `docs/reports/fork-feature-candidates.md` | AI-03/04, TRM-02, UI-05 |
| Self-hosted remote control | `specs/self-hosted-remote-control/`, `docs/guides/self-hosted-remote-control.md` | INT-02 |

Since the baseline, `warp-zh416`, `warp-i06tj`, `warp-fomua` and `warp-9wwt2` are done (PRs #27 to #30). The code for
`warp-w211k` is merged too (PR #20), but its ticket is still open.

## Conventions

- Paths are relative to the repo root. `<branch>:<path>` cites a file that exists only on that branch.
- A file marked "(new)" is proposed, not existing.
- "(owner to confirm)" marks a recommendation the owner hasn't approved yet. On 2026-12-16 the agent took the recommended option on each of them as the working
  choice (chosen by the agent; owner to confirm). [spec.md](spec.md) §9 lists the ones that had no single recommendation.
- The product name is Synth Term. "Synth Warp" appears only when quoting current code or describing migration.
