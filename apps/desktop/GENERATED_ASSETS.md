# Generated assets

## Kikimeter count icons

The fight, elimination, suffered-KO, and reset icons were generated as original transparent assets through ChatGPT with GPT Image 2 requests on 2026-09-03. Stratfu characteristic icons were inventoried separately to establish only the surrounding visual constraints: compact fantasy-game silhouettes, dark outlines, warm metallic shading, and saturated status accents. No Stratfu image was supplied to the generator or copied into these four assets.

Final generation prompt:

> Create a new transparent 2×2 fantasy UI icon sheet, fully original but coherent with compact fantasy game-stat art. Top-left: unmistakable two straight steel swords crossed in a clean X—no bell, shield, badge, or check. Top-right: one simple frontal skull for kills—no check or extra symbol. Bottom-left: one clear stone grave/tombstone on a small earth mound for deaths—no skull, helmet, plus, or X. Bottom-right: chunky cyan circular reset arrows. Bold dark outlines, warm metallic shading, saturated accents, equal scale, readable at 16–22 px. No text, frames, dividers, or background.

Source sprite:

- `assets/source/kikimeter-count-icons-gpt-image2.png`
- SHA-256: `5fc6da96f98e1635d6b088abcf6c1939066231938d48203430809a12abbd0162`
- The clearer small-size reset from the preceding generation is retained separately at `assets/source/kikimeter-reset-gpt-image2.png` (`2589714ed71df0d1766518e2980b14e7e052beb315e6e08f33bdbdd0f00ad01d`).

Runtime assets were cropped by transparent bounds, normalized onto 96×96 transparent canvases, and Lanczos-downsampled. The crossed swords, plain skull, grave, and retained circular arrows were verified as distinct at the 18 px runtime size.

| Asset | Meaning | SHA-256 |
| --- | --- | --- |
| `public/assets/kikimeter/counts/fights.png` | Completed fights | `08de0791cbdec6b35031e208d05749fd2e04dcf7c89846abdf267fa1d43d6f26` |
| `public/assets/kikimeter/counts/eliminations.png` | Attributed eliminations | `b4ab4e3867bb835e3fe34d34239b813e84b6c16121dbb4a58b8666518e43f081` |
| `public/assets/kikimeter/counts/suffered-ko.png` | Suffered KOs | `e9a1ed1f8df21c63b4ff210214b264cb777f2807a22074ee972e2db77a2bee02` |
| `public/assets/kikimeter/counts/reset.png` | Reset action | `2589714ed71df0d1766518e2980b14e7e052beb315e6e08f33bdbdd0f00ad01d` |

## WakFocus logo

The WakFocus logo was generated as original artwork through ChatGPT with GPT Image 2 requests on 2026-09-03. WAKFU was used only as a broad visual-language reference: playful hand-painted fantasy UI, chunky silhouettes, dark outlines, cel-shaded surfaces, cyan energy, and restrained antique-gold accents. The prompts explicitly excluded the WAKFU logo, typography, characters, class emblems, portal/dragon/egg motifs, runes, and proprietary symbols.

Concept prompt:

> Use GPT Image 2 to create a polished 2×2 concept sheet for an ORIGINAL WakFocus logo. WakFocus is a desktop companion for WAKFU players: it brings the correct game window into focus when a turn starts and tracks combat statistics. Create four distinct logo directions, each showing (1) a standalone app-icon symbol and (2) a clean “WakFocus” wordmark lockup beneath it. Visual inspiration should come only from broad WAKFU UI/artwork traits: playful hand-painted fantasy, chunky asymmetrical silhouettes, confident near-black ink outlines, faceted cel-shaded surfaces, luminous cyan/teal energy, small antique-gold highlights, and subtle dark-navy depth. Do NOT copy the WAKFU logo, typography, characters, class emblems, portal/dragon/egg motifs, runes, or any proprietary symbol. Core concept to explore: a magical focus instrument—open circular targeting brackets around a bright faceted crystal or lens—with an abstract W suggested through negative space. It should communicate precision, turn focus, and companion utility, not combat/death. Keep each mark to six or fewer major shapes, readable at 16 px, distinctive in silhouette, and suitable for macOS/Windows app icons. Avoid generic esports crests, shields, swords, eyes, skulls, arrows, cursors, camera apertures, excessive glow, tiny detail, UI frames, mockups, or busy backgrounds. Present on a neutral warm parchment-gray concept-board background with generous spacing. Label the four directions only A, B, C, D. Spell WakFocus exactly. This is exploration, not the final transparent export.

Direction B was selected because its lens, W, and open brackets best communicate a fantasy focus instrument. The rendered emblem was approved as the definitive WakFocus logo on 2026-09-03. It was produced with this refinement prompt:

> Refine direction B into the final WakFocus app mark. Center one standalone symbol on a truly transparent square PNG: no board, labels, wordmark, text, mockup, or icon frame. Keep a broad luminous teal circular lens with a bold custom ivory W cut into it, held by two chunky open dark-navy side brackets; at most two small antique-gold locator tabs north and south. Remove every other tick, ray, fitting, texture, and tiny detail. Six or fewer major shapes, confident near-black outline, 2–3 broad cel-shaded planes, restrained highlight, generous safe-area padding. Make the W unmistakable at 16 px, optically centered, and not crown-like. Preserve playful handcrafted fantasy-UI character without copying any WAKFU logo, glyph, typography, character, or proprietary symbol.

A flatter follow-up is retained as an alternate small-format exploration, but it is not the definitive identity.

Generated sources:

| Asset | Purpose | SHA-256 |
| --- | --- | --- |
| `assets/source/wakfocus-logo-concepts-gpt-image2.png` | Four-direction concept sheet | `f3c00e31447f9e1e65b0fa182655fc25abc66904e73c16f32d56cf04c0c19693` |
| `assets/source/wakfocus-logo-final-gpt-image2.png` | Definitive rendered direction-B source | `915171a8fbae4d288273d64c855e6294835ad4586685adb8e8f96bd7392ca67e` |
| `assets/source/wakfocus-logo-gpt-image2.png` | Canonical definitive source alias | `915171a8fbae4d288273d64c855e6294835ad4586685adb8e8f96bd7392ca67e` |
| `assets/source/wakfocus-logo-flat-gpt-image2.png` | Alternate flat direction-B exploration | `7506cf750bea7e53184be0a37f696af114f820ddcc609f48647e59720cb40c65` |

The runtime-ready export at `public/assets/brand/wakfocus-mark.png` is a 1024×1024 transparent PNG derived from the definitive rendered source. Alpha values below 2 were cleared before Lanczos downsampling. Its SHA-256 is `386168e9d701d7ee192b27347b2e51b1ed1c75975d701e712a6c78be8b0f5643`.

The runtime mark is used in the main-window header and as the webview favicon. Tauri platform icons in `src-tauri/icons/` were generated from the same runtime mark with `tauri icon`.

Actual-size checks on light and dark backgrounds found the complete mark marginal at 24 px and dependable from 32 px. A dedicated micro-mark is still required if the full W-and-brackets construction must be legible at 16 px.
