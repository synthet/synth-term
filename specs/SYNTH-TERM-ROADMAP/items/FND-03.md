---
id: FND-03
title: Honest capability-driven UI; eliminate unavailable actions and silent cloud fallback
priority: P0
score: 10
effort: M
depends_on: [FND-01, FND-02]
milestone: M1
status: proposed
baseline: master 0e6fd3ac (2026-11-27)
---

# [FND-03] Honest capability-driven UI; eliminate unavailable actions and silent cloud fallback

## Problem
Consolidated spec §5.4 asks for centralized `is_supported` / `is_configured` / `can_execute` checks.
They would apply to menus, the command palette, shortcuts, onboarding, the toolbar, status indicators
and settings. Unimplemented features would be hidden, and temporarily unavailable ones shown disabled
with a reason. Today each surface calls one of several boolean predicates on its own. So the 2026-11-26
UI audit found dead commands, sharing entries with no server, and BYOK copy that promises inference
OSS can't do. Most per-surface fixes are already ticketed (epic warp-8jj9z). What is missing is the
shared model those fixes would plug into, so that new surfaces can't regress.

## Current state (master 0e6fd3ac)
| Status | What | Where |
|---|---|---|
| Exists | Channel predicates: `warp_cloud_enabled`, `cloud_agents_enabled`, `oz_enabled`, `warp_hosted_ai_enabled`, `show_autoupdate_menu_items`, `self_hosted_remote_control_enabled`, `is_telemetry_available`, `is_crash_reporting_available` | `crates/warp_core/src/channel/state.rs` `impl ChannelState` |
| Exists | Commercial predicates `Channel::offers_warp_hosted_ai`, `Channel::shows_warp_inc_links`; app wrapper `warp_inc_links_enabled` | `crates/warp_core/src/channel/mod.rs`; `app/src/util/links.rs` |
| Exists | Subtractive flag lists `CLOUD_AGENT_FEATURES`, `OSS_CONTROL_PLANE_FEATURES`, `WARP_HOSTED_AI_FEATURES` | `crates/warp_core/src/channel/state.rs` `filter_unsupported_features_for` |
| Exists | Page-level hide `SettingsSection::is_hidden_in_local_only_build`; binding gating `with_enabled` | `app/src/settings_view/mod.rs`; `crates/warpui_core/src/keymap.rs` |
| Exists | App-state checks scattered per feature: `AISettings::is_any_ai_enabled`, `AISettings::is_active_ai_offered` | `app/src/settings/ai.rs` |
| Missing | (planned, not on master) `can_create_shared_sessions()` (warp-qbc4j, T-4), `AISettings::is_builtin_agent_available` (warp-pito4, T-5), OSS exposure test (warp-gmong, T-9), settings IA spec with a supported/configured/can-execute model (warp-j6opu, T-10) | `specs/LOCAL-FIRST-CLEANUP/tasks.md` |
| Missing | One capability enum with a tri-state result and a user-facing reason | — |
| Conflict | `script/windows/bundle.ps1` builds the OSS TUI with the `voice_input` Cargo feature, while `Voice` is unavailable without Warp-hosted AI; the `Voice` capability must hide it there too | `script/windows/bundle.ps1` (TUI `$FEATURES`) |
| Conflict | A silent fallback: `fetch_channel_versions` falls back from the server to GCP JSON storage when the server fails | `app/src/autoupdate/channel_versions.rs` |

## Proposed change
A two-layer registry. The layers are split because `warp_core` can't see app state.

1. **`warp_core` layer: `is_supported`.** Add `crates/warp_core/src/capabilities.rs` (new) with
   `pub enum Capability`. Variants cover the audited surfaces: `WarpDrive`, `TeamWorkflows`,
   `SessionSharing`, `BuiltinAgent`, `CloudAgents`, `HostedActiveAi`, `Voice`, `Autoupdate`,
   `Changelog`, `WarpIncLinks`, `Telemetry`, `CrashReporting`. AGT-02 adds a variant for its `NativeLocalAgents` flag when that flag exists. Add
   `pub fn is_supported(cap) -> bool` and a pure `is_supported_for(cap, channel, &ChannelConfig)`
   for tests. It **only wraps** the existing `ChannelState` / `Channel` predicates; no predicate is
   moved or rewritten, so upstream merges stay small.
