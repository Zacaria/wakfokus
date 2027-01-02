# WakFocus features in detail

The README gives the overview; this page keeps the details.

## First launch

« Mise en route » opens when no configuration exists yet, and from Diagnostic afterwards. Every tick comes from a real state, checked again every 2 seconds: the game folder, the macOS permission, network lines in the game's log (the game runs with the Java option), then a first turn. A new installation follows the turn from the start; an existing one keeps its own setting. If the game has never run, WakFocus keeps looking for its log and picks it up as soon as the game creates it.

- **Game folder**: the usual locations, or the folder you choose (`game_dir` in `config.json`). A chosen folder must contain the game's `log4j.properties`; picking the parent `Ankama` folder works too. WakFocus reads that file and never writes in the game's folder.
- **Setting folder**: WakFocus's copy of that file goes to `~/.wakfocus/wakfu-log`, and the Java option points to it. The launcher cuts the option at spaces, so when the path contains one (« C:\Users\Jean Dupont ») the copy goes to `C:\ProgramData\WakFocus-<user SID>` on Windows or `/Users/Shared/WakFocus-<uid>` on macOS. The game loads what that folder contains, so only the player (and the system administrators on Windows) can modify it; WakFocus refuses a folder of that name created by someone else.
- **Undo**: remove the text from « Options Java » and restart the game. The setting folder can then be deleted.

## Turn notifications

Player-turn notifications and Kikimeter use independent always-on-top windows; toggles, dropdowns, and diagnostics live inside the main settings window. Window-title matching retries for 3 seconds after the turn line to allow the hero title to appear.

### Detection method

Settings > « Méthode de détection » chooses how WakFocus learns that a turn starts. Only the chosen method runs; both bring windows forward the same way.

- **Journal du jeu** (default) reads the game's log. It needs the Java option in the Ankama Launcher and never looks at the screen. On macOS it only needs Accessibility. AI-controlled turns, including summons, request focus only when their name matches a current Wakfu window title after case, accent and punctuation normalization; the match is retried for 3 seconds, and a later owner turn is handled independently. An unmatched monster never requests focus. This does not add a character to Kikimeter.
- **OCR** is the fallback if the log signal stops working. It looks at the Wakfu windows while one is in front: the « Passer » button and the active character's name. A detected Phorreur can match the window while its title shows the summon; the remembered owner remains the character identity, and a subsequent owner reading can request focus again after the window title returns to the owner. OCR needs a readable, confirmed name and a matching title; this does not establish that every summon or delayed title transition is detected. It needs calibration (OCR tab > « Calibrer ») and, on macOS, Screen Recording. Named profiles keep one calibration per screen; calibrations from earlier versions are reused.

Reading names needs the two [ocrs](https://github.com/robertknight/ocrs) models, `text-detection.rten` and `text-recognition.rten`, in `~/.cache/ocrs/` (or the folder set in `OCRS_MODELS_DIR`). Without them, OCR still detects the « Passer » button. The captures stay in memory and are neither stored nor sent.

## Kikimeter direct-metric slice

Open Kikimeter from the main settings window. It discovers the local Wakfu log automatically on supported installations, or accepts an explicit log path from its options panel. Selecting an archived `wakfu.log.N` uses the `wakfu.log` family root. The settings show the path read and the usual location. The compact overlay exposes damage dealt, damage received, healing, and shields, with persistent opacity, scale, position, and click-through preferences. Click-through mode keeps a separate 30 × 30 move/recovery handle available.

Each player's head uses the sex and hair/skin colours selected in that character's appearance dialog in Statistics; Auto and class colours use the class defaults. Each player's head reacts to the fight for about two seconds: a grin on a kill, sweat when hit, hearts when healed, a wink when healing someone, rage on Berserk, tears on KO. A KO or Berserk player keeps a looping sad or angry head until they act again or get healed. The reactions come from the same log lines as the metrics; the images are pre-rendered (`tools/kikimeter-faces/`). To watch a replayed fight, run `cargo run -p wakfocus-combat-meter --example face_replay -- crates/combat-meter/tests/fixtures/replayed-fight.log apps/desktop/public/replay.json 350` and open `?window=kikimeter&demo&replay=/replay.json` in `pnpm dev`.

Combat logs and derived encounter metrics remain inside the desktop process: the watcher reads appended lines locally and only sends structured snapshots to the app's own Tauri webviews. Raw log lines are neither persisted by Kikimeter nor sent over the network.

This is the verified **direct-metric slice**, not the advertised full Amaliassistant-parity release. Summons announced in the log (« invoque ») are credited to their owner; XP/progress, loot, and the remaining parity matrix stay behind the release gate in `openspec/changes/revitalize-wakfocus-companion/tasks.md`.

## Souffleur

The Souffleur shows up to five recent combat alerts for your own characters, newest first. It learns and remembers their names from Wakfu window titles; alerts become visible when the corresponding name is learned. The rail is click-through by default: disable « Clic au travers » to drag it. In settings, choose the effects to follow and optionally enable French voice announcements. Existing alerts are not read again when the rail opens or voice is enabled.

The rail also shows session XP per hour, fights, and up to five hunted items configured one per line in Souffleur settings. A separate « Butin et XP » panel shows session kamas, loot and XP by character; the XP rate appears after five minutes. These session figures stay local, in `session.json` next to the Kikimeter history. A session starts over after 30 minutes without a combat or game line; the drop counter (fights since the last pickup) is kept between launches, and only counts what the game wrote while WakFocus was running.

## Monstres et Donjon

The « Monstres et donjon » button in the Kikimeter header expands or collapses a panel below the player statistics. Its Monstres tab shows AI fighters during combat; Donjon shows the detected dungeon or a manually selected one. The panel opens at the height of its contents, up to screen height; drag the thin line at its bottom or use the arrow keys to set a remembered maximum height (the panel still shrinks to shorter contents), and double-click the line to remove that maximum. Resistance, PA, PM and attack elements use pictograms. Each monster has its picture beside its sheet: from Ankama's Wakfu encyclopedia (static.ankama.com), else stratfu.fr, else the bundled strategy portrait, else its initial. Detection shares the Kikimeter log watcher and therefore requires Kikimeter's log monitoring. « Actualiser » fetches the catalog from stratfu.fr at any time; the automatic background check runs at most once per 24 h (last check stored in the app data, not at every launch); the bundled catalog works offline and a failed refresh keeps the last valid copy. Combat logs stay local.

Stratfu-derived images and data are reused with the author's agreement; provenance and the MIT notice are in [`apps/desktop/THIRD_PARTY_ASSETS.md`](../apps/desktop/THIRD_PARTY_ASSETS.md).
