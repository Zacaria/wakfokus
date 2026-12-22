## ADDED Requirements
### Requirement: Choose the turn detection method
Settings SHALL show « Méthode de détection » with « Journal du jeu » (default) and « OCR ». The choice applies at once.

#### Scenario: Journal selected
- **WHEN** Journal is selected
- **THEN** the log signal and launcher instructions are shown, and no OCR setting, OCR tab or Screen Recording request appears.

#### Scenario: OCR selected
- **WHEN** OCR is selected
- **THEN** the OCR tab appears with detection settings, profiles and « Calibrer », Screen Recording is requested if missing, and the launcher instructions are hidden.

## MODIFIED Requirements
### Requirement: Calibrate player-name region
The calibrator SHALL be reachable from the OCR tab only.

#### Scenario: Open the calibrator
- **GIVEN** OCR is selected
- **WHEN** the user clicks « Calibrer »
- **THEN** the calibrator opens for « Passer », name, timeline and PA/PM regions.
