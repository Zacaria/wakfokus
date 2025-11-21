## 1. Detection and config plumbing
- [ ] 1.1 Add a `player_name_region` capture box to detection config (core + frontend types) with sane defaults and back-compat with existing configs.
- [ ] 1.2 Extend calibration overlay/backend commands to edit, preview, save, and reset both PASS and player-name regions without regressions.

## 2. Name recognition and window switching
- [ ] 2.1 Add an OCR pipeline on the player-name region during PASS detection with confidence/normalization safeguards.
- [ ] 2.2 Map OCR output to open window titles and emit PlayerTurn for the matched window, falling back safely when no match is found.

## 3. Validation
- [ ] 3.1 Add tests for config roundtrip, normalization/matching heuristics, and guardrails around low-confidence OCR results.
- [ ] 3.2 Manual: calibrate player-name region, run with multiple Wakfu windows, and verify focus switches to the window whose title matches the detected name.
