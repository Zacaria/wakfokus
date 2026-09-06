# Design: WakFocus modular companion

## Context
WakFocus is a Rust/Tauri/Svelte desktop utility that detects whose turn it is in multi-client Wakfu sessions and can focus the correct game window. The current macOS implementation refreshes CoreGraphics metadata, activates the Wakfu process, manipulates accessibility windows, and—on automatic events—first focuses the WakFocus main window. Manual focus uses another path and then focuses the auxiliary overlay. This handoff is observable and makes a successful return value weaker than the actual user outcome.

The current 500×620 frameless shell exposes four tabs and many calibration/debug controls. The packaged icon is a transparent 1×1 PNG. A detailed legacy crosshair/gear image and a Kikimeter gauge exist as references, but neither should be adopted as the umbrella mark unchanged.

Amaliassistant's Kikimeter is a Windows-only .NET 8/WPF module. Its parser and watcher are coupled to UI events and have no automated test suite. The behavior is valuable; the implementation is not directly portable.

## Goals
- Make automatic and manual client switching share one trustworthy, verified focus path.
- Keep normal play interactions compact and tray-first while preserving advanced diagnostics.
- Establish a coherent WakFocus identity and reusable small-scale icon family.
- Introduce a local, cross-platform combat meter in incremental, testable slices.
- Keep idle and active resource use bounded and observable.
- Preserve existing user configuration unless a documented migration is required.

## Non-Goals
- Rebranding WakFocus or merging the Amaliassistant application wholesale.
- Reusing WPF views or running a .NET sidecar.
- General Wakfu log analytics, cloud accounts, remote storage, social features, or telemetry.
- Amaliassistant features outside its Kikimeter module or behavior that cannot be evidenced from source, fixtures, or a runnable reference build.
- Replacing the existing turn-detection algorithm as part of the focus-coordination work.
- Implementing visual direction before a user-accepted OpenDesign checkpoint.

## Decision 1: A single focus coordinator owns all focus requests
The Tauri backend will route manual focus, next-window focus, and detected-turn focus through a `FocusCoordinator`. The coordinator serializes requests so overlapping detection events cannot race. A newer automatic request may supersede a queued automatic request, but an in-flight native focus operation is allowed to finish within its short deadline.

A focus request contains the target window, reason, timestamp, and correlation id. The result distinguishes:
- `Confirmed`: the target process is frontmost and the target accessibility window is focused;
- `ProcessConfirmed`: the target process is frontmost but the exact window cannot be verified on that platform;
- `Failed`: native calls or readback show another target;
- `PermissionRequired`: the required operating-system permission is missing.

`last_focused` becomes a readback-derived optimization, never proof that focus still belongs to a window.

### macOS sequence
1. Refresh CoreGraphics metadata and resolve the target PID/title/geometry.
2. Resolve the target AX window, preferring stable window id, then exact normalized title, then geometry only as a diagnostic fallback.
3. Set the application's focused-window attribute and the window's focused/main attributes where supported.
4. Perform `AXRaise` on the target window.
5. Activate the target `NSRunningApplication` without focusing a WakFocus window first.
6. Read back `NSWorkspace.frontmostApplication` and the application's focused AX window.
7. Retry once after a short bounded delay only when readback is inconclusive or AX exposure is transient.

The implementation MUST NOT synthesize mouse clicks or window-cycle keystrokes. The auxiliary overlay MUST NOT reclaim keyboard focus after a request.

### Windows sequence
Keep the existing restore/foreground path initially, but route it through the same coordinator and verify the foreground HWND when available. Cross-platform results use the same status model.

### Why not keep the handoff
Focusing WakFocus first is an implementation workaround, not product behavior. It adds visible churn, can reveal a hidden settings window, and does not verify that the intended Wakfu window won the final race.

## Decision 2: Tray-first modular shell
WakFocus remains the umbrella product. The desktop process owns three user-facing surfaces:
- a tray/menu popover for global status and module entry points;
- a compact Focus window for detected clients, current turn, and switch health;
- a compact, resizable Kikimeter window for encounter metrics.

Advanced settings and diagnostics use a separate window/surface. OCR thresholds, calibration geometry, raw logs, capture previews, and resource telemetry do not appear in the normal play flow.

The Focus and Kikimeter windows remember position and size independently. Closing a module window hides it while the tray process remains active; Quit is explicit. Always-on-top is independently configurable for each compact window.

Until the planned compact Focus module replaces it, the existing Focus overlay is treated as a diagnostics surface and is hidden by default. Kikimeter is the default visible play overlay. Its compact header keeps the drag handle, removes metric selectors and the three-dot configuration menu, and places one icon-only next-client action on the right. The next-client action uses an overlapping-windows-and-cycle-arrow glyph rather than chronological chevrons, uses the same backend path as the existing Focus overlay's `Next` action, has an accessible label and tooltip, and must not steal focus from Wakfu beyond the requested client switch.

