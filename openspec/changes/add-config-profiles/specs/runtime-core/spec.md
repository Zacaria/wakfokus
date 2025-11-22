## ADDED Requirements
### Requirement: Named detection profiles
The runtime MUST support applying a named detection profile containing detection-related settings (including PASS MAX_DIFF) and load the active profile at startup.

#### Scenario: Apply active profile at startup
- **GIVEN** a profile named "aggressive-pass" is marked active
- **WHEN** the runtime starts
- **THEN** it loads that profile’s detection settings (e.g., MAX_DIFF) without requiring manual reconfiguration.

#### Scenario: Switch profile at runtime
- **GIVEN** multiple profiles exist
- **WHEN** the active profile is changed via the UI
- **THEN** the runtime updates detection settings immediately and uses them for subsequent PASS checks.

### Requirement: Persisted MAX_DIFF threshold
The PASS template similarity threshold (MAX_DIFF) MUST be persisted per profile and applied by the runtime in detection logic.

#### Scenario: Use tuned MAX_DIFF
- **GIVEN** a profile with MAX_DIFF set to 0.12
- **WHEN** PASS detection runs
- **THEN** it uses 0.12 as the similarity threshold instead of the default.
