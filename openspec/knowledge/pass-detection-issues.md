# PASS Detection Field Notes (2025-11-22)

## Symptoms Observed
- PASS template-only detection (no color fallback) sometimes misses the active window even though captures are taken for both windows every 200ms.
- Overlay “Fight/Pass + similarity + thumbnail” shows:
  - Correct HP/region thumbnail for the target window (capture is fine).
  - PASS similarity flat/low, and PASS UI absent until the window is focused.
- When the Wakfu window gains focus, the PASS UI appears and detection succeeds.

## Likely Root Cause
- The game does not render the PASS icon in background windows. Even though we capture the correct region (thumbnail confirms), the PASS pixels are missing until the window is foregrounded, so template matching cannot succeed.

## Current Detection Path
- Template-only PASS detection with per-profile:
  - `pass_region`, `pass_template_size`, `match_threshold`
  - Template size selectable (12/32/64/128/256), threshold rounded to 2 decimals.
- Profiles store region/template/threshold; calibrator uses active profile.
- Overlay shows per-window Fight/Pass, similarity, flashing dot per tick, and a tiny preview of the captured PASS region.

## Workaround Options Discussed
1) **Focus-to-sample:** If in-fight and PASS is missing/low similarity, briefly focus the window to force the UI to render, capture, then refocus the previous window. Pros: reliable; Cons: visible focus flicker.
2) **Color fallback:** Reintroduce color rules when template fails, to detect PASS even if the template doesn’t match.
3) **Grace hold:** If PASS was just seen on a window, keep it active for a short grace period even if the next frame lacks the icon.

## Recommendation
- Start with color fallback or grace hold to avoid focus flicker. Use overlay similarity + thumbnail (already present) to tune thresholds.
- If misses persist due to background rendering, add an optional “focus-to-sample” mode behind a toggle.
