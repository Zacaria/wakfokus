# Auto Focus MacOS Investigation — 2025-11-19

## Summary
- Automatic focus switching between multiple Wakfu macOS clients fails when the app already has one window focused.
- Each Wakfu client runs as a separate Java process and only exposes a single Accessibility window at any time.
- Accessibility-based focus (`AXRaise`, `AXFocusedWindow`) succeeds per process but cannot switch to a different client.
- Process activation via `NSRunningApplication::activateWithOptions` does not bring the other client to the front either; macOS keeps the current client active.
- Simulating title-bar clicks would require visibly moving the cursor, which is not acceptable.

## Timeline & Findings
1. `just` recipe indentation fixed (unrelated).
2. Added logging in desktop app (`wakfocus_desktop`) to distinguish manual vs. automatic focus requests.
3. Implemented geometry-based AX window matching and extra diagnostics in `wakfocus_platform_mac`.
4. Added per-request activation of the target PID via `NSRunningApplication::activateWithOptions`.
5. Confirmed via `ps -eo pid,command | grep WakfuClient` that multiple Wakfu clients run as distinct Java processes (different PIDs).
6. Despite activation + AX focus, logs show auto-focus always targets `handle=123454` because the runtime only emits turn events for that handle; UI proves turn detection works, so focus requests for other handles happen but macOS exposes only one window per process.
7. Simulated mouse click fallback rejected due to visible cursor movement requirement.

## Constraints / Outstanding
- macOS Accessibility only sees one AX window per Wakfu process, so we cannot raise a different client via AX with the current data.
- NSRunningApplication activation brings the target PID to the foreground but does not flip to another Wakfu window (likely because each PID already regards its own window as “main”).
- Without cooperation from Wakfu (exposing multiple windows via AX or providing an automation hook) or macOS (allowing background window activation without user interaction), we currently lack a reliable way to force focus between multiple Wakfu clients.

## Next Ideas (Unimplemented)
- Inspect full AX tree per PID to see if `AXAllWindows` includes hidden windows that could be matched by title.
- Use AppleScript/NSWorkspace to activate specific PIDs if they have distinct bundle IDs.
- Request Wakfu support for focus control or expose a custom API/socket to direct focus.
