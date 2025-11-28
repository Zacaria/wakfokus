# ui-shell Specification

## Purpose
TBD - created by archiving change add-ocr-player-name-switch. Update Purpose after archive.
## Requirements
### Requirement: Calibrate player-name region
The UI MUST let users calibrate and save a player-name capture region (per profile) alongside the PASS region.

#### Scenario: Name region calibration
- **GIVEN** the calibration overlay is open
- **WHEN** the user selects the player-name target
- **THEN** a draggable/resizable box appears for that region and saves to the active profile when confirmed.

### Requirement: OCR toggle and display
The UI MUST allow enabling/disabling OCR name detection and show the latest OCR text in the aux overlay.

#### Scenario: Toggle OCR
- **GIVEN** OCR detection is disabled
- **WHEN** the user enables it in the main UI
- **THEN** the runtime begins sampling the name region every 300ms; disabling stops OCR sampling.

#### Scenario: Show latest OCR text
- **GIVEN** OCR has run
- **WHEN** the aux overlay updates
- **THEN** it displays the latest recognized text and confidence next to the per-window entries.

