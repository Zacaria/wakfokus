## Why
End-of-turn detection is flickering: players briefly oscillate between "your turn" and idle as the PASS chevron flickers (particles/animation) and triggers false negatives. This causes choppy notifications and inconsistent focus.

## What Changes
- Debounce turn-state transitions in `wakfocus-core` so a player turn must be stable across multiple polls before emitting, and an end-of-turn is held until a short grace window expires.
- Track a short history of heuristic samples per window to smooth timeline/boutique/PA-PM readings and reject single-frame dropouts.
- Plumb a small configurable debounce/grace interval so we can tune without rewriting logic.

## Impact
- Runtime behaviour changes (less flicker, slightly slower to flip states) but no new UI. 
- Notifications and focus should trigger fewer false end-of-turn events.
