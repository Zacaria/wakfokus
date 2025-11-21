# Design: Debounce Turn Detection

## Problems observed
- Single-frame drops in the PASS chevron (timeline) cause the state machine to flip out of "your turn" and emit end-turn events prematurely (particles animate across the icon).
- End-of-turn seems noisy; likely we react immediately to timeline transitions without confirming stability.

## Approach
- Add a per-window ring buffer of recent `DetectionSnapshot` booleans (timeline/pass/in_fight).
- Tighten the PASS detection region to a small box around the yellow chevron (ignoring allies/opponents for now) to reduce noise.
- Require N consecutive polls (e.g., 2–3) to flip `is_player_turn` or `in_fight` true/false. When losing "player turn", hold the previous value for a short grace (e.g., 400–500 ms) to avoid blips.
- Emit `TurnEvent::PlayerTurn/EndTurn` only after the debounced state changes; telemetry should record both raw and debounced flips for debugging.
- Make debounce counts/grace configurable via constants/env to tune without changing logic.

## Notes
- No UI changes; backend only. Keep default poll interval (~200ms) intact.
- Ensure migration path keeps existing config untouched; debounce lives in runtime only.
