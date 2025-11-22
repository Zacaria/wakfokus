## ADDED Requirements
### Requirement: Profile management UI
The desktop UI MUST provide a profiles area to create, save, load, and delete named detection profiles with overwrite protection.

#### Scenario: Save and overwrite confirmation
- **GIVEN** a profile named "macro-map" exists
- **WHEN** the user saves changes to "macro-map"
- **THEN** the UI asks for confirmation before overwriting and persists the updated settings.

#### Scenario: Load profile
- **GIVEN** profiles "default" and "aggressive" exist
- **WHEN** the user selects "aggressive" and confirms
- **THEN** the UI marks it active and applies its settings immediately.

### Requirement: Expose PASS Match Threshold control
The UI MUST expose the PASS template similarity threshold (“Match Threshold”) as an adjustable control tied to the active profile.

#### Scenario: Tune Match Threshold
- **GIVEN** a profile is active
- **WHEN** the user changes the Match Threshold via slider/input
- **THEN** the new value saves to that profile and is sent to the runtime for subsequent detection.
