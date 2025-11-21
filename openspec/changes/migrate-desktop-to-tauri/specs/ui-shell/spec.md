## MODIFIED Requirements
### Requirement: Desktop UI Shell
The settings surface MUST be delivered by a Tauri webview (HTML/CSS/TypeScript) that reproduces the 500×620 chromeless layout, French copy, and control set from the iced build while talking to the Rust runtime only through Tauri commands and events.

#### Scenario: Drag + window chrome
- **GIVEN** the Tauri `main` window is created with `decorations=false`
- **WHEN** the user drags inside the header region marked with `data-tauri-drag-region`
- **THEN** the entire window moves smoothly on Windows and macOS, retaining the PNG background + rounded-corner mask rendered by CSS.

#### Scenario: Runtime command bridge
- **GIVEN** the user toggles focus/notification/audio checkboxes or selects dropdowns
- **WHEN** the frontend dispatches the corresponding `tauri::invoke` call (`set_toggle`, `set_notification_position`, `set_theme`, etc.)
- **THEN** the backend persists the change via `ConfigStore`, emits the updated snapshot back over `runtime_snapshot`, and the UI re-renders with the new values without a full refresh.

#### Scenario: shadcn component system
- **GIVEN** the frontend is composed from shadcn-svelte primitives (Switch, Checkbox, Select, Tabs)
- **WHEN** a contributor inspects or extends the UI
- **THEN** each control is built via the shared component tokens (no bespoke HTML copies), ensuring consistent focus rings/themes and making it possible to add future shadcn components through the documented generator script.

### Requirement: Sound Chooser & Gearfu Link
The UI MUST continue to expose the sound importer and Gearfu hyperlink exactly once per layout section, using Tauri APIs to perform native integrations.

#### Scenario: Sound chooser copies files
- **GIVEN** the user clicks the "Changer" button
- **WHEN** the frontend invokes the `dialog.open` plugin restricted to `.wav` files
- **THEN** the selected file path is passed to a backend command that copies it into the `.wakfocus` directory, and the frontend shows the success/failure toast emitted by the backend.

#### Scenario: Gearfu hyperlink
- **GIVEN** the "Gearfu - Trieur d'items" link is rendered as an HTML anchor
- **WHEN** it is clicked
- **THEN** the frontend calls the `shell_open` Tauri API (or a dedicated command) to launch `https://naquos.github.io/Gearfu` in the system browser without blocking the UI thread.

### Requirement: Status & Permission Indicators
The UI MUST keep surfacing monitoring state (active, paused, permission required) using the runtime snapshots emitted by the backend so users understand notification outcomes.

#### Scenario: Permission nag banner
- **GIVEN** the backend emits a `runtime_snapshot` payload with `permission=PermissionDenied(ScreenRecording)`
- **WHEN** the frontend store receives it
- **THEN** a banner appears with the same OS-specific instructions + "Ouvrir Préférences" CTA wired to a Tauri command; it disappears automatically when later payloads show `permission=Granted`.

#### Scenario: Multi-window indicator
- **GIVEN** multiple Wakfu instances are tracked and included in `runtime_snapshot.windows`
- **WHEN** the settings view is open
- **THEN** the window list renders inside the Logs tab (with last-turn timestamps) and refreshes whenever the backend pushes a new snapshot, ensuring parity with the iced UI.
