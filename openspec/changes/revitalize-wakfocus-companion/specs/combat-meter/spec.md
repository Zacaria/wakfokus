## ADDED Requirements
### Requirement: Local combat-log ingestion
The Kikimeter module MUST read combat events from a user-selected or locally discovered Wakfu log without transmitting log content or derived metrics.

#### Scenario: Append new complete lines
- **GIVEN** a readable Wakfu log is configured
- **WHEN** complete lines are appended
- **THEN** the watcher sends each new complete line to the parser once and does not poll continuously when the file is unchanged.

#### Scenario: Log is truncated or replaced
- **GIVEN** the monitored log is truncated, rotated, or replaced
- **WHEN** the watcher detects changed file identity or a shorter length
- **THEN** it reopens from a safe position, emits a watcher status, and avoids replaying already-consumed lines where identity information permits.

#### Scenario: Monitoring starts mid-fight
- **GIVEN** WakFocus begins reading after an encounter has already started
- **WHEN** combat events are parsed without a known encounter start
- **THEN** the snapshot is marked partial until the next complete encounter boundary.

### Requirement: Core Kikimeter metrics
The combat-meter core MUST deterministically aggregate damage dealt, damage received, healing performed, and shields granted per direct player for the current encounter.

#### Scenario: Damage dealt and received
- **GIVEN** a direct player action and a target damage line occur in one combat context
- **WHEN** the lines are parsed
- **THEN** the source player's damage-dealt total and the target player's damage-received total increase by the parsed amount exactly once.

#### Scenario: Healing and shields
- **GIVEN** a direct player action produces healing or armor for a target
- **WHEN** the lines are parsed
- **THEN** the source player's healing or shields-granted total increases by the parsed amount exactly once.

#### Scenario: Malformed or unrecognized line
- **GIVEN** a log line does not match a supported combat event
- **WHEN** it is parsed
- **THEN** existing encounter totals remain unchanged and a bounded diagnostic counter may increase without retaining the raw line by default.

### Requirement: Encounter lifecycle
The Kikimeter module MUST expose explicit waiting, active, partial, paused, and completed encounter states.

#### Scenario: Encounter starts and ends
- **GIVEN** supported combat-boundary lines are received
- **WHEN** a fight begins and later ends
- **THEN** the module creates one encounter, preserves its final snapshot at completion, and waits for an explicit reset or next encounter according to configuration.

#### Scenario: User pauses monitoring
- **GIVEN** an encounter is active
- **WHEN** the user pauses Kikimeter
- **THEN** the watcher stops applying new lines while the last snapshot remains visible and clearly marked paused.

#### Scenario: User resets
- **GIVEN** current or completed encounter data exists
- **WHEN** the user resets Kikimeter
- **THEN** all current totals and transient attribution context are cleared without changing Focus module state.

### Requirement: Deterministic module snapshots
The combat-meter core MUST produce stable, serializable snapshots independent of the UI.

#### Scenario: Equal fixture replay
- **GIVEN** the same ordered sanitized log fixture and initial state
- **WHEN** it is replayed multiple times
- **THEN** player ordering, totals, encounter state, and diagnostic counters are identical.

### Requirement: Fixture-backed summon attribution
Summon ownership MUST be implemented before the first Kikimeter release through fixture-backed rules that preserve direct-player metric behavior.

#### Scenario: Supported summon action
- **GIVEN** a fixture proves an active summon belongs to a player
- **WHEN** that summon produces a supported metric event
- **THEN** the event is attributed to its owner once and the snapshot may expose the summon count without adding a duplicate player row.

#### Scenario: Ambiguous summon ownership
- **GIVEN** ownership cannot be determined above the accepted confidence/rule threshold
- **WHEN** the summon acts
- **THEN** WakFocus does not guess an owner and records the event as unattributed or unsupported according to the parser contract.

### Requirement: Full Kikimeter parity gate
Before WakFocus advertises or releases Kikimeter, it MUST maintain an accepted parity matrix for the observable Amaliassistant Kikimeter behavior, including combat metrics, encounter lifecycle, summon attribution, player ordering, XP/progress, loot tracking, class/breed metadata, display normalization, log discovery, and supported configuration.

#### Scenario: Proven reference behavior
- **GIVEN** source evidence and a sanitized fixture or manual reference check establish an Amaliassistant Kikimeter behavior
- **WHEN** the corresponding WakFocus parity row is validated
- **THEN** the result is recorded as matched or as an explicitly approved intentional improvement with evidence.

#### Scenario: Ambiguous reference behavior
- **GIVEN** the source and available logs do not establish one reliable expected result
- **WHEN** the parity row is evaluated
- **THEN** WakFocus records the ambiguity and requires an explicit product decision instead of silently claiming parity.

#### Scenario: First release gate
- **GIVEN** one or more accepted parity rows are failing or unresolved
- **WHEN** release readiness is evaluated
- **THEN** WakFocus does not advertise or release Kikimeter as complete.
