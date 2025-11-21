## Why
Developers and users need a fast way to align the detection region (e.g., PASS icon) without digging into code or running ad-hoc tools. Manual guessing via env vars is slow and error-prone, especially with different resolutions.

## What Changes
- Add an in-app overlay calibration tool that shows adjustable region boxes on top of the game and live-captures the selected area so users can visually confirm the target (e.g., PASS icon).
- Surface the calibrator from the main UI (button/checkbox) and write the resulting region (x, y, width, height) into a config file so the runtime can consume it without rebuilds.
- Provide a way to export the region values (copy/paste or file path) for sharing/debugging.

## Impact
- Adds a UX affordance to tune capture regions at runtime; no code changes needed for per-user adjustments.
- Introduces config fields for custom regions consumed by the detector; must be backwards-compatible with existing default behaviour when unset.
- Minimal risk if defaults stay intact; new overlay window/controls in the UI.
