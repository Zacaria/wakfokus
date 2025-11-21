## 1. Overlay UI
- [x] 1.1 Add a “Calibrate detection region” entry in the main UI that opens a dedicated calibration overlay window.
- [x] 1.2 Implement draggable/resizable rectangle controls and numeric inputs; show live preview of the selected region.

## 2. Backend support
- [x] 2.1 Add Tauri commands to capture an arbitrary region from the active Wakfu window, and to save/load custom region values from config.
- [x] 2.2 Emit updated region values to the UI and reapply them in the runtime (with safe defaults when unset).

## 3. Config & persistence
- [x] 3.1 Extend config JSON with optional `detection.pass_region` (x, y, width, height); add migration/default handling.
- [x] 3.2 Provide export/log of chosen region values so users can copy/share.

## 4. Validation
- [ ] 4.1 Manual run-through: open calibrator, move/resize box, verify preview matches target, save, restart app and confirm region persists.
- [x] 4.2 Include minimal tests for config load/save of custom region.
