## 0. Baseline and evidence
- [x] 0.1 Record the current failing `cargo test --workspace` and `pnpm check` diagnostics without running heavyweight commands concurrently.
- [x] 0.2 Repair or explicitly quarantine pre-existing test compilation/type-check failures so the relevant baseline gates are green.
- [ ] 0.3 Capture release-mode idle/active CPU and memory measurements on the target Mac and define regression budgets from that evidence.
- [ ] 0.4 Preserve and separately account for the existing uncommitted macOS permission-symbol fix.

## 1. Verified focus coordination
- [ ] 1.1 Add focused tests for request serialization, automatic-request coalescing, correlation ids, and readback-derived `last_focused` state.
- [ ] 1.2 Introduce one `FocusCoordinator` used by automatic, manual, and next-window requests.
- [ ] 1.3 Implement macOS frontmost-process and focused-AX-window readback.
- [ ] 1.4 Remove the automatic `focus_main_window` handoff and prevent the auxiliary overlay from reclaiming focus after a request.
- [ ] 1.5 Keep retries bounded and remove/forbid synthetic click or window-cycle fallbacks.
- [ ] 1.6 Route the Windows implementation through the same result model and verify foreground HWND when available.
- [ ] 1.7 Manually validate single-client, two-client same-process, minimized-window, multi-monitor, and separate-Spaces cases on macOS; record confirmed/failed/inconclusive outcomes.

## 2. OpenDesign direction gate
- [x] 2.1 Run the bounded Local Codex brief in `opendesign-brief.md` and retain the OpenDesign project identity and editable sources.
- [x] 2.2 Produce three materially different directions across tray, Focus, Kikimeter, onboarding, Diagnostics, and icon states.
- [x] 2.3 Iterate directly with the user one material creative decision at a time; Direction D · Quiet Native was explicitly approved for the Kikimeter overlay.
- [x] 2.4 Record the explicitly accepted checkpoint and copy its DESIGN.md-style contract into the implementation context.
- [x] 2.5 Do not begin visual implementation until task 2.4 is complete.

## 3. Tray-first shell and Focus module
- [x] 3.1 Add configuration migration/default tests for module enablement, independent window state, and persisted Kikimeter position, opacity, scale, and click-through preference.
- [ ] 3.2 Add the tray/menu surface with global health, module status, open/settings/quit actions, and no surprise process exit when compact windows close.
- [ ] 3.3 Split the existing monolithic Svelte settings component into shell, Focus, onboarding, and Diagnostics components/stores.
- [ ] 3.4 Implement the compact Focus window from the accepted design contract.
- [ ] 3.5 Move OCR thresholds, calibration controls, capture previews, profiles, and raw logs into Advanced/Diagnostics.
- [ ] 3.6 Implement first-run Screen Recording, Accessibility, and log-discovery setup with explicit permission/error states.
- [ ] 3.7 Produce and bundle the accepted logo/icon family for tray, app, and notification sizes; verify packaged artifacts are not placeholders.
- [ ] 3.8 Verify keyboard operation, visible focus, contrast, reduced-motion behavior, and module-window persistence.
- [x] 3.9 Add profile-scoped timeline and PA/PM calibration targets, persistence, reset behavior, and runtime resolution while retaining the built-in boutique marker.
- [x] 3.10 Add a profile-scoped 200–2,000 ms scan interval while preserving one-worker OCR, one OCR scan per cycle, and no catch-up backlog.

