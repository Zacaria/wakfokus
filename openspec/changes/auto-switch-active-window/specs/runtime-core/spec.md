## ADDED Requirements
### Requirement: Auto-switch focus between Wakfu windows on turn change
The runtime SHALL automatically focus the Wakfu window whose turn is active when detection reports a new active player in a different window.

#### Scenario: Switch to new active window
- **GIVEN** two or more Wakfu windows are being monitored
- **AND** window A is currently focused
- **WHEN** a turn event indicates window B is now the active player
- **THEN** the runtime brings window B to the foreground (via existing focus logic) and keeps the auxiliary overlay visible.

#### Scenario: No switch when only one window
- **GIVEN** only one Wakfu window is detected
- **WHEN** turn events occur
- **THEN** the runtime performs no focus change beyond existing behaviour.

#### Scenario: Permission or focus failure
- **GIVEN** a focus request to a different window fails (e.g., permissions)
- **WHEN** the runtime attempts to switch focus
- **THEN** it surfaces the existing focus failure warning without crashing and continues normal detection.
