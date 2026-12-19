## ADDED Requirements
### Requirement: Local combat-log ingestion
The Kikimeter module MUST read combat events from a user-selected or locally discovered Wakfu log without transmitting log content or derived metrics.

#### Scenario: Append new complete lines
- **GIVEN** a readable Wakfu log is configured
- **WHEN** complete lines are appended
- **THEN** the watcher sends each new complete line to the parser once and does not poll continuously when the file is unchanged.

#### Scenario: Hide the overlay without disabling history
- **GIVEN** the Kikimeter module remains enabled with a readable log
- **WHEN** the user hides only its overlay window
- **THEN** native log monitoring and durable history continue while WakFocus stops sending live encounter updates to the hidden webview.

#### Scenario: Coalesced append exceeds one read chunk
- **GIVEN** one file notification covers more than one bounded read chunk
- **WHEN** the watcher handles that notification
- **THEN** it drains additional bounded chunks without waiting for another notification, and if the total safety budget is exceeded it skips the remainder, marks the encounter partial, and does not archive incomplete totals.
- **AND** encounters completed entirely before the skipped suffix remain eligible for durable archival.

#### Scenario: Log is truncated or replaced
- **GIVEN** the monitored log is truncated, rotated, or replaced
- **WHEN** the watcher detects changed file identity or a shorter length
- **THEN** it reopens from a safe position, emits a watcher status, and avoids replaying already-consumed lines where identity information permits.

#### Scenario: Monitoring starts mid-fight
- **GIVEN** WakFocus begins reading after an encounter has already started
- **WHEN** combat events are parsed without a known encounter start
- **THEN** the snapshot is marked partial until the next complete encounter boundary.

#### Scenario: Multiple clients write numbered sibling logs
- **GIVEN** concurrent Wakfu clients write `wakfu.log` and numbered siblings such as `wakfu.log.1`
- **WHEN** the configured source is waiting or has ended and a fresher sibling receives combat activity
- **THEN** Kikimeter follows that sibling, recovers roster and metric lines after the last completed encounter even when its creation marker was missed, and marks the recovered encounter partial
- **AND** the native watcher reports subsequent appends to every numeric sibling rather than only the file selected at startup
- **AND** it does not switch away from a source while that source has an active or partial encounter.

#### Scenario: Selected source is temporarily unavailable at startup
- **GIVEN** the freshest related log is missing or cannot be opened when monitoring starts or is reconfigured
- **WHEN** its parent directory remains watchable
- **THEN** Kikimeter keeps that parent watcher active, does not record the failed candidate as the selected source, and retries when related filesystem activity occurs
- **AND** a previously readable source from the same log family remains usable until the candidate opens successfully.

#### Scenario: A client leaves the world with an unfinished encounter
- **GIVEN** the selected log contains an active or partial encounter without a supported combat-end marker
- **WHEN** Wakfu records that the client leaves the world
- **THEN** Kikimeter ends the encounter without archiving its incomplete totals and permits a fresher numbered sibling to become the active source.
- **AND** if the world-leave marker and fresher sibling activity arrive in one coalesced file notification, source selection is reevaluated after processing the marker without waiting for another notification.

### Requirement: Core Kikimeter metrics
The combat-meter core MUST deterministically aggregate damage dealt, damage received, healing performed, and shields granted per direct player for the current encounter.

#### Scenario: Damage dealt and received
- **GIVEN** a direct player action and a target damage line occur in one combat context
- **WHEN** the lines are parsed
- **THEN** the source player's damage-dealt total and the target player's damage-received total increase by the parsed amount exactly once.

#### Scenario: Self-inflicted damage
- **GIVEN** the current direct player is also the target of a damage line
- **WHEN** the line is parsed
- **THEN** the amount is excluded from both damage-dealt and damage-received totals.

#### Scenario: Multiple local clients mirror one combat event
- **GIVEN** multiple Wakfu clients append timestamped copies of the same normalized combat event to the shared log within the bounded mirror window
- **WHEN** those copies are parsed
- **THEN** Kikimeter infers the mirrored client multiplicity from repeated encounter-start or roster-entry records and applies each set of copies once, while preserving rapid equal-valued hits, events outside that window, and lines without enough evidence for safe deduplication.

