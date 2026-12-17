---
id: AGT-02
title: Local ACP client and process supervisor
priority: P0
score: 10
effort: L
depends_on: [AGT-01, SEC-01]
milestone: M2
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [AGT-02] Local ACP client and process supervisor

## Problem
Consolidated spec §5.2 ("ACP integration details") requires the agent to run as a managed local
child over stdio, not through the terminal PTY, with framing, timeouts, backpressure, bounded queues,
crash isolation, owned-process-only termination and fail-closed permissions. The ACP client on master
does the protocol work well, but it launches the agent as a shell command through a socket bridge,
binds a server conversation, and auto-approves permission requests for unattended cloud runs.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists, reusable | JSON-RPC connection generic over any `AsyncRead`/`AsyncWrite`; ordered `Arrival`; pending inbound requests; `cancel_pending_permission_requests`; `close` (EOF to agent) | `app/src/ai/agent_sdk/driver/harness/acp/connection.rs` `AcpConnection::new` |
| Gap | Notification channel is `async_channel::unbounded()`, so a flooding agent grows memory without limit; `read_loop` uses `read_line` with no line-length cap and silently skips non-JSON lines | same, `AcpConnection::new`, `read_loop` |
| Exists | Protocol v1 constants and version check in the handshake; `session/new`, `session/resume`, `session/prompt`, `session/cancel`, `session/request_permission`, `fs/read_text_file`, `fs/write_text_file`, `_session/steering` | `app/src/ai/agent_sdk/driver/harness/acp/protocol.rs` `PROTOCOL_VERSION`; handshake in `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `AcpHarnessRunner::start` |
| Gap | No `session/load`; resume only via `session/resume` (upstream #16839 adds a `session/load` fallback; not on master) | `app/src/ai/agent_sdk/driver/harness/acp/resume.rs` module doc, `open_session` |
| Exists | 60 s handshake budget per phase | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `HANDSHAKE_TIMEOUT` |
| Coupled | Launch = `BridgeListener::bind` + `bridge_command` executed in the terminal via `TerminalDriver::execute_command`; the agent inherits the shell's PATH | `app/src/ai/agent_sdk/driver/harness/acp/bridge.rs`, `AcpHarnessRunner::start` |
| Coupled | `bind_server_conversation` → `create_external_conversation`; transcript/snapshot uploads; `AttachmentResolver` needs `AIClient` | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs`, `app/src/ai/agent_sdk/driver/harness/acp/attachments.rs` |
| Conflict with SEC-01 | `answer_permission_request` picks `AllowAlways` then `AllowOnce` unless policy denies; with no allow option it picks the **first** option offered | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `answer_permission_request` |
| Conflict with SEC-01 | Policy allows anything "the native executor would ask about" (runs are unattended) and allows when no conversation is bound | `app/src/ai/agent_sdk/driver/harness/acp/policy.rs` module doc, `PolicyRequest::evaluate` |
| Conflict with SEC-01 | `fs/read_text_file` reads any path with no policy check; `fs/write_text_file` writes after a deny-only check | `app/src/ai/agent_sdk/driver/harness/acp/mod.rs` `read_text_file`, `write_text_file` |
| Exists | Async `Command`; Windows default flags `CREATE_NO_WINDOW` + `CREATE_BREAKAWAY_FROM_JOB`; `stay_in_parent_job`; `kill_on_drop`; Unix `new_with_process_group` | `crates/command/src/async.rs` |
| Exists | Windows job wrapper: `ProcessTreeJob::assign(pid)` after spawn, `terminate`, `active_process_count`; dropping it does **not** kill members | `crates/command/src/windows.rs` `ProcessTreeJob`; used by `app/src/terminal/model/session/command_executor/local_command_executor.rs` |
| Partial | Harness force-kill is Unix-only (process-group SIGKILL) | `app/src/ai/agent_sdk/driver/harness/process_control.rs` `force_kill_harness_if_safe` |
| Exists | Mock agent for contract tests (Node) | `app/src/ai/agent_sdk/driver/harness/acp/testdata/fake_agent.mjs` |

