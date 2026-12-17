# Kikimeter third-party assets

The class portraits and four metric icons under `public/assets/kikimeter/` were retrieved from [Stratfu](https://stratfu.fr/) for the approved local runtime integration.

- Class portraits: `https://stratfu.fr/classes/navbar_classe/{class}.png`
- Metric icons: `https://stratfu.fr/builder/characteristics/{DMG_IN_PERCENT,BERSE...[truncated]
- Retrieved: 2026-09-02
- License/provenance status: not established in this repository.

These files are a distribution/release blocker until the project records permission, an applicable license, or WakFocus-owned replacements. They must not be advertised or shipped as cleared assets based on this note alone.

`classes/bellaphone.png` is not from Stratfu: it was rendered on 2026-12-16 from Ankama's own game files (`animations/players/players.jar`, `Smiley_201.anm`, `2_AnimSourire` frame 0, hair tinted green), so it carries the same Ankama provenance question as the rest of the game art.

`heads/<class>/<m|f>/*.webp` (layered head reactions in combat) are rendered from the same Ankama game files: `animations/players/players.jar` (`Smiley_<breed><sex>.anm`, `Smiley_Commun.anm` and their atlases), framed against each class portrait above with default hair/skin colours fitted to `gui.jar` `icons/emoteIcons/Players/<breed><sex>.tga`. These sheets replace `expressions/`. Generator: `tools/kikimeter-faces/` (it needs a local copy of the game files; nothing is read from the game at runtime). Same provenance status: Ankama art, no license recorded.
