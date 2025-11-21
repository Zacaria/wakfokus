## ADDED Requirements
### Requirement: Custom Detection Regions
The runtime MUST accept optional custom detection region values from config and use them when present.

#### Scenario: Config override
- **GIVEN** `detection.pass_region` (x, y, width, height) exists in config
- **WHEN** the runtime computes the pass capture region
- **THEN** it uses the config values, clamped to the window size, falling back to defaults if missing/invalid.

#### Scenario: Live reload
- **GIVEN** the UI writes new region values to config
- **WHEN** the runtime receives the update event
- **THEN** it swaps to the new region without requiring a rebuild or restart.