#### Scenario: Healing and shields
- **GIVEN** a direct player action produces healing or armor for a target
- **WHEN** the lines are parsed
- **THEN** the source player's healing or shields-granted total increases by the parsed amount exactly once.

#### Scenario: Delayed effect ticks after other actions
- **GIVEN** a damage, healing or armor line names a known delayed effect (poison, bleed, beacon, bomb) in its qualifiers
- **WHEN** the line is parsed after other fighters have cast spells or the turn has changed
- **THEN** the amount is credited to the only fighter seen casting one of that effect's source spells, or else to the only player of the effect's class
- **AND** when several fighters could have placed it, the amount is credited to nobody rather than to the last caster.

#### Scenario: Turn change
- **GIVEN** a fighter ends its turn (« N secondes reportées pour le tour suivant »)
- **WHEN** an effect line without a known qualifier follows before the next spell cast
- **THEN** it is not credited to the fighter whose turn just ended; healing without a source counts for its target.

#### Scenario: Damage on an ally
- **GIVEN** a player or a player's summon damages another player or that player's summon
- **WHEN** the line is parsed
- **THEN** the target's damage-received total increases, the source's damage-dealt total does not, and the hit cannot earn the source an elimination
- **AND** every player character in the fight counts as an ally, since the log does not name teams.

#### Scenario: Malformed or unrecognized line
- **GIVEN** a log line does not match a supported combat event
- **WHEN** it is parsed
- **THEN** existing encounter totals remain unchanged and a bounded diagnostic counter may increase without retaining the raw line by default.

### Requirement: Encounter lifecycle
The Kikimeter module MUST expose explicit waiting, active, partial, paused, and completed encounter states.

#### Scenario: Encounter starts and ends
- **GIVEN** supported combat-boundary lines are received
- **WHEN** a fight begins and later ends
- **THEN** the module creates one encounter and preserves its final snapshot at completion
- **AND** idle time and idle source rotation do not clear that snapshot
- **AND** only an explicit reset or the start or recovery of the next encounter replaces it.

#### Scenario: User pauses monitoring
- **GIVEN** an encounter is active
- **WHEN** the user pauses Kikimeter
- **THEN** the watcher stops applying new lines while the last snapshot remains visible and clearly marked paused.

#### Scenario: Paused encounter later receives an end marker
- **GIVEN** the user paused Kikimeter during an active encounter and combat lines were skipped
- **WHEN** a supported encounter end marker is later received
- **THEN** the incomplete encounter is not added to durable totals, completed-fight counts, or suffered-KO counts.

#### Scenario: User resets
- **GIVEN** current or completed encounter data exists
- **WHEN** the user resets Kikimeter
- **THEN** current-fight totals and transient attribution context are cleared without changing durable character history or Focus module state.

### Requirement: Durable per-character history
The Kikimeter module MUST persist local lifetime aggregates for direct players from complete, deduplicated encounters without mixing them into current-fight overlay values.

#### Scenario: Complete encounter is finalized
- **GIVEN** monitoring observed a supported encounter start, direct-player metrics, and a supported encounter end
- **WHEN** the first end marker finalizes the encounter
- **THEN** each participating direct player's metrics are added once to durable totals and that player's completed-fight count increases once.

#### Scenario: Duplicate end markers
- **GIVEN** one encounter produces multiple supported end lines such as `[FIGHT] End fight`, `NetInFight Removed`, and `Combat terminé`
- **WHEN** all lines are parsed
- **THEN** the encounter contributes to lifetime totals and fight counts exactly once.

#### Scenario: Partial or discarded encounter
- **GIVEN** monitoring began mid-fight or the user reset before a complete end boundary
- **WHEN** the partial or discarded encounter stops being current
- **THEN** it does not alter durable totals, completed-fight counts, or KO counts.

#### Scenario: Explicit player KO
- **GIVEN** a complete encounter contains `[Information (combat)] <character> est KO !` for a participating direct player
- **WHEN** the encounter is finalized
- **THEN** that player's suffered-KO count increases once for that event.

#### Scenario: Confirmed elimination attribution
- **GIVEN** a direct player's supported damage event names a target during the current spell context
- **WHEN** the log subsequently reports that same target as explicitly `est KO !` or `est hors-combat !`
- **THEN** the direct player's elimination count increases once
- **AND** an `est hors-combat !` marker alone does not increment a direct player's suffered-KO count
- **AND** WakFocus leaves the elimination unattributed when the recent damage source or target cannot be matched rather than guessing.

