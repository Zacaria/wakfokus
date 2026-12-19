## ADDED Requirements

### Requirement: Dungeon and monster overlays

The desktop application SHALL provide Monstres and Donjon overlays that follow the existing Wakfu foreground visibility behavior without changing Kikimeter behavior.

#### Scenario: Fight detected
- **WHEN** the existing combat log watcher receives AI fighter and phase messages
- **THEN** the application identifies the best matching dungeon and displays the current monsters and their scaled statistics

#### Scenario: Manual selection
- **WHEN** a player selects a dungeon or returns to automatic detection
- **THEN** the Donjon overlay displays the selected or detected strategies respectively

### Requirement: Offline strategy catalog

The application SHALL use an embedded catalog when no valid local catalog exists and SHALL retain the previous valid catalog if refresh fails.

#### Scenario: Successful update
- **WHEN** a valid refreshed version, generation timestamp or content differs
- **THEN** the application atomically saves the new catalog and reports the update

#### Scenario: Refresh failure
- **WHEN** the version or catalog fetch fails or the catalog is invalid
- **THEN** the previous catalog remains available and the overlay reports that it was kept

### Requirement: Reproducible replay

The overlays SHALL provide demo and replay modes backed by a fixture generated using the real combat parser and detector.

#### Scenario: Womewo fixture
- **WHEN** the Womewo fixture is replayed
- **THEN** the detector selects Womewo despite unrelated fighters and the replay can be loaded in both overlays
