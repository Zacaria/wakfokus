# WakFocus (Rust)

This workspace hosts the cross-platform WakFocus rewrite built in Rust. The legacy Java client still lives under `reference/java-app/` solely as a behaviour reference.

## Workspace layout

- `apps/desktop` – Tauri desktop shell (Rust backend + Svelte/shadcn frontend) that renders the frameless settings window and notification overlay.
- `crates/core` – shared runtime (config, heuristics, async polling) reused by every platform.
- `crates/combat-meter` – local-only Wakfu log tailing and deterministic direct-metric aggregation.
- `crates/platform-win` / `crates/platform-mac` – low-level bindings per OS.
- `crates/audio` – rodio-based playback for bundled/custom notification sounds.
- `openspec/` – specs, proposals, and tasks that describe the desired behaviour.
- `reference/java-app/` – copy of the original Java sources (not built or shipped).

## Getting started

```bash
# Install dependencies
cd apps/desktop
pnpm install

# Launch the desktop shell with hot reload
pnpm tauri dev
```

The Tauri process bootstraps the shared Rust runtime (`wakfocus-core` + platform crates) and renders the UI through the bundled Svelte/shadcn frontend. Player-turn notifications and Kikimeter use independent always-on-top windows; toggles, dropdowns, and diagnostics live inside the main settings window.

## Kikimeter direct-metric slice

Open Kikimeter from the main settings window. It discovers the local Wakfu log automatically on supported installations, or accepts an explicit log path from its options panel. The compact overlay exposes damage dealt, damage received, healing, and shields, with persistent opacity, scale, position, and click-through preferences. Click-through mode keeps a separate 30 × 30 move/recovery handle available.

Each player's head uses the sex and hair/skin colours selected in that character's appearance dialog in Statistics; Auto and class colours use the class defaults. Each player's head reacts to the fight for about two seconds: a grin on a kill, sweat when hit, hearts when healed, a wink when healing someone, rage on Berserk, tears on KO. A KO or Berserk player keeps a looping sad or angry head until they act again or get healed. The reactions come from the same log lines as the metrics; the images are pre-rendered (`tools/kikimeter-faces/`). To watch a replayed fight, run `cargo run -p wakfocus-combat-meter --example face_replay -- crates/combat-meter/tests/fixtures/replayed-fight.log apps/desktop/public/replay.json 350` and open `?window=kikimeter&demo&replay=/replay.json` in `pnpm dev`.

Combat logs and derived encounter metrics remain inside the desktop process: the watcher reads appended lines locally and only sends structured snapshots to the app's own Tauri webviews. Raw log lines are neither persisted by Kikimeter nor sent over the network.

This is the verified **direct-metric slice**, not the advertised full Amaliassistant-parity release. Summons announced in the log (« invoque ») are credited to their owner; XP/progress, loot, and the remaining parity matrix stay behind the release gate in `openspec/changes/revitalize-wakfocus-companion/tasks.md`.

## Monstres et Donjon

The « Monstres et donjon » button in the Kikimeter header expands or collapses a panel below the player statistics. Its Monstres tab shows AI fighters during combat; Donjon shows the detected dungeon or a manually selected one. The panel opens at the height of its contents, up to screen height; drag the thin line at its bottom or use the arrow keys to set a remembered maximum height (the panel still shrinks to shorter contents), and double-click the line to remove that maximum. Resistance, PA, PM and attack elements use pictograms. Each monster has its picture beside its sheet: from Ankama's Wakfu encyclopedia (static.ankama.com), else stratfu.fr, else the bundled strategy portrait, else its initial. Detection shares the Kikimeter log watcher and therefore requires Kikimeter's log monitoring. « Actualiser » fetches the catalog from stratfu.fr at any time; the automatic background check runs at most once per 24 h (last check stored in the app data, not at every launch); the bundled catalog works offline and a failed refresh keeps the last valid copy. Combat logs stay local. Asset and data provenance: [`apps/desktop/THIRD_PARTY_ASSETS.md`](apps/desktop/THIRD_PARTY_ASSETS.md).

## Development notes

- The Tauri app ships independent `main`, `notify`, `kikimeter`, and `kikimeter-handle` windows. They talk to the same local runtime over Tauri commands/events.
- Install Node.js 18+ and pnpm (`corepack enable pnpm`) before running UI commands. Rust 1.78+ is required for the backend crates.
- All user-facing toggles persist to `~/.wakfocus/config.json` (or the macOS Application Support path) and migrate the legacy `.properties` file on first launch.
- The legacy Java artifacts are **not** part of the build; keep them untouched unless you need to refresh reference screenshots/specs.

## Packaging

Tauri's bundler now generates signed `.app` bundles and Windows installers from a single command:

```bash
cd apps/desktop
# Create production bundles for macOS + Windows
pnpm tauri build
```

The build artefacts land under `target/release/bundle/` (MSI, NSIS, `.app`, DMG). Follow Apple's notarisation/codesign process on the generated `.app` if you plan to distribute outside of the local machine. Stratfu-derived images and data are reused with the author's agreement; provenance and the MIT notice are in `apps/desktop/THIRD_PARTY_ASSETS.md`.

### Deployment checklist

- [ ] `pnpm tauri build` succeeds for every target OS.
- [ ] macOS bundle signed/notarised if shipping to other machines.
- [ ] Windows MSI verified in a VM before publishing.
- [ ] `README.md` and release notes updated with any behaviour changes.
