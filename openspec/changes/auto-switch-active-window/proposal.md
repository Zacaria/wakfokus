## Why
The active Wakfu character should be focused at turn start without screen capture or OCR.

## What Changes
- Opt in to turn following using turn-start messages and fighter joins read from the Wakfu log family.
- Focus the matching player-controlled character window once per turn, including with a single window; warn if focusing fails.
- Generate a separate log configuration outside the game installation; never modify game files or send game input.
- Remove OCR, calibration and capture-based turn detection.

## Impact
- Runtime, desktop commands, log following, platform focus and settings change together.
- A manual two-window game validation remains required.
