1. [ ] Bootstrap a Cargo workspace with crates `wakfocus-core`, `wakfocus-platform-win`, `wakfocus-platform-mac`, `wakfocus-audio`, and `wakfocus-desktop` (iced GUI) plus shared assets.
2. [ ] Port the colour-rule heuristics and turn-state machine from Java into `wakfocus-core`, exposing async APIs and unit tests that validate detection on recorded fixtures.
3. [ ] Implement Windows platform bindings (window enumeration, BitBlt capture, SetForegroundWindow) via the `windows` crate and integrate with the core traits.
4. [ ] Implement macOS platform bindings (window discovery, CGWindowList capture, Accessibility focus calls) via `core-graphics`/`accessibility` crates, including permission prompts.
5. [ ] Build the iced-based UI shell replicating the existing controls (checkboxes, dropdowns, sound chooser, Gearfu link) and embed the background assets; wire it to config state.
6. [ ] Implement notification overlay + audio playback (rodio + custom `.wav` override) plus focus toggles, ensuring pop-ups animate without blocking the UI thread.
7. [ ] Add migration + persistence logic for `.wakfocus` folder (JSON config, sound copy) and ensure parity with legacy properties defaults.
8. [ ] Package and smoke-test both platforms (cargo bundle/wix), document required permissions, and add CI instructions for building releases.
9. [ ] Update docs/README to describe the new Rust app, build steps, and release deliverables.
