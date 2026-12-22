## 1. Log-based turn following
- [x] 1.1 Track fighter joins and deduplicated turn starts across the log family.
- [x] 1.2 Follow all related log files across rotations and recover unfinished fights without focusing.
- [x] 1.3 Match turns to windows, focus once per turn when enabled, and report errors and signal state.
- [x] 1.4 Generate external logging configuration without modifying the game installation.

## 2. OCR fallback
- [x] 2.1 Store the method (Journal by default) and read existing calibrations and profiles.
- [x] 2.2 Run only the selected method; send both through the same window matching and focus.
- [x] 2.3 Never capture the screen nor ask for Screen Recording with Journal.
- [x] 2.4 Show the OCR settings, profiles and calibrator only with OCR.

## 3. Validation
- [x] 3.1 Run the requested Rust, frontend and macOS checks.
- [ ] 3.2 Manual: run with two Wakfu windows and confirm one switch per matching turn, including after rotation.
- [ ] 3.3 Manual: same check with the OCR method.
