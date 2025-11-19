## ADDED Requirements
### Requirement: Rust UI Shell
The new desktop UI MUST be implemented with a Rust-native toolkit (iced) and replicate the chromeless 500×620 layout on both Windows and macOS.

#### Scenario: Transparent stage + drag
- **GIVEN** the Rust binary launches the iced window
- **WHEN** the header area is clicked + dragged
- **THEN** the window moves following the cursor on both OSes, and the background image plus rounded corners remain visible thanks to per-pixel transparency.

#### Scenario: Custom controls parity
- **GIVEN** the settings view renders
- **WHEN** users toggle focus/notification/audio checkboxes or choose dropdown values
- **THEN** the UI updates instantly, writes to config, and the widgets match the existing labels/text (French copy) so migrating users recognise the options.

### Requirement: Sound Chooser & Gearfu Link
The UI MUST expose the custom sound importer and external hyperlink exactly once per layout section.

#### Scenario: Sound chooser copies files
- **GIVEN** the user clicks "Changer" and selects a `.wav`
- **WHEN** the dialog resolves
- **THEN** the file is copied into the platform-specific config directory, overwriting the previous file and dispatching a toast confirming success/failure.

#### Scenario: Gearfu hyperlink
- **GIVEN** the "Gearfu - Trieur d'items" hyperlink is visible
- **WHEN** it is clicked
- **THEN** the UI launches the system browser on `https://naquos.github.io/Gearfu` via a background task so the main thread never blocks.

### Requirement: Status & Permission Indicators
The UI MUST surface the monitoring state (active, paused, permission required) so users understand why notifications may not fire.

#### Scenario: Permission nag banner
- **GIVEN** the runtime reports `PermissionDenied(ScreenRecording)`
- **WHEN** the UI receives the state
- **THEN** a banner appears with OS-specific instructions (e.g., "Enable Screen Recording for WakFocus" with a button to open System Preferences), and the banner disappears automatically when the runtime reports success.

#### Scenario: Multi-window indicator
- **GIVEN** multiple Wakfu instances are tracked
- **WHEN** the UI is open
- **THEN** it lists each character name with last-turn timestamps so players can confirm which window is active without relying solely on pop-ups.
