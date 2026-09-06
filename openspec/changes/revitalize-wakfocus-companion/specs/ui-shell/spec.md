## ADDED Requirements
### Requirement: Tray-first modular shell
WakFocus MUST run as a tray-first companion with independently openable Focus and Kikimeter module windows.

#### Scenario: Launch after onboarding
- **GIVEN** onboarding is complete
- **WHEN** WakFocus launches
- **THEN** the tray surface becomes available without forcing a settings window in front of the game.

#### Scenario: Close a module window
- **GIVEN** the Focus or Kikimeter window is open
- **WHEN** the user closes it
- **THEN** that window hides, the other module remains unaffected, and the tray process continues until the user explicitly quits.

#### Scenario: Module health at a glance
- **GIVEN** one module needs permission, configuration, or recovery
- **WHEN** the tray menu opens
- **THEN** it shows concise module-level status and one direct recovery action without exposing raw diagnostics.

### Requirement: Compact Focus module
The Focus window MUST prioritize detected clients, current-turn ownership, automatic-switch state, and actionable focus failures.

#### Scenario: Healthy multi-client session
- **GIVEN** multiple Wakfu clients are detected and automatic switching is healthy
- **WHEN** the Focus window is visible
- **THEN** the current-turn client is visually primary and secondary clients remain readable without debug telemetry.

#### Scenario: Focus confirmation fails
- **GIVEN** a focus request cannot be confirmed
- **WHEN** the Focus window or tray status updates
- **THEN** it shows a concise failure state with retry/permission guidance and keeps detailed native diagnostics in Advanced/Diagnostics.

### Requirement: Compact Kikimeter module
The Kikimeter window MUST present the current encounter and all four direct combat metrics without requiring the settings shell, while configuration and lifetime history live in dedicated WakFocus tabs.

#### Scenario: Active encounter
- **GIVEN** an encounter has player metrics
- **WHEN** the Kikimeter window is visible
- **THEN** it shows up to six ranked direct players with damage dealt, damage received, healing, and shields in a compact two-by-two ratio grid
- **AND** each metric keeps its established color, places its icon immediately before its bar, shows its exact value, and uses its own zero-based scale whose maximum is that metric's encounter leader
- **AND** the confirmed active character retains the restrained Wakfu-blue turn rail, portrait ring, and grid outline.

#### Scenario: Completed encounter remains readable
- **GIVEN** the visible encounter has ended
- **WHEN** the monitored log remains idle or WakFocus follows an idle numbered sibling log
- **THEN** the final player rows and metric totals remain visible until the next encounter starts or the user explicitly resets the current fight.

#### Scenario: Empty or partial encounter
- **GIVEN** no complete encounter is available or monitoring began mid-fight
- **WHEN** the Kikimeter window is visible
- **THEN** it distinguishes waiting from partial data and offers the smallest relevant recovery action
- **AND** a recovered live encounter remains visibly marked partial even when its runtime status is active.

#### Scenario: Advance to the next Wakfu client
- **GIVEN** the Kikimeter overlay is interactive
- **WHEN** the user activates the icon-only next-client control in the right side of its header
- **THEN** WakFocus invokes the same next-window focus behavior as the legacy Focus overlay and exposes an accessible name and tooltip without showing configuration
- **AND** its overlapping-window cycle glyph is visually distinct from the single chronological chevrons used for fight history.

#### Scenario: Browse recent fights in the overlay
- **GIVEN** one or more archived fight details exist
- **WHEN** the user activates the older or newer single-chevron control
- **THEN** the overlay renders that immutable encounter with its own per-metric maxima, completion time, archive position, and partial marker
- **AND** historical rows do not show the live active-character highlight.

#### Scenario: A new fight starts while history is selected
- **GIVEN** the overlay is showing an archived fight
- **WHEN** a new complete or recovered encounter starts
- **THEN** the selection returns to `LIVE` once and subsequent combat updates do not prevent deliberate history browsing.

#### Scenario: Active turn belongs to a summon or unknown entity
- **GIVEN** Focus reports a summon, enemy, or unmatched active name
- **WHEN** Kikimeter updates its current-player highlight
- **THEN** a known summon resolves to its stable owning-player row and an unmatched entity clears the highlight rather than selecting an arbitrary row.

