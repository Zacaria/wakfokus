## ADDED Requirements
### Requirement: Player-name calibration via overlay
The calibration overlay MUST let the user select and adjust a capture region for the player-name label above the PASS button alongside the existing PASS region.

#### Scenario: Switch calibration target
- **GIVEN** the calibration overlay is open
- **WHEN** the user chooses to edit the player-name zone
- **THEN** a draggable/resizable box appears for that target over the Wakfu window without losing the PASS region values.

### Requirement: Save and reset player-name region
The UI MUST save the calibrated player-name region into config and allow resetting it to the default computed box.

#### Scenario: Save player-name calibration
- **GIVEN** the player-name box is positioned over the label
- **WHEN** the user saves
- **THEN** the config persists the player-name region and the runtime reloads it immediately.

#### Scenario: Reset player-name calibration
- **GIVEN** a custom player-name region exists
- **WHEN** the user resets calibration
- **THEN** both the player-name region and preview revert to the auto-computed defaults.

### Requirement: Live preview for name capture
The calibration overlay MUST show a live preview of the player-name capture region so users can confirm the text is readable for OCR.

#### Scenario: Preview updates with box movement
- **GIVEN** the user drags or resizes the player-name box
- **WHEN** the box stops moving
- **THEN** the preview refreshes with the new crop so the user can judge readability.
