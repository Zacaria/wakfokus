## ADDED Requirements
### Requirement: Frameless Window Layout
The desktop UI MUST present a 500×620px frameless JavaFX stage that uses the illustrated assets and supports drag/minimize/close interactions.

#### Scenario: Custom header chrome
- **GIVEN** WakFocusUI starts `MainView`
- **WHEN** the window renders
- **THEN** a transparent stage hosts a background image (`NP-window-1.png`) plus a header containing the WakFocus logo, gold title text, and custom `_` / `X` buttons that minimize or shut down the app (including `FocusService.stopRunning`, `NotificationService.shutdown`, and `WAVPlayer.stop()`).

#### Scenario: Drag and opacity feedback
- **GIVEN** the user clicks anywhere on the header band
- **WHEN** they drag the mouse
- **THEN** the stage repositions based on the delta so the frameless UI can be moved around the desktop.

### Requirement: Toggle Controls
The settings page MUST expose four checkboxes whose state mirrors (and mutates) the notification flags immediately.

#### Scenario: Checkbox interactions
- **GIVEN** the user clicks "Activer les notifications de début de tour" (or any other checkbox)
- **WHEN** the handler runs
- **THEN** it calls the corresponding `NotificationService.toggle*` method, swaps the checkbox sprite (`checkbox_unchecked.png`/`checkbox_checked.png`), updates text color, and persists the value so the checkbox default matches the saved preference on the next launch.

### Requirement: Dropdown Selections
The UI MUST offer dropdowns for notification position and theme whose default selections mirror persisted values and push updates back to the service.

#### Scenario: Notification position change
- **GIVEN** the ComboBox labeled "Position de la pop up de notification" is displayed
- **WHEN** the user picks "En haut à droite" (for example)
- **THEN** the selection object exposes the mapped `dorkbox.notify.Position`, `NotificationService.setPosition` is invoked, and the config file immediately records the new enum.

#### Scenario: Theme change
- **GIVEN** the ComboBox labeled "Thême à appliquer aux notifications" is displayed
- **WHEN** the user switches from dark to light theme
- **THEN** the selection triggers `NotificationService.setTheme`, which persists the new `ThemeEnum` and influences the next notification’s theme object.

### Requirement: Sound Selector
Users MUST be able to load a custom `.wav` file for notifications through the UI.

#### Scenario: Import custom sound
- **GIVEN** the "Changer le son de la notification" row is visible
- **WHEN** the user clicks the "Changer" button and selects a `.wav`
- **THEN** the app copies the file to `%USERPROFILE%/.wakfocus/sounds/custom_notification.wav`, creating directories as needed and overwriting any previous file, so subsequent notifications use it (see `notification-delivery`).

### Requirement: Footer Content
The page MUST provide the Gearfu promotional link and the Ankama disclaimer present in the current build.

#### Scenario: External link
- **GIVEN** the row containing the Gearfu logo and hyperlink is displayed
- **WHEN** the user clicks the hyperlink
- **THEN** a background thread opens `https://naquos.github.io/Gearfu` in the default browser without blocking the JavaFX thread.

#### Scenario: Legal disclaimer
- **GIVEN** the settings view is shown
- **WHEN** the user scrolls to the bottom
- **THEN** they see the static labels clarifying that WakFocus is an unofficial helper and that Wakfu is owned by Ankama.
