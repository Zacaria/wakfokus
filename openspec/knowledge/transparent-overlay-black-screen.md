# Transparent calibration overlay paints a black screen

## Problem
When opening the calibration overlay (Tauri window), the entire screen appeared black, and captures picked up the black surface instead of the underlying game, even though transparency was enabled.

## Root cause
- The overlay window was created in fullscreen mode. On macOS, a frameless fullscreen window can reserve its own layer/display space, effectively covering underlying windows with a black surface despite `transparent: true`.
- The overlay root element (`#app`) didn’t explicitly apply the transparent class, so root-level styles could still render a solid background in some cases.

## Fix
1) **Avoid fullscreen for transparent overlays**  
   Create the calibrator window as maximized/resizable (not fullscreen) while keeping `transparent: true` and `alwaysOnTop: true`. This lets the OS composite underlying windows instead of allocating a dedicated fullscreen layer.  
   - Implementation: `apps/desktop/src/lib/api.ts` — set `maximized: true`, `fullscreen: false`, `resizable: true`, keep `transparent: true`, `alwaysOnTop: true`.

2) **Apply transparency to all root nodes**  
   Add the `overlay-window` class to `html`, `body`, and the `#app` root, and set each to `background-color: transparent`. This prevents any default background paint in the webview surface.  
   - Implementation: `apps/desktop/src/main.ts` (adds class to root element) and `apps/desktop/src/app.css` (transparent backgrounds for `html.overlay-window`, `body.overlay-window`, `#app.overlay-window`).

## Validation checklist
- Open calibrator: background remains transparent; underlying game/window remains visible.
- Capture preview shows the underlying content (not the overlay).
- Switching to terminal/other windows still captures whichever window is behind.

## Reuse
Use the same pattern for any future transparent overlays: avoid fullscreen, prefer maximized/positioned transparent windows, and ensure all root DOM nodes inherit explicit transparency.***
