## 1. Log-based turn following
- [x] 1.1 Track fighter joins and deduplicated turn starts across the log family.
- [x] 1.2 Follow all related log files across rotations and recover unfinished fights without focusing.
- [x] 1.3 Match turns to windows, focus once per turn when enabled, and report errors and signal state.
- [x] 1.4 Generate external logging configuration without modifying the game installation.
- [x] 1.5 Remove OCR, calibration and capture-based turn detection.

## 2. Validation
- [x] 2.1 Run the requested Rust and macOS checks.
- [ ] 2.2 Manual: run with two Wakfu windows and confirm one switch per matching turn, including after rotation.
