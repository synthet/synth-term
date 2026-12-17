---
id: PST-01
title: Durable workspace snapshots and shutdown-safe last-known-good state
priority: P0
score: 10
effort: L
depends_on: [FND-01]
milestone: M1
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [PST-01] Durable workspace snapshots and shutdown-safe last-known-good state

## Problem
Synth Term keeps exactly one copy of the session layout, and every save replaces it. A single bad
save, such as one taken while Windows kills every shell during a restart, wipes the tabs the user
expects back. The owner lost tabs this way on 2026-11-20. The local, git-ignored session
transcripts at the repo root,
`2026-11-19-201719-why-sometimes-after-system-reboot-and-warp-resart.txt`,
`2026-11-20-010237-why-sometimes-after-system-reboot-and-warp-resart.txt` and
`2026-11-21-003107-why-after-ther-last-restart-all-tabs-session-tr.txt`, record the evidence. Each
dying shell closed its pane, each close re-saved a shrinking session, and then "No windows left,
terminating app" ran. The source spec §5.5 (persistence level A) asks for transactional snapshots,
last-known-good generations, atomic writes, a backup before migration and recovery from a corrupt
snapshot.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Snapshot model: windows, tabs, the pane tree, cwd, shell launch data, and conversation ids per pane | `app/src/app_state.rs` `AppState`, `TerminalPaneSnapshot`, `LeafContents::is_persisted` |
| Exists | A save fires on almost every UI change and is skipped during a cross-window drag | `app/src/workspace/global_actions.rs` `save_app` |
| Partial | Windows with no tabs are dropped from the snapshot, so a session that shrinks still saves | `app/src/app_state.rs` `get_app_state` (`if !snapshot.tabs.is_empty()`) |
| Partial | **Single generation.** One transaction deletes every layout table and re-inserts them; no history is kept | `app/src/persistence/sqlite.rs` `save_app_state` |
| Exists | The writer thread collapses queued snapshots to the latest one | `app/src/persistence/sqlite.rs` `deduplicate_events` |
| Exists | Shutdown guard (4c371ee6, `warp-mj4v3` in review): `is_session_ending()` = macOS system-quit latch, or `SM_SHUTTINGDOWN` on Windows; the `Event::Exited` pane close and `save_app` are skipped; `SetProcessShutdownParameters(0x3FF)` | `app/src/system/shutdown.rs`, `app/src/pane_group/pane/terminal_pane.rs` (`Event::Exited`), `app/src/platform/windows.rs`, `app/src/lib.rs` (`on_should_terminate_app`) |
| Missing | A real-reboot check of that guard. The 2026-11-22 transcript shows that the only restart observed was a normal quit, and no "OS session is ending" log line has been seen yet | `2026-11-22-012813-why-after-ther-last-restart-all-tabs-session-tr.txt` (local, git-ignored) |
| Missing | Linux session-end detection: `platform_is_session_ending` always returns `false` | `app/src/system/shutdown.rs` |
| Missing | Windows `WM_QUERYENDSESSION`/`WM_ENDSESSION` handling; detection is macOS-only in the winit fork | `crates/warpui/src/windowing/winit/event_loop/mod.rs` (`terminate_app_requested` comment) |
| Conflict | A mass shell exit **without** an OS shutdown still empties the session: during `warp-k7h9k` the app quit with "No windows left" while the test suite ran | `warp-k7h9k` notes |
| Partial | Schema migrations are versioned by diesel, but they run in place with **no backup** | `crates/persistence/migrations`, `app/src/persistence/sqlite.rs` `setup_database` (`run_pending_migrations`) |
| Missing | Corruption detection: there is no `quick_check`/`integrity_check`. A failed open or migration gives `(None, None)`, which disables persistence for the run | `app/src/persistence/sqlite.rs` `initialize` |
| Conflict | A failed read returns `None` (`read_persisted_data`), the app starts empty, and the first `save_app` then deletes the unreadable rows | `app/src/persistence/sqlite.rs` `read_persisted_data`, `save_app_state` |
| Conflict | A tab whose pane tree fails to read is silently dropped (`read_root_node(conn, tab.id).ok()?`) and is gone after the next save | `app/src/persistence/sqlite.rs` `read_sqlite_data`, `read_node` |

