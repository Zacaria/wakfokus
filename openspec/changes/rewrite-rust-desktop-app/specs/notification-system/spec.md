## ADDED Requirements
### Requirement: In-App Notification Overlay
The Rust client MUST render notification pop-ups using the same iced window process so appearance and behaviour stay consistent across OSes.

#### Scenario: Animated entry/exit
- **GIVEN** `wakfocus-core` emits a `TurnEvent::PlayerTurn`
- **WHEN** the notification system receives it
- **THEN** it spawns an overlay card (position configurable) that fades/slides in, shows `"C'est au tour de <name>"`, and auto-dismisses after ~5 s unless another event extends it.

#### Scenario: End-of-turn handling
- **GIVEN** `TurnEvent::EndTurn` fires and the user enabled end-turn alerts
- **WHEN** the overlay is shown
- **THEN** the card text changes to `"C'est la fin du tour de <name>"` and includes the configured icon/theme.

### Requirement: Focus + Audio Integration
Notifications MUST optionally focus the Wakfu window and play an audio clip (default or custom) without blocking rendering.

#### Scenario: Focus execution per OS
- **GIVEN** the focus toggle is enabled
- **WHEN** a player-turn notification fires
- **THEN** the overlay's click handler invokes the platform focus method (SetForegroundWindow or AXUIElement) and reports success/failure back to the UI if OS permissions block it.

#### Scenario: Audio playback abstraction
- **GIVEN** a notification is about to display
- **WHEN** audio is enabled
- **THEN** the `wakfocus-audio` crate loads the cached clip (bundled `/sounds/oplata.wav` or the override) via rodio/cpal, rewinds it, and plays it on a background thread so overlapping notifications restart the clip cleanly.

### Requirement: Config Compatibility
Notification preferences MUST persist in JSON config and migrate from the legacy `.properties` file transparently.

#### Scenario: First-run migration
- **GIVEN** `%USERPROFILE%/.wakfocus/config.properties` exists and JSON does not
- **WHEN** the Rust client boots
- **THEN** it reads the old file, maps each key (focusApplication, notifyUser, etc.) to JSON fields, writes `config.json`, and continues using JSON thereafter (without deleting custom sound files).

#### Scenario: Cross-platform defaults
- **GIVEN** the app runs on macOS for the first time
- **WHEN** the config folder is created under `~/Library/Application Support/WakFocus`
- **THEN** defaults match the Windows experience (focus on, notifications off by default, dark theme), ensuring consistent behaviour regardless of OS.