2. **App layer: `is_configured` / `can_execute`.** Add `app/src/capabilities.rs` (new) with
   `CapabilityState { Unsupported, Unconfigured { reason }, Unavailable { reason }, Ready }` and
   `fn capability_state(cap, &AppContext) -> CapabilityState`. It combines `is_supported` with app
   state: the configured server root, the remote-control URL, provider keys from `ApiKeyManager`, an
   installed ACP agent, and offline mode from FND-02's `ServiceMode`. `can_execute` is
   `matches!(state, Ready)`. warp-qbc4j's `can_create_shared_sessions` and warp-pito4's
   `is_builtin_agent_available` become thin calls into this, so each check lives in one place.
3. **Adapters.** These are small helpers, so call sites change by one expression:
   - `enabled_if(cap)` returns an `EnabledPredicate` for `EditableBinding::with_enabled`.
   - `hidden_unless_supported(cap)` serves `is_hidden_in_local_only_build` and the
     palette/slash-command registration.
   - `disabled_reason(cap)` serves settings widgets.
   Mark each deviation `// Synth Warp is local-first:`.
4. **No silent fallback.** On OSS, skip the JSON-storage fallback in `fetch_channel_versions` (FND-02
   already stops the caller). Add a rule in `cloud-surface-audit.md`: a failed configured endpoint
   surfaces an error and never falls back to another provider or Warp.
5. **Regression.** Extend warp-gmong's `oss_exposure` test rather than writing a second one: build
   the denylist from `Capability` variants that are `Unsupported` under the OSS channel.

## Scope / non-goals
- Per-surface gating of Drive, sharing, updater, toolbar and workflows is covered by warp-8jj9z and
  not re-planned here.
- Branding strings belong to SYNTH-TERM T-8/T-9/T-11.
- No deletion of upstream views (gate, don't delete).

## Acceptance criteria
- **FND-03/AC-1**: The `warp_core` capability layer shall answer `is_supported` for every
  `Capability` variant using only existing `ChannelState` and `Channel` predicates.
- **FND-03/AC-2**: When `is_supported_for` is evaluated for `Channel::Oss` with the shipped config, it
  shall return false for `WarpDrive`, `CloudAgents`, `HostedActiveAi`, `Voice`, `Autoupdate` and
  `WarpIncLinks`.
- **FND-03/AC-3**: If a capability is supported but not configured or temporarily unavailable, then
  its settings entry shall render disabled with a one-line reason.
- **FND-03/AC-4**: While a capability is `Unsupported`, the OSS build shall show no enabled command,
  menu item, shortcut, slash command, toolbar chip or setting for it.
- **FND-03/AC-5**: If a configured backend or endpoint fails, then the app shall not fall back to Warp
  storage, a Warp server or another provider.
- **FND-03/AC-6**: When the OSS exposure test runs, it shall fail if any binding or settings section
  of an `Unsupported` capability is visible.

## Test plan
| Platform | How |
|---|---|
| Windows 11 | `cargo nextest run -p warp_core -E 'test(capabilit)'`; `cargo nextest run -p warp -E 'test(oss_exposure) or test(capabilit)'` on tridentx; manual walk of the palette and shortcuts panel |
| macOS | Same nextest; app menu bar (`app/src/app_menus.rs`) walk with no server root and no remote-control URL |
| Linux | Same nextest |

## Security / license review
A capability state is not a permission. `Ready` never authorizes an agent action (SEC-01 owns that).
Reason strings must not include URLs with tokens.

## Overlaps and existing work
- Epic warp-8jj9z: warp-zh416 (T-1), warp-3st0e (T-3), warp-qbc4j (T-4), warp-pito4 (T-5),
  warp-d5ncl (T-6), warp-i06tj (T-7), warp-fomua (T-8), warp-gmong (T-9), warp-j6opu (T-10). FND-03
  adds the registry; those tickets keep their surfaces and call into it once it lands. They don't
  have to wait for it.
- `docs/architecture/cloud-surface-audit.md` (four gating mechanisms) gets a fifth row: the registry.

## Decisions (recommended options accepted 2026-12-16)
- Land the registry before or after warp-qbc4j/warp-pito4? Recommendation: in parallel, then a
  follow-up PR re-points their helpers. Alternative: block them on FND-03.1, which delays M1 fixes.

## References
- Consolidated spec §5.4, §8 (UI capability matrix); `specs/SYNTH-TERM-ROADMAP/spec.md` SPEC/AC-3.
- `docs/reports/synth-term-ui-audit-2026-11-26.md`.
- `.claude/skills/gui-settings-ui` (page/widget gating rules).
