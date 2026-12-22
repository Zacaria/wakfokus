## ADDED Requirements
### Requirement: Follow log-driven turn starts
The application SHALL read fighter joins and turn-start messages from the Wakfu log family. Turn following SHALL be opt-in and disabled by default. When enabled, each newly observed turn with a matching Wakfu window SHALL request focus once, even if that window was last focused by the application; AI-controlled fighters must match the current title rather than a remembered owner name. Recovery of historical log content MUST NOT request focus.

#### Scenario: Focus the active character
- **GIVEN** turn following is enabled and a Wakfu window matches Nim-Aster
- **WHEN** a new player-controlled turn for Nim-Aster is read from the log
- **THEN** the application requests focus for that window once.

#### Scenario: AI-controlled turn with a delayed window title
- **GIVEN** an AI-controlled fighter's turn begins and its name appears as a Wakfu window title one second later
- **WHEN** the current turn is still active
- **THEN** the application requests focus for that window once, and handles a subsequent owner turn independently.
- **AND** an AI-controlled fighter whose name never matches a current window title does not request focus or create a Kikimeter character.

#### Scenario: Following disabled
- **GIVEN** turn following is disabled
- **WHEN** a new turn is read
- **THEN** no automatic focus request is made.

#### Scenario: Focus failure
- **WHEN** a turn's focus request fails
- **THEN** the application reports a warning and continues processing turns.

#### Scenario: Recovery and backlog
- **WHEN** historical log content is recovered at startup
- **THEN** no turn is forwarded for focus.
- **WHEN** a live read batch contains multiple turn starts
- **THEN** only the last turn is forwarded.

### Requirement: External logging configuration
The application SHALL generate its logging configuration outside the game installation and SHALL NOT modify game files or send game input.

#### Scenario: Configuration unavailable
- **WHEN** the external logging configuration cannot be generated
- **THEN** the setting remains enabled and the application reports an error.

### Requirement: Turn detection method
The application SHALL offer two turn detection methods, Journal and OCR, and SHALL use Journal unless the user selects OCR. Only the selected method SHALL report turns. Both methods SHALL use the same window matching, including the 3-second retry when a window title changes after the turn starts, and the same focus request.

#### Scenario: Existing or new installation
- **WHEN** no method is stored
- **THEN** Journal is used.

#### Scenario: Journal never looks at the screen
- **GIVEN** Journal is selected
- **WHEN** the runtime polls windows during a fight
- **THEN** no screen region is captured, no OCR model is loaded and Screen Recording is not requested.

#### Scenario: OCR ignores the log's turns
- **GIVEN** OCR is selected and the log is still read for the Kikimeter
- **WHEN** a turn start is read from the log
- **THEN** no turn event is emitted from it.

#### Scenario: Changing method during a fight
- **WHEN** the method changes while a turn is active
- **THEN** that turn ends and only the new method reports the next ones.

### Requirement: Screen detection with OCR
With OCR selected and a Wakfu window in the foreground, the application SHALL detect the fight, the « Passer » button and the active character name in the calibrated regions, or in built-in regions when none is calibrated. It SHALL emit one turn per detected turn even when several signals or windows report the same character. A name that matches no Wakfu window MUST NOT request focus.

#### Scenario: Two windows read the same name
- **WHEN** two windows both read Fae-Lin
- **THEN** one turn is emitted for the window of Fae-Lin.

#### Scenario: Monster turn
- **WHEN** the name read matches no Wakfu window
- **THEN** no window is focused and the previous turn ends.

#### Scenario: OCR models missing
- **WHEN** the OCR models are not installed
- **THEN** the « Passer » button is still detected and the application says that names cannot be read.

### Requirement: Existing calibrations
The application SHALL read detection settings, calibrated regions, the « Passer » template and named profiles stored by earlier versions, and SHALL keep them when Journal is selected.

#### Scenario: Calibration kept
- **GIVEN** a configuration with calibrated regions and profiles
- **WHEN** the application starts with Journal, saves its settings, then OCR is selected
- **THEN** the same regions, template and profiles are used.

## MODIFIED Requirements
### Requirement: Surface OCR telemetry
The Diagnostic tab SHALL show, with OCR only, for each Wakfu window: whether a fight is detected, whether « Passer » is recognised, the measured difference and the name read.

#### Scenario: Journal selected
- **WHEN** Journal is selected
- **THEN** the Diagnostic tab shows the log signal and no screen reading.
