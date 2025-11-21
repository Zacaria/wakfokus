## 1. Bootstrap Tauri Workspace
- [x] 1.1 Replace `apps/desktop` with a Tauri project (`src-tauri`, `web`, `tauri.conf.json`) that embeds `wakfocus-core`, `wakfocus-platform-*`, and `wakfocus-audio` and wires them into shared `State`.
- [x] 1.2 Port the existing CLI flags + permission checks (e.g., `--check-permission`, macOS prompts) into the Tauri bootstrap code so behaviour matches the iced binary when launched from Finder/Explorer.

## 2. Settings UI Parity
- [x] 2.1 Rebuild the 500×620 settings window in the frontend (Svelte/TypeScript) with the same layout, copy, and controls (checkboxes, dropdowns, tabs, status banners, Gearfu link).
- [x] 2.2 Implement Tauri commands for every toggle/action (config mutations, Gearfu link, theme/position pickers) and ensure the frontend state stays in sync when commands resolve.
- [x] 2.3 Surface runtime snapshots + logs by subscribing to backend events, showing permission banners and multi-window status just like the iced UI.
- [x] 2.4 Introduce shadcn-svelte components (Switch, Checkbox, Select, Toast, Tabs) for the UI chrome, customize their theming to match WakFocus, and document how to add future components via `pnpm shadcn add`.

## 3. Notification Overlay & Audio
- [x] 3.1 Add a transparent always-on-top notification window in Tauri that renders the same “turn start/end” cards with CSS animations and receives events from the backend.
- [x] 3.2 Trigger audio playback + optional focus via backend hooks when notifications fire, and expose success/failure back to the frontend so users get feedback if permissions block the action.

## 4. Packaging & Tooling Updates
- [x] 4.1 Configure `tauri.conf.json` for macOS + Windows identifiers, entitlements, and icons, replacing the legacy bundle scripts with documented `tauri build` commands.
- [x] 4.2 Update README/dev docs with new prerequisites (Node, pnpm), dev workflow (`pnpm tauri dev`), and distribution steps for both OSes.

## 5. Validation
- [x] 5.1 Run `pnpm tauri dev` on macOS and Windows (or CI matrix) to verify toggles, permission banners, notification overlay, audio, and focus integrations behave like the iced build; attach screenshots or notes before requesting approval.