## Proposed change
1. **Upstream sync first** (M0 task, not a gate): merge upstream into the fork with the
   `.claude/skills/sync-upstream-fork` flow to pick up the ACP PRs merged after upstream `abb3fe33`
   (2026-11-06): #16753, #16776, #16790, #16799, #16839, #16868, #16905, #16912, #16939/#16984, #16971,
   #16994, #16995 (verify the list against `git log FETCH_HEAD` at sync time). Do this before any PR touches `app/src/ai/agent_sdk/driver/harness/acp/mod.rs`.
2. **Supervisor** `app/src/ai/local_agents/supervisor.rs` (new):
   - Resolve the executable to an absolute path with `warp_util::path::resolve_executable_in_path` against the
     user's login-shell PATH captured once at startup (the bridge used to provide this); refuse relative or
     missing programs with install guidance (reuse `DefaultAdapter::missing_reason` text style from `app/src/ai/agent_sdk/driver/harness/acp/manifest.rs`).
   - Spawn with `command::r#async::Command`, piped stdin/stdout/stderr, explicit cwd,
     scoped env (allowlist + provider profile env from AI-01; never the full parent env, owner accepted).
   - Windows: `stay_in_parent_job()` so the agent dies with Synth Term unless detached (PST-04), then
     `ProcessTreeJob::assign(child.id())` while the `Child` handle is held; shutdown = `session/cancel` →
     close stdin → grace period → `ProcessTreeJob::terminate`. Unix: `new_with_process_group`, then
     SIGTERM → SIGKILL to that group only (reuse `proven_kill_pgid` style guards from `process_control.rs`).
   - stderr → bounded ring buffer (e.g. last 256 KiB, owner accepted) passed through SEC-01 redaction before logs.
   - One agent per (pane, `LocalAgentId`) unless the user opens another; duplicate launch returns an error.
3. **LocalAcpRunner** `app/src/ai/local_agents/acp_runner.rs` (new) implementing `LocalAgentBackend` (AGT-01):
   `AcpConnection::new(child_stdout, child_stdin, handler, executor)`, the same `initialize` request and v1
   check as `AcpHarnessRunner::start` (client info "Synth Term"), `open_session` with `SessionPlan::New` or a
   local resume plan (PST-02), `configure_model_and_thinking_through_acp`, and a `TurnDriver` with the
   AGT-01 `PaneTurnHost`. No `ServerApi`, `task_id`, `bind_server_conversation` or uploads.
4. **Fail-closed request handler** for local runs (new function next to the runner; the cloud
   `answer_permission_request` stays as is):
   - `session/request_permission`: forward to a `PermissionBroker` (new) that UI-01 renders. Until a decision
     arrives the request stays pending; on timeout, pane close or no UI it answers `RejectOnce` (or
     `Cancelled` if no reject option). Never auto-select `AllowAlways`; never "first option".
   - Policy: hard denials from `PolicyRequest::evaluate` still apply first; `Denied(other reason)` maps to
     "ask", not "allow"; no bound conversation maps to deny.
   - `fs/read_text_file` and `fs/write_text_file`: restrict to the trusted workspace root (SEC-01 trust) and
     route writes outside policy-allowed paths through the broker.
   - Stale answers (permission id no longer pending, or session cancelled) are dropped and logged.
5. **Bounded queues**: give `AcpConnection::new` a capacity parameter (default keeps upstream behaviour for the
   cloud runner; local runner passes a bound, e.g. 1024, owner accepted). Because `read_loop` already `await`s `notifications.send`, a bounded
   channel makes it stop reading stdout (backpressure) instead of dropping messages. Add a maximum line length
   (e.g. 8 MiB, owner accepted) and turn skipped non-JSON lines into a counted protocol-error event; close
   the connection after N consecutive bad frames.
6. Child exit or EOF mid-turn → `LocalAgentState::Failed`/`Interrupted`, the open stream is finished with an
   error block, and the terminal pane keeps running.

## Scope / non-goals
- In: spawn, supervise, connect, handshake, prompt/cancel, fail-closed handler, queues, crash handling.
- Not: approval UI widgets (UI-01), keychain (SEC-01), Goose launch spec (AGT-03), remote or WSL agents
  (the bridge doc already notes those need a different transport).
- Not: removing the PTY bridge; cloud and `oz agent run` paths are untouched.

