## 1. Debounce primitives
- [ ] 1.1 Add a sliding window / counter per `WindowTurnState` to track consecutive matches for boutique/pa_pm and `is_player_turn`.
- [ ] 1.2 Introduce configurable thresholds (e.g., `TURN_ON_FRAMES`, `TURN_OFF_GRACE_MS`) stored as constants/env, defaulting to minimal smoothing.

## 2. Runtime integration
- [ ] 2.1 Apply debounced decisions before emitting `TurnEvent::PlayerTurn` / `EndTurn`; log raw vs debounced transitions for debugging.
- [ ] 2.2 Ensure grace period prevents single-frame end-of-turn flips; cover both headless runtime and overlay behaviour.

## 3. Validation
- [ ] 3.1 Add/adjust unit tests in `wakfocus-core` to cover rapid flicker sequences and confirm only debounced events fire.
- [ ] 3.2 Run `cargo test -p wakfocus-core` and manual smoke via `just tauri-dev` to confirm fewer flickers at end-of-turn.
