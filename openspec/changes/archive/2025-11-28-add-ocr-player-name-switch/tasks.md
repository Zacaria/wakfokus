## 1. Calibration and config
- [x] 1.1 Add a `player_name_region` to detection config (per profile) with calibration UI support alongside PASS.
- [x] 1.2 Persist name-region values and expose an OCR enable toggle; surface in initial state.

## 2. OCR capture and mapping
- [x] 2.1 Capture the name region on each Wakfu window with a configurable interval (default 100ms); run `ocrs` OCR with normalization and basic debouncing.
- [x] 2.2 Map recognized text to open Wakfu window titles/character names using the debounced value; emit PlayerTurn/focus switch when matched; keep last-seen names per window.

## 3. UI/overlay
- [x] 3.1 Show latest debounced OCR text in the aux overlay; keep layout minimal; add toggle in main UI.
- [x] 3.2 Add logging for the OCR path and confirmation counter; perform manual verification with a multi-window scenario.
