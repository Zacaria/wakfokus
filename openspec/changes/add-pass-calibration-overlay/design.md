# Design: In-App Region Calibrator

## Goals
- Let users visually drag/resize an overlay rectangle over the game area to fine-tune detection regions (starting with PASS).
- Show a live preview of the captured pixels inside the UI so users can confirm the correct target is in view.
- Persist calibrated values into config and expose them to the runtime without rebuilds.

## Approach
- Add a calibration mode in the Tauri frontend: clicking a “Calibrate detection region” button opens an overlay window with a draggable/resizable rectangle.
- The overlay window requests the current screen/game region from the backend; the rectangle’s x/y/w/h are edit-able (drag handles + numeric inputs).
- On move/resize, the overlay asks the backend to capture the specified rectangle from the active Wakfu window and displays the resulting thumbnail in the UI.
- When saved, the overlay writes the region into a config file (JSON) and emits an event so the runtime reloads the custom region (fall back to defaults if unset).

## Data flow
- Frontend: overlay controls (rectangle, inputs, save/cancel) + live preview pane showing the latest capture.
- Backend: new command `calibrate_capture` that accepts x/y/w/h, captures from the target window, and returns RGBA + autosaves when requested.
- Config: add `detection.pass_region` (x, y, width, height) optional. Runtime uses custom region if present; otherwise defaults stay unchanged.

## Notes
- Aim for a single-pass calibrator (PASS region first), but keep the JSON schema open for additional regions later.
- Keep overlay simple: one rectangle, one preview, save/cancel.
- Avoid permanent runtime changes unless custom region is saved.
