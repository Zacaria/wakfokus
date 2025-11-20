## Why
Automatic focus currently fails silently when multiple Wakfu clients are running. A tiny always-on-top HUD that is visible whenever automatic focus is enabled would give players a quick manual “jumping point” to trigger focus and track whose turn it is without disrupting gameplay.

## What Changes
- Add a translucent always-on-top HUD window that appears only while automatic focus is enabled.
- Display the active player/character name and provide a drag handle so users can reposition the HUD.
- Ensure the HUD is clickable (acts as the manual focus trigger) without switching to the main WakFocus window.
- Keep the HUD lightweight and unobtrusive (half opacity, minimal footprint).

## Impact
- Desktop UI: new auxiliary window lifecycle and interactions.
- Focus logic: must notify the HUD about current player changes and expose a manual focus button that fires even when WakFocus is backgrounded.
