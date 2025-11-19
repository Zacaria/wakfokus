## ADDED Requirements
### Requirement: Notification Dispatch Rules
WakFocus MUST surface desktop pop-ups that summarize whose turn it is and keep the UI responsive while they render.

#### Scenario: Player turn pop-up
- **GIVEN** `FocusService` flags a new player turn and supplies the HWND plus keyword suffix
- **WHEN** `NotificationService.notifyFocusUser` is invoked with `endTurn = false`
- **THEN** it extracts the character name from the window title, submits a task to the single-threaded `notificationExecutor`, and shows a dorkbox `Notify` panel with title `"WakFocus"`, the gold logo, the message `"C'est au tour de <name>"`, and the current theme / position preferences for ~5 s.

#### Scenario: End-of-turn pop-up
- **GIVEN** a turn transitions to the end phase
- **WHEN** `notifyFocusUser` is called with `endTurn = true`
- **THEN** the same executor shows `"C'est la fin du tour de <name>"` provided the user opted in to end-turn notifications.

#### Scenario: Click-to-focus action
- **GIVEN** a pop-up is visible
- **WHEN** the user clicks it
- **THEN** the registered callback invokes `WindowUtils.focusApplication` on the originating HWND to bring the Wakfu client to the foreground.

### Requirement: User Preference Gating
All notification side effects MUST respect the persisted toggle state managed by `ConfigManager`.

#### Scenario: Focus handling toggle
- **GIVEN** the user disabled automatic focus
- **WHEN** `notifyFocusUser` executes for a start-of-turn event
- **THEN** it skips the `focusApplication` call but still allows the pop-up (if enabled) and audio playback.

#### Scenario: Start/end notification toggles
- **GIVEN** the start-of-turn or end-of-turn toggle is disabled
- **WHEN** `notifyFocusUser` is invoked with the corresponding flag
- **THEN** it returns without enqueueing any pop-up work, preventing duplicate messaging.

#### Scenario: Sound toggle
- **GIVEN** the "play sound" preference is disabled
- **WHEN** `notifyFocusUser` completes its checks
- **THEN** it does not call `WAVPlayer.play()`, so no audio leaves the speakers.

### Requirement: Audio Selection
The platform MUST support a default bundled WAV file and an optional user-supplied override stored under the app data directory.

#### Scenario: Play bundled sound
- **GIVEN** there is no file at `%USERPROFILE%/.wakfocus/sounds/custom_notification.wav`
- **WHEN** `WAVPlayer` initializes
- **THEN** it loads `/sounds/oplata.wav` from the classpath into a `Clip` instance reused for every notification.

#### Scenario: Use custom sound file
- **GIVEN** the user imports a `.wav` via the settings UI
- **WHEN** `WAVPlayer.getCustomSoundPath()` resolves the file and it exists
- **THEN** the next `WAVPlayer` load uses the copied file instead of the bundled asset, and every `play()` call restarts that clip from the first frame.

### Requirement: Preference Persistence
All toggles, notification positions, and theme selections MUST round-trip through `%USERPROFILE%/.wakfocus/config.properties` so restarts preserve behaviour.

#### Scenario: Initialize defaults
- **GIVEN** WakFocus runs for the first time on a device
- **WHEN** `ConfigManager` is constructed
- **THEN** it creates the `.wakfocus` directory if needed and seeds the config file with defaults (focus on, notifications off, end-turn off, sound off, bottom-right position, dark theme).

#### Scenario: Save on change
- **GIVEN** the user toggles a checkbox, chooses another notification position, or switches theme
- **WHEN** `NotificationService` mutators execute
- **THEN** they call the relevant `ConfigManager.set*` method, which writes the updated value back to the properties file immediately so the next launch restores it.

#### Scenario: Controlled shutdown
- **GIVEN** the app exits
- **WHEN** `NotificationService.shutdown()` is called from the close handler
- **THEN** the executor is shut down to avoid orphaned threads and to flush any in-flight pop-ups.
