# macOS auto-focus switch between Wakfu windows — current state & findings

## Context
- Goal: When turn detection reports a different Wakfu window as active, auto-focus that window (used for multi-client play).
- Platform: macOS overlay app (Tauri) + mac-platform backend.
- Current behavior: Auxiliary overlay shows focus highlight, logs “auto focus attempt,” but the target Wakfu window does not reliably come to foreground when switching between clients.

## Changes tried
1) **State tracking**
   - Added `last_focused` tracking in Tauri state to avoid redundant focus calls; later removed the skip to force focus attempts on turn events.
   - Logs now show: `auto focus attempt ... previous_focus=...` per `player_turn`.

2) **Event naming fix**
   - Fixed invalid event name `overlay.show` → `overlay_show` to prevent tauri event panic.

3) **macOS focus path changes**
   - mac platform focus flow already did:
     - AX tree inspection/logging
     - `activate_process(pid)` (AppKit activate with `NSApplicationActivateIgnoringOtherApps`)
     - `focus_via_accessibility` scanning AXWindows/AXAllWindows/system AX windows for the window id and calling AXRaise/focus flags.
   - Added `click_window_center` fallback:
     - Synthesized left-click at the stored window geometry center.
     - Uses `CGEventSource::new(CGEventSourceStateID::HIDSystemState)`.
     - Posts to both Session and HID taps.
     - Converts AX geometry (top-left origin) to Quartz coords using main display height: `CGPoint(x, screen_height - center_y)`.

4) **Overlay focus cue**
   - Aux overlay changes border/background when it gains focus; confirms auxiliary window receives focus.

## Logs observed
- `auto focus attempt for player turn (switch expected) handle=... previous_focus=...` logs appear on turn changes.
- AX dump shows the correct target window title/geometry.
- No warnings/errors from focus call after recent changes.
- Despite this, the active Wakfu window on screen does not switch.

## Hypotheses
- AX focus/raise may not work across multiple windows of the same app without targetting the specific NSWindow/AX element (currently using window_id); click may not hit due to inaccurate geometry.
- Geometry origin/size come from earlier enumeration; if stale or incorrect across monitors/spaces, clicks may miss the window.
- Missions likely related to Spaces assignment or required additional activate flags.

## Next steps (suggested)
1) **Log geometry + screen coords per focus attempt**
   - Log stored geometry, computed click point, and display bounds to confirm correctness.
2) **Enumerate windows at focus time**
   - Re-fetch window bounds from CoreGraphics (CGWindowList) before click/AX focus to reduce staleness.
3) **Try CGWindow API focus hint**
   - Use `kCGWindowListOptionOnScreenOnly | kCGWindowListOptionIncludingWindow` with `CGWindowListCreateDescriptionFromArray` to confirm z-order and test a raise via `NSApplication`/`AXRaise`.
4) **Spaces handling**
   - Check if windows are in different Spaces; may need to synthesize CMD+`~` or use `NSRunningApplication::activateWithOptions` with `NSApplicationActivateAllWindows` (already set) but may require `setFrontmost` via AppleScript as a last resort.
5) **Fallback keystroke**
   - After click, send Cmd+` (cycle windows in app) targeted at the process to ensure the correct window surfaces.

## Files touched
- `apps/desktop/src-tauri/src/main.rs`: focus loop + last_focused tracking + event naming fix.
- `crates/platform-mac/src/lib.rs`: mac focus flow and synthesized click helper.
- `apps/desktop/src/Overlay.svelte`: focus cue for auxiliary window.

## Repro/diagnostic steps
- Run with `RUST_LOG=debug,wakfocus_core=debug` and turn on auto focus.
- Observe logs: `auto focus attempt ... previous_focus=...`.
- Check if aux window highlights; confirm whether the frontmost window changes.
- Collect geometry logs (needs adding per next steps) to verify click landing spot.

## 2025-11-21 — iteration log
- Tried focusing aux overlay; even with `focus: true` it was unreliable, so reverted to main-first handoff before platform focus.
- Removed `last_focused` gating (no reliability gain), then restored it and keep it updated after successful focus to avoid redundant attempts.
- Added pre-focus refresh: `MacPlatform::focus_window` now re-enumerates CG windows before resolving pid/geometry to avoid stale handles.
- Added one retry on AX failure after a fresh enumeration when “AX window not found” occurs.
- Removed synthetic click (`click_window_center`) so focus no longer moves the mouse.
- Added title-based matching: cache window titles during enumeration; focus matching now prefers `AXWindowNumber`, then title, then geometry to disambiguate same-size windows.
- Removed unused aux-focus helper; both manual and auto focus share the platform focus path.
- Result: switching reliability improved; occasional AX visibility gaps remain but retries + title matching narrowed failures. Use `RUST_LOG=wakfocus_platform_mac=trace` to see `match_kind` (window_id/title/geometry) per attempt.
