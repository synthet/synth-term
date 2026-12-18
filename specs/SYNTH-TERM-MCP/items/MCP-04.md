---
id: MCP-04
title: Read bounded terminal output and search redacted text
priority: P1
effort: L
milestone: M2
depends_on: [MCP-01, MCP-06]
status: proposed
baseline: master 98220b62 (reviewed 2026-12-17)
---

# [MCP-04] Read bounded terminal output and search redacted text

## Problem

A caller needs the last failing command or a live TUI screen without copying
an entire session or blocking the renderer.

## Current state at 98220b62

| Status | Finding | Evidence |
|---|---|---|
| Partial | `output_to_string` materializes grid contents | `app/src/terminal/model/block.rs` |
| Conflict | `AltScreen::output_to_string` subtracts one from dimensions and passes `RespectObfuscatedSecrets::No` | `app/src/terminal/model/alt_screen.rs` |
| Partial | Global matcher starts empty, explicit matcher API exists | `crates/secret_redaction/src/lib.rs` · `find_secrets_in_text_with_levels_using_regex` |

## Proposed change

### Proposed read contract

Require an explicit instance, pane and content grant on each call. Resolve the
terminal and check its session identity. Deny remote, shared, password and
otherwise restricted surfaces by default. If eligibility is unknown, withhold.
A missing terminal is a typed error, distinct from empty output.

| Operation | Selection | Result |
|---|---|---|
| `terminal.blocks.list` | Newest first, default 20, max 100 | Block ID, state, nullable exit code and times, optional masked command and cwd |
| `terminal.output.read` | auto, screen, block with ID, or recent_blocks with count | Actual source, IDs, text, truncated, next cursor and optional total lines |
| `terminal.output.search` | Literal query of 1–256 UTF-8 bytes, optional block | Up to 50 matches with line numbers and one adjacent logical line each |

Auto selects a live alternate screen or the latest block. Screen reads the
visible viewport only. If normal viewport mapping is unavailable, advertise
alternate-only support and reject explicit normal screen reads. A screen has
no continuation. Require exactly one explicit head or tail limit when
overriding the default tail of 100 lines. Default to 32 KiB of UTF-8 text.
Apply hard ceilings of 500 lines and 128 KiB across the whole response.

### Snapshot algorithm

1. Validate limits before allocation. Capture a generation, session and bounds.
   With one leaf `TerminalModel` lock, visit at most 256 KiB of source and
   1,000 rows per call. Enforce a cell budget even for a single long row.
   Never call back into a view or acquire the same model again.
2. Guard either zero dimension before subtraction. Use `bounds_to_string`
   with `RespectObfuscatedSecrets::Yes` over bounded ranges. Copy complete
   logical lines, joining soft wraps. Withhold an incomplete edge line or
   oversized line, record an omission and advance past it safely.
3. Release the lock. Strip control sequences. Apply independently compiled
   defaults plus mandatory policy and user rules before matching or slicing.
   If required matchers fail, return no content. For multi-line rules require
   adequate context or suppress uncertain boundary spans. Include command,
   path and context strings in the same process.
4. Match only the masked representation. Return no raw match counts, offsets
   or suggestions. Truncate on UTF-8 boundaries, enforce the response cap
   again after masking, then recheck authorization.
5. Bind an opaque cursor to the instance, pane, session, block set, generation,
   policy and query. Expire after 30 seconds. On mutation or eviction reject it.
   Report partial scans and unknown totals honestly. Never walk all scrollback
   to compute a count. Keep no raw snapshot cache in the adapter.

## Acceptance criteria

- **MCP-04/AC-1** Without content permission the app shall block every output tool and resource.
- **MCP-04/AC-2** Snapshot work shall stay within source and result budgets under resize and long-line stress.
- **MCP-04/AC-3** The application shall mask seeded secrets before pagination, literal search and serialization.
- **MCP-04/AC-4** A stale cursor shall fail without disclosing replacement content.
- **MCP-04/AC-5** When required redaction fails the server shall release no text.

## Test plan

| Fixture | Expected result |
|---|---|
| Default and custom canaries with visual masking off | Absent from results, search oracle, resource, error and logs. |
| Zero-sized TUI and concurrent resize | Empty or stale result, responsive UI. |
| Huge wrapped row, emoji, secret crossing page edge | Bounded copy, valid UTF-8 and no partial secret. |
| Block evicted or pane replaced | Cursor rejected with no fallback. |

## Security and scope

Redaction cannot identify every secret. Content access may disclose private
data to the MCP host. Disable regex search and unredacted mode for v1.

## Existing work and owner decision

Reuse the redaction crate without mutating visual settings. Owner to confirm
mandatory masking and the proposed limits after profiling on all desktops.

See the [shared contract](../spec.md) and [delivery plan](../tasks.md).
