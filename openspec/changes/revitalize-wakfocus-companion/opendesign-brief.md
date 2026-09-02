# WakFocus OpenDesign brief

## Authority and boundary
This is a bounded concept pass requested by the user for the `revitalize-wakfocus-companion` proposal. It is exploratory. OpenDesign may create editable project artifacts but must not modify the WakFocus runtime repository, publish, deploy, use paid cloud generation, or mark a direction approved.

Use OpenDesign Local Codex. Keep the user in the direct visual feedback loop. The final creative choice remains with the user.

## Fixed product decisions
- WakFocus remains the umbrella product.
- Focus and Kikimeter are modules in one local cross-platform Rust/Tauri/Svelte companion.
- The product is tray-first with compact independent module windows.
- macOS is validated first, without abandoning Windows portability.
- Focus automatically switches to the client whose turn is detected.
- The first WakFocus release that advertises Kikimeter targets full Amaliassistant Kikimeter parity; core encounter metrics should remain the default compact view while summons, XP/progress, loot, ordering, and other parity features use progressive disclosure.
- Combat/log data remains local.

## Current-state references
Read-only repository: `/Users/zacariachtatar/repos/wakfokus`

Relevant files:
- `README.md`
- `apps/desktop/src/App.svelte`
- `apps/desktop/src/Overlay.svelte`
- `apps/desktop/src/app.css`
- `apps/desktop/src-tauri/tauri.conf.json`
- `reference/java-app/src/main/resources/images/logo.png`

The existing shell is a dense dark 500×620 settings window with four tabs and many bordered configuration/debug sections. The packaged icon is a transparent 1×1 PNG. The legacy crosshair/gear mark may inform the idea of focus/alignment, but its detailed target imagery is not approved. Kikimeter's green gauge may remain a module cue, not the umbrella mark.

## Required exploration
Produce three materially different directions—not palette swaps—and apply each to:
1. a tray/menu popover with global and module status plus open/settings/quit actions;
2. a compact Focus window with detected clients, current turn, automatic-switch health, and one permission/failure state;
3. a compact resizable Kikimeter overlay with encounter header, ranked players, four metric modes, pause/reset, empty, partial, and error states;
4. first-run setup for Screen Recording, Accessibility, and optional Wakfu log discovery;
5. Advanced/Diagnostics containing profiles, OCR calibration/thresholds, capture previews, raw logs, and resource telemetry;
6. logo/app-icon concepts demonstrated at 16, 32, and 128 px.

## Design posture
Prioritize minimal control count and attention demand, instant readability during play, compactness without crowding, native desktop posture, low visual noise, strong hierarchy, keyboard access, visible focus, adequate contrast, and clear loading/empty/error/success/disabled/paused states.

Avoid gradients, glassmorphism, excessive glow, dashboard card grids, terminal aesthetics, gamer-RGB decoration, direct imitation of Ankama/Wakfu assets, weapon-crosshair imagery, and implementation/debug language in normal user copy.

## Required checkpoint
For each direction provide:
- concept and intended attention order;
- typography, palette, spacing, shape/control language, and motion posture;
- accessibility behavior and non-happy states;
- logo/icon behavior at small sizes;
- trade-offs and implementation implications.

End with a comparison matrix and recommendation, while leaving selection to the user. The accepted checkpoint later needs editable sources plus a concise DESIGN.md-style contract with explicit do/don't guidance. Do not hand back or claim acceptance until the user explicitly accepts a checkpoint.
