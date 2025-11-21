## Context
- PASS detection alone can misroute focus across multiple Wakfu windows; the active character label above the PASS button is the authoritative source for whose turn it is.
- We already capture PASS/boutique/PA-PM regions per window and have a calibration overlay for the PASS box, but we do not yet read text from the UI.

## Goals / Non-Goals
- Goals: capture and OCR the player-name label near PASS, normalize it, and map it to the matching Wakfu window for focus; let users calibrate that capture zone in the existing overlay.
- Non-Goals: general OCR of the full UI, remote services, or replacing PASS heuristics beyond the new name-based path.

## Decisions
- Add `player_name_region` to detection config with a default offset above the PASS box; clamp per window bounds and reuse existing region serialization.
- Reuse the calibration overlay with a mode switch (tabs/radio) to edit PASS vs player-name boxes, each with its own preview and save/reset.
- OCR pipeline: crop the configured region, convert to grayscale, threshold to high contrast, then run a lightweight OCR engine (plan: Tesseract via `leptess` with `eng+fra` whitelist). Cache the last OCR result per window and only re-run when PASS is detected to limit cycles.
- Matching: normalize OCR output and window titles (trim, collapse whitespace, uppercase, strip diacritics/punctuation) and require a minimal length/confidence; select the strongest exact/prefix match and fall back to the sampling window when ambiguous.

## Risks / Trade-offs
- OCR accuracy could be poor on low-contrast names; mitigation: preprocessing, confidence thresholds, and logging previews for debugging.
- OCR dependency (Tesseract) increases binary size and may need trained data; we may need feature flags or clear errors if the engine is unavailable.
- Extra capture/OCR work could add latency; limiting OCR to PASS-positive frames and caching per window keeps overhead low.

## Migration Plan
- New config field defaults to computed offsets; existing configs remain valid.
- Calibration overlay remains backward compatible; reset clears both PASS and player-name regions to defaults.
- Runtime can tolerate missing OCR or bad matches by sticking to current PASS-based focus.

## Open Questions
- Which OCR engine is acceptable to ship (is Tesseract ok on target platforms)?
- Should we strip accents when matching, or keep exact Unicode for character names?
- How should we break ties if multiple windows share similar titles (pick first, prompt user, or keep current window)?
