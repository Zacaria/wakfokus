## ADDED Requirements

### Requirement: Dungeon and monster overlays

The desktop application SHALL provide a collapsible panel in the Kikimeter, following its visual style and foreground visibility without changing existing combat metrics or controls.

#### Scenario: Expand and collapse
- **WHEN** the player activates the Kikimeter header panel button
- **THEN** the panel expands or collapses below the player statistics
- **AND** the window height follows its content

#### Scenario: Monster pictograms
- **WHEN** a monster sheet is shown
- **THEN** resistances, PA, PM and known attack elements are represented by pictograms with their values

#### Scenario: Panel height
- **WHEN** the panel expands
- **THEN** it fits its content up to the available screen height and scrolls only beyond that limit
- **AND** its bottom grip supports a remembered pointer or keyboard height and double-click restores automatic sizing

#### Scenario: Monster picture
- **WHEN** a monster sheet is shown
- **THEN** its picture appears beside its name, loaded from Ankama's encyclopedia, else stratfu.fr, else the bundled strategy portrait
- **AND** a monster with no loadable picture shows its initial instead

#### Scenario: Panel tabs
- **WHEN** the panel is expanded
- **THEN** Monstres and Donjon tabs are available

#### Scenario: Indexed monster
- **WHEN** a monster appears in Stratfu's index
- **THEN** its sheet is available regardless of dungeon membership.

#### Scenario: Fight detected
- **WHEN** the existing combat log watcher receives AI fighter and phase messages
- **THEN** the application identifies the best matching dungeon and displays the current monsters and their scaled statistics

#### Scenario: Manual selection
- **WHEN** a player selects a dungeon or returns to automatic detection
- **THEN** the Donjon tab displays the selected or detected strategies respectively

### Requirement: Offline strategy catalog

The application SHALL use an embedded catalog when no valid local catalog exists and SHALL retain the previous valid catalog if refresh fails.

#### Scenario: Successful update
- **WHEN** a valid refreshed version, generation timestamp or content differs
- **THEN** the application atomically saves the new catalog and reports the update

#### Scenario: Refresh failure
- **WHEN** the version or catalog fetch fails or the catalog is invalid
- **THEN** the previous catalog remains available and the overlay reports that it was kept

### Requirement: Reproducible replay

The panel SHALL provide demo and replay modes backed by a fixture generated using the real combat parser and detector.

#### Scenario: Womewo fixture
- **WHEN** the Womewo fixture is replayed
- **THEN** the detector selects Womewo despite unrelated fighters and the replay can be loaded in the Kikimeter panel
