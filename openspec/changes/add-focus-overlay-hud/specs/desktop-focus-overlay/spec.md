## ADDED Requirements
### Requirement: Minimal Always-On-Top HUD
An always-on-top HUD window MUST appear whenever “automatic focus” is enabled and hide itself when the toggle is off.

#### Scenario: Toggle driven visibility
- **GIVEN** the user enables automatic focus in the main UI
- **WHEN** the preference is persisted
- **THEN** a secondary HUD window launches, stays visible above other apps, and it disappears the moment automatic focus is disabled.

### Requirement: Compact Semi-Transparent Layout
The HUD MUST stay half opaque (≈50% alpha) and no larger than necessary to show one line of text plus a drag handle.

#### Scenario: Drag handle interaction
- **GIVEN** the HUD is visible
- **WHEN** the user drags the handle region
- **THEN** the HUD repositions to follow the pointer, maintaining its opacity and size.

### Requirement: Current Player Display
The HUD MUST show the name of the current player/character reported by the detection runtime and refresh immediately when the active turn changes.

#### Scenario: Active player update
- **GIVEN** the runtime emits `TurnEvent::PlayerTurn` for “Le-Veganecolo”
- **WHEN** the HUD receives the event
- **THEN** it updates the label to “Le-Veganecolo” until another player becomes active.

### Requirement: Quick Focus Action
Clicking the HUD MUST trigger the same focus logic as the full UI without requiring the main window to become foreground.

#### Scenario: HUD focus jump
- **GIVEN** the HUD is visible
- **WHEN** the user clicks/taps the HUD body
- **THEN** WakFocus requests `platform.focus_window` for the currently displayed handle regardless of which Wakfu client is frontmost.
