# Kikimeter head sheets

The generator builds `apps/desktop/public/assets/kikimeter/heads/<class>/<m|f>/<expression>.webp`
and `apps/desktop/src/lib/kikimeter-heads.json` from locally installed Wakfu
smiley animations. See `apps/desktop/THIRD_PARTY_ASSETS.md` for provenance and
release restrictions. The game files and GPL development reader are not bundled.

1. Copy `sm/Smiley_*.anm` and `sm/Atlas/Smiley_*_0.png` from the installed
   game's `animations/players/players.jar` to a local game directory.
2. Install numpy and Pillow with WebP support, and make the external
   `wakfu_mod.py` reader available in a local directory.
3. Run:

   ```sh
   WAKFU_MOD_DIR=/path/to/reader KIKI_FACES_GAME_DIR=/path/to/game \
     python3 -I tools/kikimeter-faces/build.py \
       --board /path/to/board.png --tint-board /path/to/tint-board.png
   ```

The optional positional argument changes the asset output directory; `--manifest`
changes the manifest path. `--only 8,9` builds a subset and merges its entries
into an existing manifest. Missing sex files are reported and fall back to the
other sex. `fit.py` remains the separate tool that originally fitted `tints.json`
against game emote icons; it additionally needs those icons from `gui.jar`.

## Format and colour contract

The Statistics appearance dialog sets sex, hair and skin per character; null
values use the class defaults. The overlay and Statistics portraits use these
same choices, including during fight reactions.

Each lossless static WebP is a horizontal strip of 64×64 frames with three rows:
base, hair shading, skin shading. Row 0 has eyes tinted and recolourable pixels
removed; rows 1 and 2 are RGB relative-chroma shading with alpha. Each channel
is normalized by the untinted rest part's reference hue, retaining animation
colour effects such as blush. In `healed`, strongly red-shifted skin pixels
are instead placed in the base row with the historical default tint: this keeps
blush visible even when the chosen skin's red channel is dark, but those pixels
do not follow the custom skin colour. Render base first, then hair, then skin. Multiply
each shading pixel's RGB by the chosen colour per channel:
`displayed = S × C` (with both RGB vectors normalised to 0..1), leaving alpha
unchanged. The runtime composes the tinted rows on a canvas with normal alpha
compositing before displaying the resulting strip. Backgrounds, eyes and other parts
stay in the base. The manifest contains default colours, default sex and counts
per sex and expression. If the default sex has no visible hair, the other
sex's untinted rest hair supplies the default when present; if neither has hair,
the default is null. Animation frames run at 80 ms (every second frame of a
25 fps source); rest has one frame. A single default-sex rest/icon transform is
used for both sexes and every expression.

The comparison board shows icon, old-style tinted rest, layered rest and a mid
frame of each expression for each sex (the transient blush frame for `healed`). The tint board shows both sexes of Iop,
Cra and Bellaphone with blue hair and brown skin. Both use the same S × C math
as the runtime contract. Old-style rest is re-rendered with the historical tints,
so producing the board does not depend on the removed expression files.
