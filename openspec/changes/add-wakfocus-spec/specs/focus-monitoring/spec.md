## ADDED Requirements
### Requirement: Focus Watcher Lifecycle
WakFocus MUST run a dedicated background service (`FocusService`) that continuously inspects every Wakfu client window while the UI is open.

#### Scenario: Service starts with UI
- **GIVEN** `com.wakfocus.WakFocus` starts the desktop application
- **WHEN** the Java process boots
- **THEN** `FocusService.run()` spins up a single-threaded executor that loops roughly every 200 ms and guards its body with try/catch so a native failure never crashes the app.

#### Scenario: Graceful shutdown
- **GIVEN** the user closes the JavaFX window via the custom `X` button
- **WHEN** the handler invokes `FocusService.stopRunning()`
- **THEN** the loop flag is flipped so the executor thread winds down cleanly before quitting the process.

### Requirement: Window Tracking and Validation
The watcher MUST discover every visible game window titled `"- WAKFU"`, maintain per-window turn state, and discard stale handles.

#### Scenario: Discover new Wakfu instances
- **GIVEN** a new Wakfu client appears with a title containing `"- WAKFU"`
- **WHEN** `WindowUtils.findNewWakfuInstance` enumerates windows inside the polling loop
- **THEN** a `TurnDescriptions` entry is created for the HWND with `isPlayerTurn = false`, so future frame analysis can determine ownership.

#### Scenario: Drop closed windows
- **GIVEN** an existing HWND disappears or `GetWindowRect` no longer succeeds
- **WHEN** the focus loop validates each entry before processing
- **THEN** the stale entry is removed from `wakfuYourTurnMap` so no invalid handle is accessed or notified.

### Requirement: Turn Detection Heuristics
The service MUST analyze each valid window to decide whether it is the player's turn, update character identity, and emit events only when no other window already owns the turn.

#### Scenario: Character identity refresh
- **GIVEN** the captured window title prefix (before `"- WAKFU"`) changes
- **WHEN** `ScreenCaptureService.isInFight` returns true and the new title differs from the cached name
- **THEN** the watcher updates the `TurnDescriptions` record, marks it as the active player turn, and triggers a notification (see `notification-delivery` capability).

#### Scenario: Player turn detection
- **GIVEN** the player is in combat and the right-hand PASS button shows the highlighted color band
- **WHEN** `ScreenCaptureService.checkTimelineButtonPass` finds a positive match AND no other window currently has `isPlayerTurn = true`
- **THEN** the window’s state flips to `isPlayerTurn = true`, and the notification service is invoked exactly once per transition.

#### Scenario: End-of-turn detection
- **GIVEN** a window with `isPlayerTurn = true` no longer shows the PASS button highlight and neither the ally nor opponent timeline accents are detected
- **WHEN** the loop evaluates that window
- **THEN** the service sets `isPlayerTurn = false`, flags `isEndTurn = true`, and emits the end-of-turn notification path before clearing the flag.

### Requirement: Screen Capture Engine
The color-heuristic checks MUST leverage the reusable `ScreenCaptureService` so every rule samples pixels from the correct in-game zone without reallocating buffers.

#### Scenario: Capture only in-fight contexts
- **GIVEN** a window is being evaluated
- **WHEN** `ScreenCaptureService.isInFight` is called
- **THEN** it captures the boutique button region and the PA/PM blocks, returning true only when the shop button colors are absent and the stat block colors match, preventing false positives while idle in menus.

#### Scenario: Reuse buffers for multiple rules
- **GIVEN** a capture call succeeds for a region (timeline, allies/opponents, or boutique checks)
- **WHEN** subsequent `ColorRule` instances inspect pixel data through `FocusColorUtils`
- **THEN** the service reads from the last native buffer (`Memory`), iterating in-place to count matched pixels until the configured tolerance/minimum thresholds are met, avoiding repeated GDI blits per rule.
