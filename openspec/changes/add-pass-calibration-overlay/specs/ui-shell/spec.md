## ADDED Requirements
### Requirement: Region Calibration Overlay
The desktop UI MUST provide a calibration overlay that lets users drag/resize a capture region, preview the pixels, and save the values without code changes.

#### Scenario: Launch and adjust
- **GIVEN** the user clicks “Calibrate detection region” in the main UI
- **WHEN** the calibration overlay opens
- **THEN** a draggable/resizable rectangle is shown over the game area, numeric inputs mirror its x/y/width/height, and moving/resizing updates a live preview.

#### Scenario: Save calibration
- **GIVEN** the rectangle is positioned over the target icon
- **WHEN** the user saves
- **THEN** the UI writes the region to config, emits the new values to the runtime, and future runs use the saved region until reset.

### Requirement: Export of Region Values
The UI MUST make it easy to capture/share the calibrated region values.

#### Scenario: Copy/export
- **GIVEN** a region is set
- **WHEN** the user clicks “Copy values” (or equivalent)
- **THEN** the x/y/width/height are copied or displayed so they can be shared/debugged.
