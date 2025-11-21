## Why
- The iced UI shell blocks refinements the user wants (modern visuals, HTML-level layout control, easier localization) and makes future widget work slow because every interaction has to be rebuilt in Rust.
- The notification overlay is tightly coupled to the iced window; adding richer animations or positioning requires low-level graphics work on each OS.
- Packaging/signing work duplicates what Tauri already handles (multi-window UI, permissions prompts, bundling, updater plumbing). Moving to Tauri standardizes on a well-supported toolchain and lets us keep the Rust runtime.

## What Changes
- Replace `apps/desktop` with a Tauri application: `src-tauri/` hosts the Rust backend (embedding `wakfocus-core`, `wakfocus-platform-*`, and `wakfocus-audio`) while `web/` hosts a Vite-powered frontend (Svelte + shadcn-svelte kit) for the settings surface.
- Rebuild the settings window in HTML/CSS to match the existing 500×620 layout, reusing the same copy/options, composing controls from shadcn UI components, and drive it via Tauri commands (`get_config`, `set_toggle`, `request_focus`, etc.).
- Emit runtime events (permission state, window snapshots, turn notifications) from the Rust runtime to the webview via `AppHandle::emit_all`, and maintain a lightweight store on the frontend that reacts to those pushes.
- Implement an always-on-top notification window as a second Tauri webview (frameless, transparent) that renders pop-ups and plays audio through backend commands instead of iced widgets.
- Adopt Tauri’s bundler + permission model for macOS and Windows builds, replacing the bespoke bundle scripts and documenting the new workflows in README/tasks.

## Impact
- Introduces Node/Vite build tooling for the frontend plus new Rust dependencies (`tauri`, `tauri-plugin-window-state`, `tauri-plugin-dialog`, etc.).
- Requires updating specs and future work items that referenced “iced” so contributors follow the new architecture.
- Packaging, CI, and local dev commands change (`tauri dev`, `tauri build`); contributors will need the Tauri prerequisites (Rust stable, Node LTS, pnpm or npm).
- Cross-window orchestration (settings + notification overlay) must be carefully validated so we do not regress focus toggles or permission banners.
