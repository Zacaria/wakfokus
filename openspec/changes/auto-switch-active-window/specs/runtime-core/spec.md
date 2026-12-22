## ADDED Requirements
### Requirement: Follow log-driven turn starts
The application SHALL read fighter joins and turn-start messages from the Wakfu log family. Turn following SHALL be opt-in and disabled by default. When enabled, each newly observed player-controlled turn with a matching Wakfu window SHALL request focus once, even if that window was last focused by the application. Recovery of historical log content MUST NOT request focus.

#### Scenario: Focus the active character
- **GIVEN** turn following is enabled and a Wakfu window matches Nim-Aster
- **WHEN** a new player-controlled turn for Nim-Aster is read from the log
- **THEN** the application requests focus for that window once.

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

## REMOVED Requirements
### Requirement: OCR player-name capture on focused window
**Reason**: Turn starts are read from logs instead of captured screens.
**Migration**: None; calibration is removed.

### Requirement: Map OCR text to window switching
**Reason**: Turn-start messages identify the active fighter.
**Migration**: None.

### Requirement: Surface OCR telemetry
**Reason**: OCR is removed.
**Migration**: None.
