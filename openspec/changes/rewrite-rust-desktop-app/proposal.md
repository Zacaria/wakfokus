## Why
The current WakFocus client is a Windows-only JavaFX desktop app that relies on JNA to read Win32 windows and display Java notifications. The user now wants a full rewrite in Rust that keeps the "your turn" automation but runs natively on both Windows and macOS. We need an approved plan before replacing the stack so that:
- The focus-monitoring heuristics survive the port (timeline button detection, character tracking, end-of-turn detection).
- We modernize the UI/notification shell to a cross-platform toolkit without losing transparency, custom chrome, or the `.wakfocus` preference file semantics.
- We define how OS-specific capture hooks work on each platform, how packaging/delivery will function, and how we phase out the Java build.

## What Changes
- Stand up a Rust workspace with a shared `wakfocus-core` crate (turn detection logic), OS shims (`wakfocus-platform-win`, `wakfocus-platform-mac`), and a GUI binary crate using `iced` for chromeless UI + pop-up notifications.
- Implement cross-platform screen capture + pixel heuristics that reproduce the Java colour rules and rely on async tasks (Tokio) instead of executor threads. Windows uses `windows` crate for DWM/BitBlt; macOS uses CoreGraphics APIs (via `core-graphics` and `objc` crates).
- Replace dorkbox notifications with in-app pop-ups rendered by the Rust UI plus native focus/activation calls per OS. Keep `.wakfocus/config.json` (JSON superset of the original properties) plus drop-in audio override support.
- Provide packaging/build instructions for both macOS (.app bundle + notarization-ready) and Windows (.msi or exe) plus a migration path for Java users.

## Impact
- Large rewrite touching every capability; existing Java build becomes legacy once Rust parity is verified.
- Requires new runtime dependencies (`tokio`, `iced`, `cpal/rodio`, `notify-rust`/Win toast) and OS entitlements (Screen Recording on macOS).
- Users gain macOS support and improved performance/responsiveness but will need to reinstall using the new bundles.
