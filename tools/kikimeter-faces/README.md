# Kikimeter head expressions

Builds `apps/desktop/public/assets/kikimeter/expressions/<class>/<expression>.webp`
from Wakfu's own smiley animations (provenance: `apps/desktop/THIRD_PARTY_ASSETS.md`).

1. Copy from the installed game into a work dir (`KIKI_FACES_GAME_DIR`):
   `sm/Smiley_*.anm` + `sm/Atlas/Smiley_*_0.png` from `animations/players/players.jar`,
   `emo/icons/emoteIcons/Players/*.tga` from `gui_jar/gui.jar`.
2. `fit.py` picks, per class, the sex whose rest head matches the current class portrait
   and fits hair/skin tints against the game's emote icon → `tints.json` (committed).
3. `build.py <out dir> [--board board.png] [--only 20]` renders one looping WebP per expression,
   framed on the class portrait; copy `<out>/expressions` into the app.

Needs `wakfu_mod.py` (`.anm` reader; set `WAKFU_MOD_DIR` to its folder), Pillow with WebP and numpy.

## Appearance work in progress

The planned per-character appearance stores optional sex and lowercase `#rrggbb`
colour overrides alongside the class override. Existing history files default these
fields to unset; resetting statistics preserves them. The current generator and
runtime above still use pre-tinted expressions until layered sheets are implemented.