## Acceptance criteria
- **AGT-02/AC-1**: When a local agent is started, the supervisor shall launch it as a direct child with piped stdio, without writing any command to the terminal PTY.
- **AGT-02/AC-2**: If the configured agent program does not resolve to an absolute executable path, then the supervisor shall refuse to start and show an install hint, without falling back to a shell.
- **AGT-02/AC-3**: When the agent answers `initialize` with a protocol version other than 1, the runner shall fail the start with a version message and terminate the child.
- **AGT-02/AC-4**: When the agent sends `session/request_permission` and no user decision arrives within the configured timeout, the runner shall answer with a reject option, or `Cancelled` when none is offered.
- **AGT-02/AC-5**: The local runner shall never select an `AllowAlways` option unless the user chose it for that request.
- **AGT-02/AC-6**: If `fs/read_text_file` or `fs/write_text_file` targets a path outside the trusted workspace root, then the runner shall reject it unless the user approves it.
- **AGT-02/AC-7**: While the notification queue is full, the connection shall pause reading agent output without dropping or reordering notifications.
- **AGT-02/AC-8**: When the agent process exits during a turn, the runner shall mark the session failed or interrupted within the configured deadline (2 s proposed, owner accepted) while the terminal pane keeps accepting input.
- **AGT-02/AC-9**: When the user stops a local agent, the supervisor shall terminate the agent and every descendant it started, and no process outside that tree.
- **AGT-02/AC-10**: When Synth Term exits normally, or (Windows only) is killed, no non-detached local agent process shall remain running. (Windows: parent job object via `stay_in_parent_job` plus `ProcessTreeJob`; Unix: stdin EOF plus process-group signal on normal exit. Unix parent-death cleanup on SIGKILL has no helper in `crates/command` today (`kill_on_parent_process_close` in `crates/command/src/blocking.rs` is Windows-only); Linux `PR_SET_PDEATHSIG` via `pre_exec` is an option, macOS has none, owner accepted.)
- **AGT-02/AC-11**: When a second start is requested for the same pane and agent while one is running, the supervisor shall reject it.
- **AGT-02/AC-12**: The local runner shall not call any `HarnessSupportClient` or `ServerApi` method (mock asserts zero calls).
- **AGT-02/AC-13**: If the agent writes a line longer than the configured maximum or more than N consecutive non-JSON lines, then the connection shall close with a protocol-error status instead of buffering without limit.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp -E 'test(local_agents)'` with `fake_agent.mjs` (needs Node on PATH); job-object test modelled on `crates/command/src/windows_tests.rs` (spawn a fake agent that starts a grandchild, stop, assert `active_process_count() == 0`); kill Synth Term from Task Manager and check with `Get-Process` |
| macOS | same unit tests; process-group test asserting the grandchild is gone after stop; `kill -9` the app, check `pgrep` |
| Linux | same, in CI |

Contract cases (spec §8 "ACP contract"): handshake, version mismatch, interleaved streaming, malformed line, request timeout, cancel mid-stream, permission allow/deny/timeout, stale permission answer, agent crash, queue saturation. Extend `fake_agent.mjs` scenarios rather than writing a second mock.

## Security / license review
- Fail-closed defaults implement SEC-01 for ACP. Document that agents executing tools inside their own runtime
  (e.g. Goose built-ins) bypass client approvals unless the agent asks; show this in UI (spec §9 row 3).
- No credential values in argv; env allowlist; stderr redacted before logging.
- No auto-download or execution of unknown binaries (spec §5.7). No new crates expected.

## Overlaps and existing work
- SEC-01 owns trust roots, redaction and the keychain; UI-01 owns the approval surface. This item owns the
  deny-by-default handler so UI-01 can land later without a dependency cycle.
- TRM-01 and warp-k7h9k (test suite kills shells) touch Windows job objects; reuse `ProcessTreeJob`, do not add a second wrapper.
- FND-01 should reference the upstream ACP gap found here instead of re-listing it.

## Decisions (recommended options accepted 2026-12-16)
- Agent dies with Synth Term (`stay_in_parent_job`, recommended) vs survives until PST-04 daemon exists.
- Env policy: allowlist (recommended) vs inherit-minus-denylist.
- Queue bound and stderr buffer size.

## References
- Consolidated spec §5.2, §8 (ACP contract row), §9 (subprocess leaks, approval boundary).
- Upstream: #16839 "Fall back to session/load when an ACP agent cannot session/resume", #16905, #16868 (missing on master).
- Agent Client Protocol: https://agentclientprotocol.com/ (verify method names at the pinned protocol version).
