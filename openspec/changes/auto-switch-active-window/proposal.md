## Why
When multiple Wakfu clients are open, the app only auto-focuses the current window; it doesn’t switch to the active player’s client when turns change. Users have to click manually, breaking the auto-focus promise.

## What Changes
- Detect when the current turn belongs to another Wakfu window and automatically switch focus to that window (via the auxiliary overlay) as soon as the turn is detected.
- Keep existing focus behaviour intact for single-window cases; only switch when a different window is the active player.

## Impact
- Runtime focus logic: uses turn detection events to pick the correct window and bring it to front.
- UX: auxiliary overlay remains visible while switching; no new UI controls required.
- Risk: incorrect focus if detection misfires; should limit to detected turn-owner and keep debounce minimal.
