## 1. Calibration and config
- [ ] 1.1 Add a `player_name_region` to detection config (per profile) with calibration UI support alongside PASS.
- [ ] 1.2 Persist name-region values and expose an OCR enable toggle; surface in initial state.

## 2. OCR capture and mapping
- [ ] 2.1 Capture the name region on each Wakfu window every 300ms (risk: stale names on laggy windows); run `ocrs` OCR with normalization/filters and confidence gating.
- [ ] 2.2 Map recognized text to open Wakfu window titles/character names; emit PlayerTurn/EndTurn or focus switch when matched; log similarity/confidence. If windows redraw late, keep last-seen names and detect changes that correspond to another window.

## 3. UI/overlay
- [ ] 3.1 Show latest OCR text in the aux overlay; keep layout minimal; add toggle in main UI.
- [ ] 3.2 Add tests/logging for OCR path; manual verification with multi-window scenario.
