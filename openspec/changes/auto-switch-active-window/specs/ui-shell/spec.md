## ADDED Requirements
### Requirement: Choose the turn detection method
Settings SHALL show « Méthode de détection » with « Journal du jeu » (default) and « OCR ». The choice applies at once.

#### Scenario: Journal selected
- **WHEN** Journal is selected
- **THEN** the log signal and launcher instructions are shown, and no OCR setting, OCR tab or Screen Recording request appears.

#### Scenario: OCR selected
- **WHEN** OCR is selected
- **THEN** the OCR tab appears with detection settings, profiles and « Calibrer », Screen Recording is requested if missing, and the launcher instructions are hidden.

### Requirement: Guide a new player to the first window switch
On first launch, WakFocus SHALL open « Mise en route » and tick each step (game found, Accessibility on macOS, Java option active in the game, first turn received) from the observed state only. It SHALL stay available from Diagnostic.

#### Scenario: Game installed elsewhere
- **WHEN** the game is not at a usual location and the user chooses its folder
- **THEN** the folder is remembered, the step is ticked and nothing is written in it.

#### Scenario: User name with a space
- **WHEN** the profile path contains a space
- **THEN** the log setting is written in a folder without spaces that only this user can modify, and the Java option points to it.

#### Scenario: Later
- **WHEN** the user clicks « Plus tard »
- **THEN** the guide closes and does not open again at launch.

## MODIFIED Requirements
### Requirement: Calibrate player-name region
The calibrator SHALL be reachable from the OCR tab only.

#### Scenario: Open the calibrator
- **GIVEN** OCR is selected
- **WHEN** the user clicks « Calibrer »
- **THEN** the calibrator opens for « Passer », name, timeline and PA/PM regions.
