## 1. HUD Window Infrastructure
- [ ] 1.1 Add an always-on-top iced window (or native view) that launches when automatic focus is enabled and closes otherwise.
- [ ] 1.2 Render the character name/turn state in the HUD at 50% opacity and add a drag handle region to move it.

## 2. Focus Integration
- [ ] 2.1 Wire the HUD’s button/area to call `platform.focus_window` for the currently highlighted handle without showing the main window.
- [ ] 2.2 Subscribe the HUD to runtime turn events so it updates whenever the active player changes.

## 3. Validation
- [ ] 3.1 Run `cargo check` (workspace) and manual smoke-test the HUD (dragging, visibility toggle, focus handoff).
