## Why
The active Wakfu character should be focused at turn start. The game log gives the turn without looking at the screen, but it needs a launcher option and depends on the game's log format. If that signal breaks, the player needs a fallback that still works.

## What Changes
- Opt in to turn following using turn-start messages and fighter joins read from the Wakfu log family.
- Focus the matching player-controlled character window once per turn, including with a single window; warn if focusing fails.
- Generate a separate log configuration outside the game installation; never modify game files or send game input.
- Add a turn detection method: Journal (default) or OCR (fallback). Only the selected method runs, and both use the same window matching and focus.
- Restore screen detection for the OCR method: detection of the « Passer » button, reading of the active character name, calibration and detection profiles. Calibrations saved by earlier versions are read as they are.
- Ask for macOS Screen Recording only with the OCR method. With Journal, window names come from Accessibility.

## Impact
- Runtime, desktop commands, log following, platform focus and settings change together.
- A manual two-window game validation remains required for each method.
