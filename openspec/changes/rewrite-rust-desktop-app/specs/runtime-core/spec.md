## ADDED Requirements
### Requirement: Cross-Platform Focus Runtime
The Rust rewrite MUST expose a shared `wakfocus-core` service that drives turn detection on both Windows and macOS with identical heuristics.

#### Scenario: Unified polling loop
- **GIVEN** the desktop binary boots
- **WHEN** the `wakfocus-core` service starts
- **THEN** it spins a Tokio interval (~200 ms) that enumerates active Wakfu windows via the platform trait, updates per-window `TurnState`, and publishes events on an async channel without blocking the UI thread.

#### Scenario: Shared colour heuristics
- **GIVEN** either OS returns an RGBA buffer for a captured rectangle
- **WHEN** the core heuristics execute (`timeline_pass`, `allies/opponents`, `boutique`, `pa_pm`)
- **THEN** the same tolerance + pixel-count thresholds defined in the Java spec are applied so behaviour matches across platforms.

### Requirement: Platform Abstraction Layer
The runtime MUST isolate OS-specific APIs behind traits so the majority of logic remains portable.

#### Scenario: Windows backend
- **GIVEN** the app runs on Windows 10+
- **WHEN** the platform registry is asked for implementations
- **THEN** it provides wrappers over Win32 APIs (EnumWindows, GetWindowRect, BitBlt, SetForegroundWindow) using the `windows` crate, and the abstractions expose `WindowHandle`, `capture_region`, and `focus_window` methods consumed by the core service.

#### Scenario: macOS backend
- **GIVEN** the app runs on macOS 12+
- **WHEN** the platform trait is resolved
- **THEN** it uses CoreGraphics (`CGWindowListCreateImage`) for capture plus Accessibility APIs for focusing, and surfaces the same trait contract so the detection pipeline is unchanged.

### Requirement: Permission & Capability Checks
The runtime MUST verify platform permissions before claiming that monitoring is active.

#### Scenario: macOS screen recording gate
- **GIVEN** the user has not granted Screen Recording permission
- **WHEN** the monitoring loop starts
- **THEN** it reports a "permission required" state to the UI, pauses capture attempts, and provides a link/instructions until permission is granted, after which normal polling resumes automatically without restart.

#### Scenario: Windows GPU capture fallback
- **GIVEN** BitBlt fails because the window is minimized or DWM blocks capture
- **WHEN** the platform layer detects failure
- **THEN** it marks the window as temporarily uninspectable, skips heuristics for that frame, and logs telemetry so we can debug without crashing the service.
