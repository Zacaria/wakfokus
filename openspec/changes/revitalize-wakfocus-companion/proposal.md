## Why
WakFocus already detects turns and can switch between Wakfu clients, but the macOS path relies on focusing WakFocus before handing focus to the target game window. Manual and automatic focus also use different flows, and success is not verified against the actual frontmost/focused window. This makes a central promise of the app difficult to trust.

The desktop shell has grown into a dense settings surface, while the packaged application icon is a transparent 1×1 image. The app needs a calmer identity and a tray-first interaction model that keeps diagnostics available without making them the primary experience.

Amaliassistant contains a useful Kikimeter combat-log parser, but it is embedded in a Windows-only .NET/WPF application. Bringing its core behavior into WakFocus requires a tested cross-platform Rust implementation rather than embedding the existing UI.

## What Changes
- Replace the macOS main-window focus handoff with one serialized focus coordinator used by automatic and manual requests.
- Verify focus success using the frontmost process and focused accessibility window; failures remain visible and bounded rather than silently treated as success.
- Recast WakFocus as a tray-first modular companion with compact Focus and Kikimeter windows and a separate Advanced/Diagnostics surface.
- Run a bounded OpenDesign pass with three materially different directions and require explicit user acceptance before visual implementation.
- Add a real WakFocus logo/icon system that works at application, tray, and small notification sizes without reusing the legacy crosshair artwork verbatim.
- Port Kikimeter's full observable feature set into Rust, including encounter metrics, summon detection/attribution, player ordering, XP/progress, loot tracking, and its supported configuration behavior, backed by a parity matrix and sanitized log fixtures.
- Add local log discovery/tailing with truncation and rotation recovery; no combat data leaves the machine.
- Make Kikimeter the default visible play overlay while the existing Focus overlay becomes an opt-in diagnostics tool.
- Move Kikimeter configuration into a dedicated WakFocus tab and replace the overlay options menu with an icon-only next-client action.
- Move durable character records into a dedicated searchable Statistics tab with six-character comparison graphs, aggregate views, a bounded 50-fight detail archive shared with the overlay, and a wider resizable settings window.
- Highlight the confirmed active character and show up to six current-fight rows in the compact overlay.
- Persist a local character registry with manual class-icon overrides, completed-fight lifetime totals, fight counts, conservatively attributed elimination counts, and suffered-KO counts, with explicit per-character reset and delete actions.
- Build parity in internally staged slices, but require the accepted Amaliassistant Kikimeter parity matrix—including summon ownership/attribution—to pass before the first WakFocus release that advertises Kikimeter.
- Establish correctness and resource baselines before feature implementation so new work is not built on failing checks.

## Impact
- Affected specs: `focus-coordination` (new), `combat-meter` (new), `ui-shell` (expanded).
- Affected code: `crates/core`, `crates/platform-mac`, `crates/platform-win`, a new combat-meter crate, `apps/desktop/src-tauri`, `apps/desktop/src`, Tauri tray/window configuration, icons/assets, and focused tests/fixtures.
- User configuration: existing Focus settings and profiles remain readable; Kikimeter presentation, character-class overrides, and local lifetime history receive safe defaults and migration behavior.
- Local data: character totals and the bounded encounter-detail archive are stored separately from volatile encounter state. Only complete, deduplicated fights update lifetime totals; explicitly ended partial fights may be retained as visibly partial detail snapshots.
- Permissions: macOS Screen Recording and Accessibility remain required for Focus; Kikimeter additionally needs read access to the selected local Wakfu log.
- Network/privacy: no new network dependency or telemetry is introduced.
- Rollout: macOS is the first live validation target while the core remains portable to Windows.
