## ADDED Requirements
### Requirement: Debounced Turn Detection
The runtime MUST debounce player-turn and end-of-turn detection to avoid flicker from single-frame heuristic drops.

#### Scenario: Stable turn entry
- **GIVEN** the polling loop detects timeline/boutique/PA-PM matches for a window
- **WHEN** the matches remain true for a configured minimum consecutive polls
- **THEN** the runtime marks the window as `is_player_turn=true` and emits `TurnEvent::PlayerTurn` once, ignoring intermediate oscillations.

#### Scenario: Graceful turn exit
- **GIVEN** a window is marked `is_player_turn=true`
- **WHEN** the heuristics drop for fewer than the configured grace polls/time budget
- **THEN** the runtime holds the previous `is_player_turn` value and does not emit `EndTurn` until the grace expires or stability is confirmed.

#### Scenario: Telemetry of debounced transitions
- **GIVEN** a debounced flip occurs (entering or exiting turn)
- **WHEN** telemetry is written
- **THEN** it records both the raw heuristic state and the debounced decision so flicker investigations can be traced offline.
