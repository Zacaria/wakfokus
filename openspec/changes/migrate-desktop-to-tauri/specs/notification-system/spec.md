## MODIFIED Requirements
### Requirement: In-App Notification Overlay
The desktop client MUST render notification pop-ups inside a dedicated Tauri window (`notify`) so appearance and behaviour stay consistent across OSes while staying decoupled from the main settings view.

#### Scenario: Animated entry/exit
- **GIVEN** `wakfocus-core` emits `TurnEvent::PlayerTurn`
- **WHEN** the backend forwards it to the overlay window via `AppHandle::emit_to("notify", "turn_event", payload)`
- **THEN** the overlay HTML animates a card in using CSS transitions (position derived from config), displays `"C'est au tour de <name>"`, and auto-dismisses ~5 s later unless a new payload extends it.

#### Scenario: End-of-turn handling
- **GIVEN** `TurnEvent::EndTurn` fires and end-turn alerts are enabled
- **WHEN** the overlay receives the event
- **THEN** it updates the card text to `"C'est la fin du tour de <name>"`, keeps the styling/theme consistent with config, and dismisses/queues just like the iced build.

### Requirement: Focus + Audio Integration
Notifications MUST still be able to focus the Wakfu window and play audio clips without blocking rendering, now coordinated through Tauri commands.

#### Scenario: Focus execution per OS
- **GIVEN** the user enabled focus-on-click
- **WHEN** the overlay button/area posts `invoke("request_focus", window_handle)`
- **THEN** the backend calls the platform focus method (SetForegroundWindow / AXUIElement), reports success/failure via an event, and the overlay shows an inline acknowledgement if permissions block it.

#### Scenario: Audio playback abstraction
- **GIVEN** a notification is about to display and audio is enabled
- **WHEN** the backend decides to emit it
- **THEN** it also calls into `wakfocus-audio` to play the configured clip while the overlay renders, ensuring overlapping notifications restart the clip cleanly without relying on the frontend’s audio APIs.

### Requirement: Config Compatibility
Notification preferences MUST persist in JSON config and migrate from the legacy `.properties` file transparently, even though a web frontend now drives the UI.

#### Scenario: First-run migration
- **GIVEN** `%USERPROFILE%/.wakfocus/config.properties` exists and JSON does not
- **WHEN** the Tauri backend boots
- **THEN** it performs the same migration as the iced binary, writes `config.json`, and sends the resulting snapshot to the frontend without exposing raw paths to the webview.

#### Scenario: Cross-platform defaults
- **GIVEN** the app runs on macOS for the first time
- **WHEN** the backend creates the config folder under `~/Library/Application Support/WakFocus`
- **THEN** defaults match the Windows experience (focus on, notifications off by default, dark theme), ensuring consistent behaviour regardless of OS.