#### Scenario: History survives restart
- **GIVEN** complete encounters have been finalized
- **WHEN** WakFocus restarts
- **THEN** cumulative metrics, fight counts, elimination counts, suffered-KO counts, class choices, and the bounded encounter-detail archive are restored from a versioned local history file without transmitting them.

#### Scenario: History belongs to a newer unsupported version
- **GIVEN** the local history file declares a version newer than this WakFocus build supports
- **WHEN** WakFocus attempts to load it
- **THEN** history loading fails visibly and the original file remains unchanged rather than being downgraded or overwritten.

### Requirement: Bounded detailed fight archive
Kikimeter MUST persist one chronological local archive containing at most the 50 newest non-empty fights finalized by a supported end boundary, independently from lifetime character totals.

#### Scenario: Complete fight is archived
- **GIVEN** a complete encounter contains direct-player metric rows
- **WHEN** its first supported end marker finalizes it
- **THEN** one timestamped detail snapshot is appended with every direct-player metric and a stable local id.

#### Scenario: Explicitly ended partial fight is archived
- **GIVEN** monitoring recovered a partial encounter with non-empty direct-player metric rows
- **WHEN** a supported combat-end marker is observed
- **THEN** one detail snapshot is appended and marked partial
- **AND** its values do not alter lifetime totals, completed-fight counts, elimination totals, or suffered-KO totals.

#### Scenario: Unbounded or discarded partial fight ends
- **GIVEN** a partial encounter has no supported end marker or the user resets it
- **WHEN** it is discarded or ends through a world-leave marker
- **THEN** no detail snapshot or lifetime aggregate is added.

#### Scenario: Fifty-entry bound is reached
- **GIVEN** the archive already contains 50 detail snapshots
- **WHEN** a new eligible fight is appended
- **THEN** only the oldest detail snapshot is evicted and lifetime character totals remain unchanged.

#### Scenario: History persistence remains unavailable
- **GIVEN** the local history file cannot be loaded or written while combat logs continue
- **WHEN** completed fights and newly detected identities exceed their retry capacities
- **THEN** pending retries retain at most the newest 50 completed snapshots and 256 least-recently-observed identities
- **AND** evicted unsaved data produces a persistent visible history error instead of allowing either retry collection to grow without bound.

#### Scenario: Clear detailed fight history
- **GIVEN** fight detail snapshots and lifetime character totals exist
- **WHEN** the user confirms Clear fight history in Statistics
- **THEN** all detail snapshots are removed atomically while lifetime totals, class choices, and the current encounter remain unchanged.

#### Scenario: Migrate character-only history
- **GIVEN** a valid version-1 local history file contains character totals but no encounter archive
- **WHEN** a newer WakFocus build opens it
- **THEN** the totals and class choices load unchanged with an empty detail archive and the next successful mutation persists the current version.

### Requirement: Managed character registry
Kikimeter MUST maintain a local record for each detected direct player and support an optional manual class override plus explicit reset and delete semantics.

#### Scenario: Override detected class
- **GIVEN** a detected character has missing or incorrect breed metadata
- **WHEN** the user chooses a class in Kikimeter configuration
- **THEN** that class icon is used until the user changes it, regardless of later automatic breed observations.

#### Scenario: Reset one character
- **GIVEN** a character has durable history and a class choice
- **WHEN** the user resets that character
- **THEN** cumulative metrics, completed fights, eliminations, and suffered KOs become zero while identity and class choice remain.

#### Scenario: Delete one character
- **GIVEN** a character record exists
- **WHEN** the user confirms deletion
- **THEN** the complete record and manual class override are removed without affecting other characters or current Focus state.

#### Scenario: Deleted character is detected again
- **GIVEN** a character record was deleted
- **WHEN** a later log provides new direct-player evidence for that character
- **THEN** Kikimeter creates a fresh record with zero prior history and automatic breed metadata.

#### Scenario: Stale live snapshot remains after deletion
- **GIVEN** a character record was deleted while that character remains in the current encounter snapshot
- **WHEN** later combat lines contain no new direct-player join evidence for that character
- **THEN** Kikimeter keeps the record deleted and does not recreate it from the stale snapshot.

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
