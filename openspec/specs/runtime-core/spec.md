# runtime-core Specification

## Purpose
TBD - created by archiving change add-ocr-player-name-switch. Update Purpose after archive.
## Requirements
### Requirement: OCR player-name capture on focused window
The runtime MUST capture a calibrated player-name region on the focused Wakfu window every 300ms and run OCR to extract the current player name.

#### Scenario: Name capture on focused window
- **GIVEN** a player-name region is configured and the OCR feature is enabled
- **WHEN** the focused Wakfu window is sampled (every 300ms)
- **THEN** the runtime captures that region and runs OCR, producing a normalized text string with a confidence score.

### Requirement: Map OCR text to window switching
When OCR returns a name that matches another open Wakfu window’s title/character, the runtime MUST emit a turn event and switch focus to that window.

#### Scenario: OCR match triggers switch
- **GIVEN** two Wakfu windows, titled “A - WAKFU” and “B - WAKFU”
- **AND** the focused window is “B”
- **WHEN** OCR on the name region returns “A”
- **THEN** the runtime emits a PlayerTurn for window A and requests focus for window A.

#### Scenario: No switch on low confidence or no match
- **GIVEN** OCR returns empty/low confidence or no window matches
- **WHEN** processing OCR output
- **THEN** the runtime does not switch focus and continues normal detection.

### Requirement: Surface OCR telemetry
The runtime MUST surface the latest OCR text and confidence per sample to the UI/aux overlay for debugging.

#### Scenario: Expose OCR text
- **GIVEN** an OCR sample completes
- **WHEN** the runtime broadcasts snapshot data
- **THEN** it includes the latest OCR text and confidence so the aux overlay can display it.