## Proposed change
1. **Real-reboot verification** of the `warp-mj4v3` guard on Windows 11 and macOS, with a
   written protocol and a log grep for "OS session is ending" and "Shell exited during OS session
   teardown". The result goes into a report under `docs/reports/`.
2. **Snapshot generations.**
   - Add a `snapshot_generations` table to the existing SQLite through a new diesel migration:
     id, created_at, app version, a layout signature, tab/pane counts, status `complete` and
     `protected_reason`. Add a generation id to the layout root rows.
   - `save_app_state` inserts a new generation only when the **layout signature** changes
     (windows, tabs, pane tree, cwd). Saves that change only bounds, focus or panel widths update
     the newest generation in place, so focus and resize saves cannot evict history.
   - Prune to the last N layout generations (recommend N = 5, owner accepted). Protected
     generations (steps 3 and 4) are never pruned. Block rows stay keyed by pane uuid and are not
     copied.
3. **Launch anchor and last-known-good restore.**
   - The generation restored at startup is marked `protected_reason = launch` and kept until the
     next successful launch.
   - `read_sqlite_data` tries the newest complete generation. If any tab fails `read_root_node`,
     or the generation is empty while an older one has tabs, it falls back to the previous
     generation and logs which one it used.
   - The `.ok()?` that drops a tab becomes a counted failure.
   - A "Restore previous session" palette command lists the retained generations as a manual
     escape hatch.
4. **Close-cause burst guard.**
   - Tag each tab removal with its cause: a user close action (tab or pane close, quit), or a
     shell exit (`Event::Exited` in `app/src/pane_group/pane/terminal_pane.rs`).
   - A user typing `exit` in one shell stays an ordinary single removal.
   - When two or more shell-exit removals happen within a burst window (recommend 10 s, owner to
     confirm) with no user close action in between, mark the generation from before the first exit
     `protected_reason = burst`.
   - The next launch restores that generation, unless the user made a layout change after the
     burst.
   - This covers the one-tab-per-save shrink of 2026-11-20, `warp-k7h9k`, Linux session end and
     any mass exit the shutdown guard misses.
5. **Read-failure latch.** If `read_persisted_data` or `init_db` fails, copy the database (with
   its `-wal` and `-shm` files) to `<db>.broken-<timestamp>` before any write. Start with an
   empty session and keep older generations untouched.
6. **Pre-migration backup and integrity check.** Before `run_pending_migrations` changes the
   schema version, use SQLite's online backup to write `<db>.pre-migration-<version>`. Run
   `PRAGMA quick_check` at startup. On failure, restore from the newest backup or open a new
   database, and keep the broken file. Keep the last 2 backups (owner accepted).
7. **Windows session-end message (follow-up).** `WM_QUERYENDSESSION` through a window subclass
   or a patch to the winit fork. Split it out if the reboot test in step 1 shows that
   `SM_SHUTTINGDOWN` is enough.

Changes go in fork-owned functions inside `app/src/persistence/sqlite.rs` and a new
`app/src/persistence/generations.rs` (new). Register them in the fork feature registry
(SYNTH-TERM T-1). Feature flag: none, because this is a correctness fix, but keep a setting-free
kill switch constant for one release (owner accepted).

## Scope / non-goals
- In scope: level A (layout, cwd, environment profile, scrollback through the existing `blocks`
  table).
- Not in scope:
  - Agent resume (PST-02).
  - Archive and export (PST-03).
  - Process survival across reboot (PST-04 and PST-06).
- No second database file (spec.md §9, owner accepted).
- No change to the TUI scope (`PersistenceScope::Tui`) beyond what shared code gives it for free.

## Acceptance criteria
- **PST-01/AC-1**: When Windows 11 or macOS restarts with Synth Term open on at least 3 tabs, Synth
  Term shall restore every tab, its cwd and its block history on the next launch, as recorded in a
  reboot test report with the log lines.