Kikimeter also persists overlay opacity, scale, and click-through preference. A small dedicated move handle remains pointer-active while the rest of the overlay passes pointer input through to Wakfu. Implement this as selective native hit testing where the platform supports it; if a platform only supports whole-window click-through, use a tiny coordinated handle/controller window rather than pretending CSS `pointer-events` provides OS-level pass-through. The tray always exposes a recovery action that disables click-through. Moving or recovering the overlay MUST NOT show the settings window or reclaim keyboard focus from Wakfu.

## Decision 3: OpenDesign is the visual decision gate
A bounded OpenDesign Local Codex pass will produce three materially different directions applied to the same surfaces and states. The pass is exploratory and may not modify runtime source, publish, deploy, use paid cloud generation, or declare a winner.

The user must explicitly accept one checkpoint before visual implementation. The accepted checkpoint must provide:
- hierarchy and intended attention order;
- typography, palette, spacing, shape, controls, and motion posture;
- tray, Focus, Kikimeter, onboarding, and Diagnostics views;
- loading, empty, permission/error, success, selected, disabled, and paused states;
- keyboard/focus and contrast expectations;
- editable workbench/source artifacts;
- logo/app-icon behavior at 16, 32, and 128 px;
- explicit do/don't guidance.

The visual system must avoid weapon-crosshair imagery, direct imitation of Ankama/Wakfu assets, gradients, glassmorphism, excessive glow, dashboard card grids, terminal styling, and gamer-RGB decoration. The legacy mark may inform the concept of alignment only. The green gauge may identify the Kikimeter module but not the whole product.

## Decision 4: Port Kikimeter behavior into a pure Rust domain crate
Add `crates/combat-meter` as a UI- and platform-independent crate. It owns:
- normalized combat events;
- encounter lifecycle;
- player/entity metric aggregation;
- deterministic snapshot generation;
- parser state needed to attribute direct actions;
- fixture-driven tests.

It does not own filesystem watching, Tauri events, or rendering. The runtime integration owns log discovery/tailing and sends complete lines to the parser. The Tauri adapter converts snapshots to frontend payloads.

### Internal foundation slice
The first implementation slice covers:
- encounter start/end/reset;
- direct-player damage dealt;
- damage received;
- healing performed;
- shields/armor granted;
- ranked player snapshots and totals;
- explicit partial-encounter state when monitoring begins mid-fight.

This is an internal sequencing boundary, not the first-release scope. Summon ownership/attribution, player ordering, XP/progress, loot tracking, class/breed metadata, display normalization, and supported Kikimeter configuration follow as fixture-backed parity slices. The first WakFocus release that advertises Kikimeter is blocked until the accepted parity matrix passes.

### Behavioral source of truth
Amaliassistant is a behavioral reference, not a dependency. Representative non-sensitive log sequences will be copied into sanitized fixtures with expected snapshots. Any ambiguity between comments, UI behavior, and parser code is recorded rather than silently reproduced.

## Decision 5: Event-driven local log ingestion
The log watcher tails appended bytes and emits complete UTF-8 lines. It detects truncation, replacement, and rotation using file identity and length, then resumes without duplicating already-emitted lines. The selected path can be discovered for Steam/Ankama installations or chosen manually.

No log content or derived combat data is sent over the network. Diagnostics may expose local counters and redacted parser errors; raw lines are not retained unless the user explicitly enables a bounded local debug capture.

## Decision 6: Progressive configuration migration
Existing configuration remains valid. New defaults:
- Focus module enabled if existing monitoring was enabled;
- Kikimeter enabled and visible as the primary play overlay, including a local recovery state when no readable log can be discovered;
- the existing Focus/debug overlay hidden unless explicitly enabled;
- always-on-top off for Focus and on only if the user enables it for Kikimeter;
- diagnostics collapsed.

Config parsing uses serde defaults. A one-time migration may change only the recognizable legacy default pair (Focus overlay visible and Kikimeter hidden); explicit non-default visibility choices are preserved. The active local installation is migrated to the new default during candidate installation and read back before validation.

## Decision 7: Baseline and resource gates
Before feature work, repair or explicitly quarantine current failing Rust test compilation and Svelte type checks. Heavy local build commands run serially.

Resource acceptance is measured on a release build:
- tray-only idle mode does not continuously poll combat logs;
- log parsing is append-driven;
- Focus capture/OCR follows existing enablement and cadence controls;
- queues are bounded and coalesce stale UI snapshots;
- the UI exposes diagnostic counters for dropped/coalesced updates and focus failures.

Exact CPU/memory thresholds are captured on the target Mac during the baseline milestone rather than invented in this proposal.

