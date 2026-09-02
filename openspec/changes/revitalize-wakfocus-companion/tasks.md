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

## 4. Kikimeter direct-metric slice
- [x] 4.1 Add `crates/combat-meter` to the workspace with domain models and fixture-test helpers.
- [x] 4.2 Build sanitized golden fixtures for encounter lifecycle, direct damage, received damage, healing, shields, malformed lines, and partial encounters.
- [x] 4.3 Implement the minimal line parser and deterministic aggregator test-first.
- [x] 4.4 Implement local log discovery/manual selection and append-driven tailing with truncation/replacement/rotation tests.
- [x] 4.5 Add Tauri commands/events for module state, log-path health, encounter snapshots, pause, and reset.
- [x] 4.6 Implement the compact resizable Kikimeter overlay, dedicated move handle, opacity/scale controls, native click-through with tray/handle recovery, and metric/empty/partial/error/paused states from the accepted design contract.
- [x] 4.7 Validate live sanitized log playback against expected snapshots without retaining or transmitting raw log content.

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
