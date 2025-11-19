# Design: Rust Cross-Platform WakFocus

## Goals
- Preserve the gameplay heuristics/specs from `add-wakfocus-spec` while making the runtime OS-agnostic.
- Share as much logic as possible between Windows/macOS (capture scheduling, detection pipeline, settings persistence, notification flow).
- Keep build + packaging reproducible for both platforms.

## Architecture Overview
```
wakfocus-rs/ (Cargo workspace)
├── crates/
│   ├── core/                 # wakfocus-core: game window discovery, heuristics, config I/O
│   ├── platform-win/         # windows-only FFI (HWND discovery, BitBlt capture, SetForegroundWindow)
│   ├── platform-mac/         # macOS-only APIs (CGWindowList, AXUIElement focus)
│   ├── notify/               # shared notification styling + animations built on iced overlays
│   └── audio/                # audio playback via rodio using cpAL backends
└── apps/
    └── desktop/              # iced-based GUI binary + background tokio runtime
```

- `wakfocus-core` defines traits (`WindowSurface`, `CaptureSession`, `FocusController`) implemented by each platform crate. The crate also owns the timeline/PA-PM colour rules and detection state machine so we avoid code divergence.
- `platform-win` wraps `windows` crate bindings (User32/GDI32) similar to existing JNA usage. `platform-mac` uses `core-graphics`, `core-foundation`, and `accessibility` crates to read window titles and capture images.
- The GUI binary embeds `iced` for the frameless settings window + notifications overlay. The same binary also spawns async tasks for monitoring and uses a channel to forward `TurnEvent`s to the UI + notification subsystem.
- Notifications are custom `iced` layers that animate in/out on both OSes. To focus the Wakfu window we call platform-specific code (SetForegroundWindow / AXUIElementPerformAction).
- Config is stored as JSON at `%USERPROFILE%/.wakfocus/config.json` or `~/Library/Application Support/WakFocus/config.json` (macOS). We include migration logic that reads the legacy `.properties` file if found and writes JSON.

## Concurrency Model
- `tokio` runtime drives periodic polling at 200 ms using `tokio::time::interval`.
- Each poll collects window handles via platform trait, updates a `HashMap<WindowId, TurnState>`, runs detection heuristics, and emits events through `tokio::sync::broadcast::Sender`.
- UI subscribes via `iced` `subscription::channel` to receive `TurnEvent`s and update indicators while scheduling notifications.

## Screen Capture Strategy
- Windows: `platform-win` uses `BitBlt` into a `DIB` mapped into Rust `Vec<u8>`; data is reused by `core` for colour scanning (converted to BGRA -> linear). Implementation mirrors existing `ScreenCaptureService` but moves buffer reuse inside `CaptureSession` struct.
- macOS: Use `CGWindowListCreateImage` with a rectangular crop. Because API returns ARGB, we map to the same buffer layout so heuristics remain identical. We request Screen Recording permission on first launch and gate detection until granted.

## UI Strategy
- `iced` custom theme replicates transparent background with curved edges. We host background PNG assets from `assets/`.
- Header area implements drag events using `iced::mouse::Event::ButtonPressed` etc. Buttons call commands to minimize (Windows) or hide (macOS) while close triggers graceful shutdown.
- Checkboxes/Dropdowns use the same labels as Java build; combos are backed by `enum`s. "Gearfu" link spawns `open::that` on a background task.
- Sound chooser uses OS-native file dialog via `rfd` crate (works on Windows/macOS) and copies `.wav` into config dir via `tokio::fs`.

## Packaging
- Build scripts produce:
  - Windows: `cargo wix` or `msi` bundler for 64-bit exe, bundling `assets/` and `.wav` default. We also ship VC runtime via `vcruntime140` requirement.
  - macOS: `cargo bundle` (via `cargo-bundle`) to produce `.app` with entitlements for Screen Recording + Accessibility. We document codesign/notarize steps.
- Both deliverables include README describing required permissions.

## Migration
- On first Rust launch, look for legacy `%USERPROFILE%/.wakfocus/config.properties`. If found, parse, translate to JSON, delete or archive old file.
- Custom audio file location remains `.wakfocus/sounds/custom_notification.wav` so users can copy existing file without changes.

## Risks / Open Questions
- macOS capture/perf: need to prototype to confirm CGWindowList capturing the game window works with high frequency.
- Accessibility prompts: focusing the Wakfu window on macOS may require enabling Accessibility permissions.
- Tauri vs Iced: we chose `iced` for single-language stack; if we later need web tech, we may revisit.
