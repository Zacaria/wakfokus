# Developing WakFocus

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

The Tauri process bootstraps the shared Rust runtime (`wakfocus-core` + platform crates) and renders the UI through the bundled Svelte/shadcn frontend.

## Development notes

- The Tauri app ships independent `main`, `notify`, `kikimeter`, and `kikimeter-handle` windows. They talk to the same local runtime over Tauri commands/events.
- Install Node.js 18+ and pnpm (`corepack enable pnpm`) before running UI commands. Rust 1.78+ is required for the backend crates.
- All user-facing toggles persist to `~/.wakfocus/config.json` (or the macOS Application Support path) and migrate the legacy `.properties` file on first launch.
- The legacy Java artifacts are **not** part of the build; keep them untouched unless you need to refresh reference screenshots/specs.

## Packaging

Tauri's bundler generates signed `.app` bundles and Windows installers from a single command:

```bash
cd apps/desktop
# Create production bundles for macOS + Windows
pnpm tauri build
```

The build artefacts land under `target/release/bundle/` (MSI, NSIS, `.app`, DMG). Follow Apple's notarisation/codesign process on the generated `.app` if you plan to distribute outside of the local machine.

### Deployment checklist

- [ ] `pnpm tauri build` succeeds for every target OS.
- [ ] macOS bundle signed/notarised if shipping to other machines.
- [ ] Windows MSI verified in a VM before publishing.
- [ ] `README.md` and release notes updated with any behaviour changes.

## README visuals

The README images are captures of the real Svelte frontend on a fictional Tauri backend (`docs/ux/tools/mock-tauri.mjs`, shared with the UX audit). To refresh them:

```bash
# 1. Replay a fight for the GIF, with fictional names, 2x faster
cargo run -p wakfocus-combat-meter --example face_replay -- crates/combat-meter/tests/fixtures/replayed-fight.log apps/desktop/public/replay.json 350
node docs/img/tools/fictional-replay.mjs apps/desktop/public/replay.json 2
# 2. Serve the frontend (another terminal), then capture, compose and encode (Playwright + Chromium + ffmpeg)
(cd apps/desktop && pnpm dev)
SECONDS_CLIP=36 node docs/img/tools/capture.mjs <rawdir>
node docs/img/tools/compose.mjs <rawdir> docs/img
node docs/img/tools/make-gif.mjs <rawdir> docs/img/demo.gif 2.5  # 5x in the GIF
```

Set `PW_MODULE` to a Playwright `index.mjs` and `CHROMIUM` to a Chromium binary when they are not the defaults.