#### Scenario: Foreground title recovers a missed visual turn observation
- **GIVEN** a combat is confirmed and image-based turn detection misses the active actor
- **WHEN** the foreground Wakfu client title identifies an actor or its stable owner
- **THEN** Kikimeter updates only the active-row highlight without replaying turn audio, focus switching, or end-turn notifications.

#### Scenario: Summon observation arrives before the combat roster
- **GIVEN** a Phorreur is observed before its owning Enutrof appears in the Kikimeter roster
- **WHEN** later combat-log data adds the owner
- **THEN** Kikimeter retains and re-resolves the observation so the owning-player row becomes highlighted during that turn.

#### Scenario: Enutrof Phorreur temporarily replaces the client title
- **GIVEN** an Enutrof client title is temporarily replaced by `Phorreur`, `Phorreur Mature`, `Bébé phorreur`, or another short Phorreur variant during combat
- **WHEN** Focus observes the temporary title and dispatches the active turn
- **THEN** it preserves the latest direct-player owner for that client and Kikimeter highlights the Enutrof row rather than a stale player or summon name.

### Requirement: Controllable Kikimeter overlay
The Kikimeter overlay MUST support persistent placement, adjustable opacity and scale, a dedicated move handle, and optional click-through behavior without reclaiming keyboard focus from Wakfu.

#### Scenario: Move and restore the overlay
- **GIVEN** the Kikimeter overlay is visible
- **WHEN** the user drags its move handle or repositions that handle with the keyboard
- **THEN** the complete overlay moves as one surface and its last valid on-screen position is restored on the next launch.

#### Scenario: Configure overlay presentation
- **GIVEN** the dedicated Kikimeter tab is open in WakFocus
- **WHEN** the user adjusts opacity or scale
- **THEN** the complete overlay updates immediately and the selected values are persisted independently of the Focus window.

#### Scenario: Overlay header remains play-focused
- **GIVEN** the Kikimeter overlay is visible
- **WHEN** the user inspects its header
- **THEN** the move handle, compact fight-history navigation, and next-client action are available while metric selectors and the former three-dot configuration menu are absent.

#### Scenario: Play with click-through enabled
- **GIVEN** click-through is enabled for Kikimeter
- **WHEN** the user points or clicks over overlay content outside the dedicated move handle
- **THEN** pointer input reaches Wakfu while the move handle remains available without activating the WakFocus settings window.

#### Scenario: Recover interactive controls
- **GIVEN** click-through is enabled and normal overlay controls do not accept pointer input
- **WHEN** the user activates the move handle recovery action or the tray recovery action
- **THEN** click-through is disabled and the overlay controls become interactive again.

### Requirement: Progressive disclosure of advanced controls
Calibration geometry, OCR thresholds, capture previews, profiles, raw logs, and resource telemetry MUST live outside the normal module views.

#### Scenario: Normal play
- **GIVEN** Focus and Kikimeter are configured and healthy
- **WHEN** the user opens either compact module
- **THEN** advanced detection and diagnostic controls are not part of the primary attention order.

#### Scenario: Open diagnostics
- **GIVEN** troubleshooting is needed
- **WHEN** the user opens Advanced/Diagnostics from the tray or a failure state
- **THEN** the existing calibration/profile/log capabilities remain available with clear module grouping.

### Requirement: Dedicated Kikimeter configuration tab
The WakFocus settings window MUST provide one Kikimeter tab for overlay controls, current-fight controls, and local log health.

#### Scenario: Configure Kikimeter outside the overlay
- **GIVEN** the user opens the Kikimeter tab
- **WHEN** the module is available
- **THEN** visibility, log path, opacity, scale, click-through, always-on-top, player sort metric, pause, and current-fight reset controls are available without expanding the play overlay.

#### Scenario: Default overlay visibility
- **GIVEN** a fresh configuration or the recognizable legacy default visibility pair
- **WHEN** WakFocus applies defaults or its one-time migration
- **THEN** Kikimeter is visible by default and the legacy Focus/debug overlay is hidden, while explicit prior non-default visibility choices remain unchanged.

#### Scenario: Automatically hide outside Wakfu
- **GIVEN** the user has configured the Kikimeter overlay as visible
- **WHEN** no Wakfu application is foreground
- **THEN** the Kikimeter overlay and its move handle are hidden without changing the persisted visibility preference
- **AND** they return automatically when Wakfu becomes foreground again.

### Requirement: Scalable character statistics workspace
The WakFocus settings window MUST provide a dedicated Statistics tab that remains usable with many known characters, compares complete local aggregate data, and exposes detailed browsing of the newest 50 archived fights.

