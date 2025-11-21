# Design: Tauri Desktop Shell

## Goals
- Keep `wakfocus-core` + platform crates untouched while swapping the iced UI for Tauri windows backed by a modern web frontend.
- Provide a clean command/event bridge so the frontend can mutate config, request focus/audio, and react to runtime updates without polling.
- Reuse existing notification/audio behaviour but render it via HTML/CSS in a dedicated window that Tauri keeps always-on-top.

## Architecture Overview
```
apps/desktop/
├── web/                 # Vite + Svelte UI (settings + notification components)
│   └── src/lib/        # shared stores/utilities (config store, event bus)
└── src-tauri/
    ├── main.rs         # tauri::Builder bootstrapping runtime + commands
    ├── tauri.conf.json # bundle + permissions config
    └── commands.rs     # `get_config`, `set_toggle`, `choose_sound`, `focus_window`, etc.
```

- `src-tauri/main.rs` embeds the shared runtime by calling `FocusRuntime::spawn` exactly like the iced binary. Handles + config stores are placed inside `tauri::State` so commands can access them.
- `tauri::Builder::setup` spawns a Tokio task that listens to the runtime event channel and emits the latest snapshots/turn events via `app_handle.emit_all("turn_event", payload)` and `app_handle.emit_all("runtime_snapshot", payload)`.
- Two windows are defined in `tauri.conf.json`: `main` (500×620, decorated false, `drag-region` header) and `notify` (frameless, transparent, always-on-top, hidden by default). The overlay loads a lightweight HTML page that simply listens for `turn_event` broadcasts.

## Command Surface
- **Config reads** – `get_config` returns `UserConfig + PermissionState + WindowSnapshot[]` so the frontend can hydrate on load.
- **Mutations** – `set_toggle`, `set_notification_position`, `set_theme`, `select_sound`, `open_gearfy`, etc., call into `ConfigStore`/platform helpers and emit updated snapshots back to the UI.
- **Runtime control** – `request_focus { window_handle }` proxies to the platform trait; responses (success/failure) are emitted as toast events for the UI.
- Tauri’s `dialog` plugin opens the native file picker for the sound importer. The backend copies the chosen file into `.wakfocus` to keep permission boundaries simple (frontend never touches disk directly).

## Frontend
- Built with Svelte + TypeScript and the shadcn-svelte component library (Radix primitives + Tailwind tokens) to match the existing chrome: header, tabs (Settings/Logs), toggles, dropdowns, log list.
- Shadcn's composable components (Switch, Checkbox, Select, Toast) provide consistent focus rings + dark theme styles while still allowing us to drop in the WakFocus background assets.
- An `eventBridge.ts` registers listeners for `runtime_snapshot`, `turn_event`, and `permission_state` events emitted by the backend, updating a global store (Svelte `writable`). Components subscribe to the store to stay reactive.
- Dragging uses `data-tauri-drag-region` on the header. Buttons call into generated `invoke` helpers that wrap each Tauri command.

## Notification Overlay Window
- The overlay window subscribes only to `turn_event` and `config` events. When a notification should appear, the backend emits `overlay.show` payload (player, type, expires_at, focus_enabled flag).
- The overlay component renders the same copy as before, animates via CSS transitions, and hides itself when there are no active notifications. Audio playback remains in Rust (`wakfocus-audio`) triggered by the backend simultaneously with the overlay event to avoid double-decoding from JS.

## Packaging & Tooling
- Local dev uses `pnpm dev` (Vite) alongside `tauri dev` so changes hot-reload inside the desktop window.
- `tauri.conf.json` declares app identifiers, icons, and permissions (macOS screen-recording entitlement, Windows focus). Build commands `pnpm tauri build` (or `cargo tauri build`) replace the hand-rolled `bundle/` scripts. We still keep helper scripts for copying entitlements if needed.

## Risks / Open Questions
- Ensure the notification overlay window can stay transparent + click-through except for its content; we may need the `tauri-plugin-window-state` or custom window flags.
- Need to verify macOS permission prompts still work when the runtime lives inside the Tauri process (they should, but we must surface the instructions through the frontend).
- Asset loading (PNG backgrounds, fonts) moves to the web bundle. Confirm licensing + bundler config for packaging those under `tauri.conf.json` `assets`.
