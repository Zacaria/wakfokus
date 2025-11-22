## Why
Calibration remains unreliable; we need a fast way to try different detection settings and tune the PASS template threshold without rebuilding. Profiles let us save/load named configs; exposing MAX_DIFF in the UI lets us find the sweet spot.

## What Changes
- Add a named profile system (save/load/delete) for detection-related settings in config.
- Expose the PASS template “Match Threshold” (MAX_DIFF) in the main UI for live tuning and persistence per profile.
- Keep current defaults intact; profiles can revert to defaults easily.

## Impact
- Config schema/serialization and runtime config loading.
- Desktop UI: new tab/section for profiles and a control for MAX_DIFF.
- Risk: accidental profile overwrite; need basic safeguards (confirm overwrite/delete).
