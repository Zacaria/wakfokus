## ADDED Requirements
### Requirement: Serialized focus coordination
The desktop runtime MUST route automatic, manual, and next-window focus requests through one serialized coordinator.

#### Scenario: Competing automatic requests
- **GIVEN** multiple detected-turn focus requests arrive while a native focus operation is in progress
- **WHEN** the coordinator schedules the pending requests
- **THEN** it bounds the queue, coalesces superseded automatic requests, and attempts the newest relevant target without overlapping native focus operations.

#### Scenario: Manual and automatic parity
- **GIVEN** the same Wakfu window is targeted manually and by turn detection
- **WHEN** either request is executed
- **THEN** both requests use the same platform focus sequence and result model.

### Requirement: Verified focus result
A focus request MUST NOT be reported as confirmed solely because native focus calls returned without error.

#### Scenario: Exact macOS confirmation
- **GIVEN** a target Wakfu window is resolvable through macOS Accessibility
- **WHEN** the native focus sequence completes
- **THEN** WakFocus verifies that the target process is frontmost and the target AX window is focused before returning `Confirmed`.

#### Scenario: Wrong window remains focused
- **GIVEN** native focus calls complete but readback identifies another process or window
- **WHEN** the bounded retry budget is exhausted
- **THEN** the request returns `Failed`, records the correlation id and observed target, and surfaces a non-blocking failure state.

#### Scenario: Permission is missing
- **GIVEN** Accessibility permission is unavailable
- **WHEN** a focus request is made
- **THEN** the request returns `PermissionRequired` without attempting synthetic input.

### Requirement: Non-intrusive native focus
The macOS focus path MUST target the Wakfu process/window directly and MUST NOT focus a WakFocus window as an activation handoff.

#### Scenario: Automatic switch
- **GIVEN** WakFocus is running in the tray and another Wakfu client owns the detected turn
- **WHEN** automatic focus is requested
- **THEN** the target client is raised directly without showing/focusing the WakFocus main window and without moving the pointer or sending window-cycle keystrokes.

#### Scenario: Overlay remains visible
- **GIVEN** a compact WakFocus overlay is configured to remain visible
- **WHEN** focus moves to a Wakfu client
- **THEN** the overlay may remain visible but does not reclaim keyboard focus.

### Requirement: Readback-derived focus state
Cached focus state MUST be updated from confirmed or platform-qualified readback rather than request intent.

#### Scenario: External focus change
- **GIVEN** the user focuses another application after a confirmed switch
- **WHEN** WakFocus evaluates a later focus request
- **THEN** it does not skip the request solely because the target matches a stale `last_focused` cache.

### Requirement: Profile-scoped combat-region calibration
The desktop UI MUST let the user calibrate timeline and PA/PM capture regions, persist them in the active detection profile, and use resolution-relative built-in regions only when a profile has no custom value. The boutique exclusion marker MUST remain an internal built-in region.

#### Scenario: Save combat regions
- **GIVEN** the calibration overlay is open on a detected Wakfu window
- **WHEN** the user positions and saves the timeline or PA/PM target
- **THEN** WakFocus clamps the region to that window, stores it in the active profile, and uses it on the next detection cycle without restarting.

#### Scenario: Reset combat regions
- **GIVEN** an active profile contains a custom timeline or PA/PM region
- **WHEN** the user resets that calibration target
- **THEN** WakFocus removes the custom region and resumes using the built-in resolution-relative fallback.

### Requirement: Profile-scoped scan cadence with hard safety rails
The Focus runtime MUST read its scan interval from the active detection profile, accept values from 200 through 2,000 milliseconds, and avoid queued catch-up work. OCR worker count and per-cycle OCR budget MUST remain bounded internally.

#### Scenario: Use a 200 millisecond scan interval
- **GIVEN** the active detection profile has a 200 millisecond scan interval
- **WHEN** the Focus runtime completes one detection cycle
- **THEN** it waits at least 200 milliseconds before starting the next cycle and continues to skip backlogged work.

#### Scenario: Reject unsafe cadence
- **GIVEN** a profile or legacy configuration requests a scan interval below 200 milliseconds
- **WHEN** configuration is normalized
- **THEN** WakFocus clamps it to 200 milliseconds without increasing the one-worker and one-OCR-scan-per-cycle safety limits.

### Requirement: Foreground-aware detection suspension
The Focus runtime MUST suspend window enumeration, capture, OCR, and turn-state detection while no Wakfu application is foreground, while retaining a lightweight foreground check that can resume detection.

#### Scenario: Leave Wakfu
- **GIVEN** Focus detection is enabled and a Wakfu client was foreground
- **WHEN** another application becomes foreground
- **THEN** WakFocus stops capture and OCR work without queuing missed detection cycles.

#### Scenario: Return to Wakfu
- **GIVEN** Focus detection was suspended because Wakfu was not foreground
- **WHEN** a Wakfu client becomes foreground again
- **THEN** the next bounded scan cycle resumes normal detection without requiring a settings change or restart.
