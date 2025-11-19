## Why
The WakFocus desktop assistant already ships a full implementation (JavaFX UI, Win32 automation, and notification stack), but nothing in `openspec/specs` captures what behaviour must be preserved. Without a spec we cannot confidently evolve the codebase—screen-capture heuristics, notification toggles, and persisted settings could easily regress.

## What Changes
- Create a focus-monitoring capability spec that documents how the background service discovers Wakfu windows, captures pixels, and decides when to notify for start/end of turn.
- Capture the notification-delivery contract covering pop-up content, focus stealing rules, themes, audio playback, and persistence of the related config options.
- Document the desktop settings UI so future work understands the controls, styling expectations, and file operations (sound chooser, hyperlinks, disclaimers).

## Impact
- No production behaviour changes; this is a documentation delta only.
- Gives future code changes concrete requirements to validate against and clarifies how settings persist to `%USERPROFILE%\\.wakfocus`.
- No migrations required beyond placing the specs under `openspec/changes/add-wakfocus-spec`.
