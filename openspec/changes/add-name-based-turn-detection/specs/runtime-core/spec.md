## ADDED Requirements
### Requirement: OCR active player label near PASS
The runtime MUST capture a configurable "player name" region above the PASS control and extract the active character name when evaluating turn ownership.

#### Scenario: Capture calibrated player-name region
- **GIVEN** a Wakfu window is being polled for turn detection
- **AND** a player-name capture region exists in detection config
- **WHEN** the poll runs
- **THEN** the runtime captures that region (clamped to the window bounds) and runs OCR to produce a cleaned player-name string.

#### Scenario: Default player-name region
- **GIVEN** no player-name region is configured
- **WHEN** detection runs
- **THEN** the runtime uses a default offset above the PASS button for capture so OCR still executes.

### Requirement: Choose focus target by recognized player name
When PASS detection indicates a player's turn, the runtime MUST prefer the window whose title/character name matches the OCR result over the window that produced the capture.

#### Scenario: Switch to matching window title
- **GIVEN** two Wakfu windows titled "Cra-1 - WAKFU" and "Eni-2 - WAKFU"
- **AND** PASS detection fires while polling the "Eni-2" window
- **AND** OCR of the player-name region returns "Cra-1"
- **WHEN** the runtime emits `TurnEvent::PlayerTurn`
- **THEN** it emits the event for the "Cra-1" window and requests focus for that handle.

#### Scenario: Fallback when no confident match
- **GIVEN** PASS detection fires but OCR yields an empty or low-confidence string or no window titles match
- **WHEN** emitting `TurnEvent::PlayerTurn`
- **THEN** the runtime keeps the sampling window as the target and does not switch focus based on OCR.

### Requirement: Surface recognized name in events
The runtime MUST surface the OCR-derived active name in emitted turn events and telemetry so the UI/HUD reflects the detected player rather than only the window title.

#### Scenario: Emit recognized active name
- **GIVEN** OCR returns "Cra-1" for a PASS detection
- **WHEN** the runtime emits `TurnEvent::PlayerTurn`
- **THEN** the payload includes "Cra-1" as the character name and logs the OCR confidence for debugging.