## 4. Kikimeter direct-metric slice
- [x] 4.1 Add `crates/combat-meter` to the workspace with domain models and fixture-test helpers.
- [x] 4.2 Build sanitized golden fixtures for encounter lifecycle, direct damage, received damage, healing, shields, malformed lines, and partial encounters.
- [x] 4.3 Implement the minimal line parser and deterministic aggregator test-first.
- [x] 4.4 Implement local log discovery/manual selection and append-driven tailing with truncation/replacement/rotation tests.
- [x] 4.5 Add Tauri commands/events for module state, log-path health, encounter snapshots, pause, and reset.
- [x] 4.6 Implement the compact resizable Kikimeter overlay, dedicated move handle, opacity/scale controls, native click-through with tray/handle recovery, and metric/empty/partial/error/paused states from the accepted design contract.
- [x] 4.7 Validate live sanitized log playback against expected snapshots without retaining or transmitting raw log content.
- [x] 4.8 Add failing fixtures for explicit player KOs, complete-fight finalization, synonymous end-marker deduplication, partial encounters, and manual discard.
- [x] 4.9 Add a versioned, atomically written local character-history repository separate from general configuration and volatile encounter state.
- [x] 4.10 Persist complete per-character metric totals, completed-fight counts, suffered-KO counts, detected breed metadata, and manual class overrides.
- [x] 4.11 Add Tauri commands and payloads to list character history, set class overrides, reset one character's counters, delete one record, and keep mutations authoritative on failure.
- [x] 4.12 Add a dedicated Kikimeter settings tab with all former overlay-menu controls, current-fight pause/reset, log health, lifetime summaries, class selectors, and confirmed per-character Reset/Delete actions.
- [x] 4.13 Remove the overlay's three-dot configuration menu, add the accessible icon-only next-client action, fit six current-fight rows, and highlight the confirmed active owner through a lightweight event rather than full runtime snapshots.
- [x] 4.14 Make Kikimeter visible and the legacy Focus/debug overlay hidden for fresh configurations; add a bounded migration for only the recognizable legacy default visibility pair.
- [x] 4.15 Add frontend and backend regression coverage for six-row rendering, active-owner matching, settings-tab behavior, visibility migration, local-only persistence, and reset/delete isolation.
- [x] 4.16 Deduplicate timestamped combat events mirrored into the shared log by multiple local clients within a bounded window, with regressions preserving distinct repeated hits.
- [x] 4.17 Harden durable history against paused encounters, stale post-delete snapshots, unsupported future versions, and per-log full-history fan-out; keep next-client focus on Wakfu.
- [x] 4.18 Preserve complete encounters parsed before an oversized unread-log suffix while marking only the interrupted current encounter partial.
- [x] 4.19 Produce and visually review three scalable character-statistics directions; record explicit acceptance of the roster-and-canvas direction.
- [x] 4.20 Move durable character records, class controls, and history actions from Kikimeter configuration into a searchable Statistics tab.
- [x] 4.21 Add bounded six-character grouped metric comparisons with independently toggleable data series, cumulative values, and derived per-complete-fight values.
- [x] 4.22 Open the main settings window at a graph-readable resizable size and visually validate its normal and minimum-size layouts in the installed application.
- [x] 4.23 Conservatively attribute explicit target KO and out-of-combat markers to matching recent direct-player damage, persist elimination totals, and cover ambiguous and multi-target cases.
- [x] 4.24 Generate and integrate a coherent original icon set for fights, eliminations, suffered KOs, and reset; verify icon-only count metadata at normal and minimum window sizes.
- [x] 4.25 Exclude conservatively identified self-inflicted damage from both dealt and received totals.
- [x] 4.26 Keep direct-player identity current when Wakfu reuses a client window, while preserving the Enutrof owner through every short Phorreur title variant; verify the owner row stays highlighted live.
- [x] 4.27 Replace the single-metric overlay with the approved compact two-by-two ratio grid, showing all four exact values with their established icons and colors, scaling each metric to its own encounter leader, and retaining move and next-client controls.
- [x] 4.28 Detect numbered sibling Wakfu logs from concurrent clients, switch only while waiting or after an encounter ends, and recover a partial fight when the selected client missed its creation marker.
- [x] 4.29 Keep the completed encounter visible through idle time and idle source rotation, replacing it only when the next encounter starts or the user explicitly resets it.
- [x] 4.30 Migrate the atomic local history file to retain at most 50 stable, timestamped complete or explicitly ended partial encounter snapshots without adding partial values to lifetime totals.
- [x] 4.31 Add overlay single-chevron browsing with `LIVE`, archive position/time, partial labeling, per-fight independent metric scales, no historical active-row highlight, and one-time live return when a new fight starts.
- [x] 4.32 Replace the next-client double-chevron with an accessible overlapping-windows cycle icon that cannot be confused with fight chronology.
- [x] 4.33 Add separate Character/Fight Statistics views with a chronological fight list, complete two-by-two selected-fight detail, and confirmed detail-history clearing that preserves aggregates and current state.
- [x] 4.34 Cover version-1 migration, 50-entry eviction, partial archival boundaries, clear-history isolation, navigation boundaries, and live-return behavior with backend and frontend regressions.
- [x] 4.35 Bound failed-persistence retry state to 50 completed snapshots and 256 recently observed identities, with a sticky visible data-loss error on eviction.
- [x] 4.36 Keep recovered live encounters visibly marked partial independently from their active runtime status.

## 5. Full Kikimeter parity release gate
- [ ] 5.1 Inventory every observable Amaliassistant Kikimeter behavior into a parity matrix, including metrics, encounter lifecycle, summon patterns, player ordering, XP/progress, loot tracking, class/breed metadata, display normalization, and supported configuration.
- [ ] 5.2 Convert each supported behavior and edge case into a sanitized failing fixture or a documented manual UI check before porting it.
- [ ] 5.3 Add entity ownership/lifecycle modeling and multi-pattern summon attribution without changing direct-player metric semantics.
- [ ] 5.4 Implement XP/progress, loot tracking, ordering, metadata, normalization, and configuration behavior through UI-independent Rust models where practical.
- [ ] 5.5 Surface parity behavior in the compact UI without increasing default information density; use drill-down or secondary module views for non-core data.
- [ ] 5.6 Replay the complete direct + parity fixture suite and resolve every parity-matrix row as matched, intentionally improved with approval, or blocked by explicit evidence.
- [ ] 5.7 Do not ship or describe Kikimeter as available until the accepted parity matrix passes.

## 6. Hardening and release validation
- [x] 6.1 Run Rust tests/checks, Svelte checks, frontend build, and Tauri release build serially.
- [ ] 6.2 Verify resource budgets in tray-only, Focus-active, Kikimeter-active, and both-active states.
- [x] 6.3 Perform the Design Steward rendered review against the accepted OpenDesign contract and separate design defects from technical defects.
- [ ] 6.4 Validate macOS permissions and a real clean install; validate Windows build and focus/log paths when a Windows environment is available.
- [ ] 6.5 Update README, privacy behavior, setup instructions, and release notes.
- [x] 6.6 Run `openspec validate revitalize-wakfocus-companion --strict` and resolve every error before implementation approval.
- [x] 6.7 Run guarded 200 ms active-combat and post-fight idle probes before accepting the lower cadence.
- [ ] 6.8 Re-run guarded active-combat and post-fight idle probes with Kikimeter visible by default and six populated rows; verify the lightweight active-row update does not reintroduce runtime-snapshot fan-out.
- [ ] 6.9 Install the redesigned candidate locally, read back visibility/history state, and perform a user-observed six-row, next-client, active-highlight, completed-fight, and KO validation.