## Decision 8: Separate live encounters, bounded fight details, and durable character totals
The compact overlay defaults to the current fight but can browse the same bounded encounter-detail archive exposed in Statistics. Durable character totals remain in the Statistics tab so cumulative data does not make encounter values ambiguous.

The combat-meter core emits a finalizable encounter when it observes the first supported end boundary. Multiple synonymous end lines for the same encounter finalize it once. Complete fights update lifetime character totals. A partial fight with non-empty player detail may enter the encounter archive only when a supported end boundary is observed; world-leave termination, manually discarded encounters, and duplicate end markers do not create archive entries or alter lifetime totals.

The local history file retains at most 50 finalized encounter snapshots in chronological order. Each entry has a stable local id, completion timestamp, partial flag, and complete direct-player metric rows. Appending entry 51 atomically evicts only the oldest detail entry; lifetime aggregates remain unchanged. The version-1 character-only file migrates without losing totals. If loading or writing that file is unavailable, runtime retry state is separately bounded to the newest 50 completed snapshots and 256 least-recently-observed character identities; eviction sets a sticky visible data-loss error instead of allowing memory growth to continue silently.

For every direct player present in a finalized encounter, local history stores:
- cumulative damage dealt, damage received, healing, and shields;
- completed fight count;
- suffered-KO count parsed only from explicit `[Information (combat)] <character> est KO !` events;
- the detected class/breed and an optional manual class override.

History is keyed by a canonicalized character name while retaining the latest display spelling. Player ids are supporting metadata, not the sole identity, because they are not guaranteed on every supported log line. The history repository uses a separate versioned local file and atomic replacement so high-frequency parser state does not rewrite general application configuration. No history or log content is transmitted.

The Statistics tab has separate character and fight views. It lists every known character, not only the six rows currently visible in the overlay, and lists the newest 50 encounter snapshots with complete two-by-two per-player metric detail. A manual class choice overrides detected breed metadata until changed. Reset zeroes that character's cumulative metrics, fight count, and KO count while preserving identity and class choice. Delete removes the aggregate character record and class override; neither operation rewrites immutable encounter snapshots. Future log evidence may detect and create the character again.

The overlay uses single left/right chevrons only for chronological fight navigation. The current live snapshot is a distinct `LIVE` position; archived positions show their index, completion time, and partial state. A monotonic in-memory encounter generation increments at every full or recovered encounter start, so even an active-to-active replacement automatically returns the overlay to `LIVE` exactly once while subsequent updates do not prevent deliberate history browsing. Historical snapshots never show a live active-turn highlight. Current-fight Reset changes only volatile encounter state. A separate confirmed Statistics action clears only the bounded detail archive; character reset/delete actions continue to affect only aggregates and never rewrite immutable fight snapshots.

The overlay renders at most six ranked current-fight rows. A lightweight active-character update from the Focus runtime highlights the matching direct-player row without sending full runtime snapshots to the Kikimeter webview. Summon names resolve through the stable owning-player identity; unmatched or enemy turns clear the highlight rather than guessing.

## Milestone order
1. Baseline stabilization and measurement.
2. Verified focus-coordination spike and macOS two-client validation.
3. OpenDesign exploration, direct user iteration, and accepted design contract.
4. Tray shell, compact Focus window, onboarding, and production icon set.
5. Rust Kikimeter foundation plus direct-metric compact overlay.
6. Full Kikimeter parity: summon attribution, XP/progress, loot, ordering, metadata, normalization, and supported configuration.
7. Cross-platform hardening, accessibility, packaging, and clean-install validation.

Each milestone is independently reviewable. Feature milestones do not proceed past their gate on technical failure; visual implementation does not begin before the accepted OpenDesign checkpoint.

## Risks and mitigations
- **macOS Spaces/AX inconsistency:** verify frontmost process and focused window, log correlation ids, bound retries, and keep failure visible.
- **Window identity drift:** prefer window id/title and treat geometry only as a fallback signal.
- **Parser parity without tests:** build sanitized golden fixtures before porting behavior.
- **Log format changes/localization:** keep parsing rules isolated and report unrecognized categories without storing raw logs by default.
- **UI scope creep:** enforce tray + two compact modules + one advanced surface; defer unrelated Amaliassistant features.
- **Brand/IP confusion:** use original geometry and language; do not copy Wakfu or Ankama visual assets.
- **Resource regression:** establish release-mode measurements and bounded queues before adding always-on watchers.

## Open questions deferred to evidence
- Which OpenDesign direction the user accepts.
- Whether exact AX-window confirmation is reliable across all supported macOS versions and Spaces layouts.
- The final automatic Steam/Ankama log paths on macOS and Windows.
- Which ambiguous or undocumented Kikimeter behaviors require an explicit parity decision when source evidence and sanitized fixtures do not establish one answer.