#### Scenario: Explore a large character roster
- **GIVEN** direct players have been detected across more records than fit in the visible roster
- **WHEN** the user opens the Statistics tab
- **THEN** every known character remains reachable through a searchable scrolling roster
- **AND** each character exposes class selection, icon-labelled completed-fight, elimination, and suffered-KO counts, plus Reset and Delete through keyboard-operable labelled controls.

#### Scenario: Inspect non-scaled character counts
- **GIVEN** a character has completed-fight, attributed-elimination, or suffered-KO history
- **WHEN** the character appears in the roster or comparison canvas
- **THEN** those counts are shown beside distinct compact icons rather than encoded as metric gauges
- **AND** accessible names and tooltips identify every icon without relying on artwork alone.

#### Scenario: Compare selected characters
- **GIVEN** the Statistics tab contains known characters
- **WHEN** the user selects up to six characters and independently enables one or more supported combat metrics
- **THEN** WakFocus shows every enabled metric simultaneously as grouped horizontal bars for each character, using one shared zero-based scale and exact values
- **AND** metric controls expose visible active/inactive states while preventing the last active metric from being hidden
- **AND** the user can switch between cumulative totals and values divided by each character's complete-fight count.

#### Scenario: Choose a character class visually
- **GIVEN** a known character has a detected class or manual class override
- **WHEN** the user activates its class control from the Statistics roster
- **THEN** WakFocus opens a keyboard-operable pop-in containing all bundled class faces and an automatic-detection option
- **AND** choosing a face updates the manual class override without requiring a text dropdown.

#### Scenario: Statistics need more room
- **GIVEN** the user compares characters or resizes the settings window
- **WHEN** the main WakFocus window renders
- **THEN** it opens at a graph-readable desktop size, remains resizable, and keeps the roster and comparison canvas independently scrollable at its supported minimum size.

#### Scenario: Inspect one archived fight
- **GIVEN** detailed fight history exists
- **WHEN** the user switches Statistics to Fights and selects an entry
- **THEN** the sidebar identifies its date, time, complete or partial state, and participant count
- **AND** the detail canvas shows every direct player with all four exact metrics, established icons and colors, and independent per-metric maxima.

#### Scenario: Clear only detailed fights
- **GIVEN** detailed fights and character aggregates exist
- **WHEN** the user confirms the dedicated Clear fight history action
- **THEN** the fight list becomes empty while character totals and current encounter data remain available.

### Requirement: First-run setup
The shell MUST guide users through required Focus permissions and Kikimeter log configuration without implying that both modules must be enabled.

#### Scenario: Enable Focus only
- **GIVEN** a new installation
- **WHEN** the user enables Focus and leaves Kikimeter disabled
- **THEN** onboarding requests only Screen Recording and Accessibility guidance and completes successfully.

#### Scenario: Enable Kikimeter
- **GIVEN** the user enables Kikimeter
- **WHEN** automatic log discovery fails
- **THEN** onboarding offers manual local file selection, validates readability, and explains that combat data remains local.

### Requirement: Accepted visual contract
Visual implementation MUST follow a user-accepted OpenDesign checkpoint with editable source and explicit state coverage.

#### Scenario: Direction is not accepted
- **GIVEN** OpenDesign has produced exploratory variants but the user has not accepted one
- **WHEN** implementation work is considered
- **THEN** visual implementation remains blocked while technical spikes may proceed independently.

#### Scenario: Small icon rendering
- **GIVEN** the accepted icon family is bundled
- **WHEN** it renders at 16, 32, and 128 pixels
- **THEN** the WakFocus mark remains identifiable, avoids weapon-crosshair imagery, and no placeholder/transparent icon is shipped.

### Requirement: Accessible interaction states
Tray, module, onboarding, and Diagnostics surfaces MUST support keyboard operation, visible focus, adequate contrast, and explicit non-happy states.

#### Scenario: Keyboard-only operation
- **GIVEN** the user does not use a pointer
- **WHEN** they navigate any WakFocus control surface
- **THEN** every actionable control is reachable in a logical order and has a visible focus indicator.

#### Scenario: Reduced motion
- **GIVEN** the operating system requests reduced motion
- **WHEN** status or ranking changes occur
- **THEN** the UI avoids non-essential animation while preserving state change clarity.