- **PST-01/AC-2**: When a save changes the layout signature, the persistence layer shall add a new
  complete generation, whereas a save that changes only geometry or focus updates the newest
  generation in place without evicting older generations.
- **PST-01/AC-3**: If the newest generation is empty or any of its tabs fails to read while an
  older generation has tabs, then Synth Term shall restore the newest generation that reads
  completely and log the generation it used.
- **PST-01/AC-4**: If two or more shells exit within the burst window without a user close action,
  then Synth Term shall restore the generation from before the first of those exits on the next
  launch.
- **PST-01/AC-5**: If reading the persisted data fails at startup, then Synth Term shall copy the
  database files aside before it writes anything to them.
- **PST-01/AC-6**: When a tab fails to read, the restore path shall count and log that failure
  instead of dropping the tab silently.
- **PST-01/AC-7**: When a schema migration is pending, Synth Term shall write a backup of the
  database before it applies the migration.
- **PST-01/AC-8**: If `PRAGMA quick_check` fails at startup, then Synth Term shall restore the
  newest backup or start with a new database, keeping the broken file for diagnosis.
- **PST-01/AC-9**: While Synth Term runs, the persistence layer shall retain the generation it
  restored at startup until the next successful launch.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | Manual reboot protocol, 3 runs: 3+ tabs with history, restart without quitting, then run `Select-String` on the `warp-oss.log*` files for the two log lines. Unit: `cargo nextest run -p warp -E 'test(shutdown) or test(sqlite) or test(app_state)'` |
| macOS | Same reboot protocol through the system restart (exercises the `TerminationRequestSource::System` latch); the same unit filter |
| Linux | Unit tests only. Logout/shutdown has no detection, so AC-4 (burst guard) is the protection. Check that a logind session end restores the pre-exit generation |
| All | New tests in `app/src/persistence/sqlite_tests.rs`: round-trip of N generations; in-place geometry and focus saves; launch anchor kept; fallback when the newest generation has a corrupt `pane_nodes` row (an orphan leaf, the case described in `LeafContents::is_persisted`); burst guard with 1-tab-per-save shrink and same-second exits; read-failure copy; pre-migration backup with a fixture database at an older migration |

## Security / license review
- Snapshots hold cwd, shell launch data and tab titles, but no credentials. Keep it that way. The
  backup files sit next to the database and inherit its directory ACLs.
- Use `ensure_owner_only_dir`/`ensure_owner_only_file` (as `PersistenceScope::RemoteServerDaemon`
  does) only if the owner wants backups locked down further (owner accepted).
- License: fork-owned code under the repository's AGPL terms. No new dependencies; SQLite online
  backup is already available through `diesel`/`libsqlite3-sys` (verify at pinned version).

## Overlaps and existing work
- `warp-mj4v3` (review): the shutdown guard. PST-01.1 verifies it and does not reimplement it.
- `warp-k7h9k`: a mass shell exit from the test suite. AC-4 protects the snapshot, but the
  root-cause fix stays in that ticket.
- SYNTH-TERM T-7: a one-time copy of the earlier data folder into the new app id. Generations and
  backups must survive that copy; coordinate the order so migration runs after the copy.
- Upstream: warpdotdev/warp#15269 and #16199 (shutdown reports). PR #15990 was closed unmerged; it
  is the pattern behind `warp-mj4v3`.

## Decisions (recommended options accepted 2026-12-16)
- **Generations kept:** recommend N = 5 layout generations plus protected ones. Alternative:
  time-based, keeping one per hour for 24 h.
- **Burst window:** recommend 2+ shell-exit removals within 10 s. Alternative: any shell-exit
  removal when no other shell is alive.
- **Windows session-end message:** recommend doing it only if the reboot test fails.
  Alternative: always add a `WM_QUERYENDSESSION` hook in the winit fork.

## References
- Source spec §5.5 (level A), §8 "Workspace recovery".
- Commits: 4c371ee6 (shutdown guard), 1501f8bf (fast-forward to master).
- Local, git-ignored transcripts at the repo root, dated 2026-11-19 to 2026-11-22.
- warpdotdev/warp#15269, #16199, PR #15990 (read-only upstream).
