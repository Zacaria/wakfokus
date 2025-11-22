## Why
PASS template detection sometimes fails when the game doesn’t render the PASS icon in background windows. We need a secondary signal: OCR the current player name shown on the focused window and map it to another Wakfu window to auto-switch focus.

## What Changes
- Add a calibrated “player name” region (per profile) and capture it every 300ms on the focused window.
- Use `ocrs` (Tesseract) to read the name; if it matches another open Wakfu window title/character, emit a turn event/focus switch to that window.
- Show the latest OCR text in the aux overlay for live debugging; reuse calibration UI to set the name region.

## Impact
- Runtime: new capture path, OCR dependency, name-to-window routing; needs profile persistence.
- UI: calibration overlay gains a second region; aux overlay shows OCR text; main UI exposes the name-region calibration and OCR toggle.
- Risk: OCR performance and accuracy; need throttling (300ms), confidence checks, and graceful failure when OCR missing/slow.
- Risk: OCR on background/laggy windows may read stale names; we will start by scanning all windows and may need to remember last-seen names to handle windows that redraw late.
