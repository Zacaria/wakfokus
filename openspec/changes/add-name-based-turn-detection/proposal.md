## Why
PASS-based turn detection still misses or misroutes focus when several Wakfu windows are open. Without knowing which character is actually active, the runtime may focus the wrong client or do nothing.

## What Changes
- Capture the player-name label above the PASS button (via OCR) during detection and use it to identify whose turn is active.
- Switch focus to the window whose title/character matches the recognized name when it differs from the sampling window.
- Extend the calibration overlay to configure the player-name capture zone alongside the PASS region and persist it in config.

## Impact
- Runtime detection and focus selection logic; adds OCR plus string-matching heuristics.
- Config schema and calibration UI/backend APIs to store a second capture region.
- Risk: OCR accuracy and performance; need confidence/normalization and fallbacks to avoid wrong switches.
