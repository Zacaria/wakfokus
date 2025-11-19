# WakFocus (Rust)

This workspace hosts the cross-platform WakFocus rewrite built in Rust. The legacy Java client still lives under `reference/java-app/` solely as a behaviour reference.

## Workspace layout

- `apps/desktop` – iced-based UI binary that renders the frameless settings window and in-app notifications.
- `crates/core` – shared runtime (config, heuristics, async polling) reused by every platform.
- `crates/platform-win` / `crates/platform-mac` – low-level bindings per OS.
- `crates/audio` – rodio-based playback for bundled/custom notification sounds.
- `openspec/` – specs, proposals, and tasks that describe the desired behaviour.
- `reference/java-app/` – copy of the original Java sources (not built or shipped).

## Getting started

```bash
# Run from repo root
cargo run -p wakfocus-desktop
```

The binary spawns the background focus runtime automatically and surfaces events inside the iced UI. Player-turn notifications can optionally focus the game window and play audio; enable/disable these behaviours via the checkboxes.

## Development notes

- The project targets both Windows and macOS. macOS platform bindings currently stub out window enumeration/capture until permissions and AX hooks are implemented.
- All user-facing toggles persist to `~/.wakfocus/config.json` (or the macOS Application Support path) and migrate the legacy `.properties` file on first launch.
- The legacy Java artifacts are **not** part of the build; keep them untouched unless you need to refresh reference screenshots/specs.

## macOS app bundle

For proper macOS permissions (Screen Recording / Accessibility) and a first-class Dock app, build the `.app` bundle instead of running from the terminal:

```bash
# From repo root
./bundle/macos/create_app.sh
open dist/mac/WakFocus.app
```

The script builds the release binary if needed and assembles `dist/mac/WakFocus.app` with the correct metadata and entitlements.

## Packaging

### macOS (.app bundle)

1. Build the release binary:
   ```bash
   cargo build -p wakfocus-desktop --release
   ```
2. Run the helper script to stage an `.app` bundle:
   ```bash
   ./bundle/macos/create_app.sh
   ```
   The bundle is created under `dist/mac/WakFocus.app`. The script copies the `wakfocus-desktop` binary, assets, and generates `Info.plist` + entitlement files.
3. Sign and notarize (optional but recommended before distribution):
   ```bash
   codesign --deep --force --options=runtime --entitlements dist/mac/WakFocus.app/Contents/Resources/entitlements.plist \
       -s "Developer ID Application: YOUR NAME (TEAMID)" dist/mac/WakFocus.app
   xcrun notarytool submit dist/mac/WakFocus.zip --keychain-profile "AC_PROFILE" --wait
   ```
4. Zip the bundle for distribution:
   ```bash
   cd dist/mac && zip -r WakFocus-macos.zip WakFocus.app
   ```

### Windows (folder + installer)

1. Build the release binary:
   ```powershell
   cargo build -p wakfocus-desktop --release
   ```
2. Stage the installer folder (binary + assets):
   ```powershell
   .\bundle\win\create_installer.ps1
   ```
   Files are placed under `dist\windows\WakFocus\`.
3. Optional: wrap the folder using your preferred installer tool (e.g., `cargo wix`, Inno Setup, MSIX).

### Deployment checklist

- [ ] macOS bundle copied, signed, and zipped.
- [ ] Windows build staged and installer generated.
- [ ] `README.md` version/platform sections updated.
- [ ] `target/release` binaries validated locally before uploading.
