## Why

Players need monster information and dungeon strategies alongside Wakfu without a second log watcher.

## What Changes

- Integrate Monstres and Donjon as a collapsible Kikimeter panel, with automatic detection and a manual dungeon picker; remove the separate windows.
- Include every monster in the Stratfu index, and resize the Kikimeter window to its content.
- Reimplement Stratf'Overlay's detection and scaling logic against the committed data, and refresh the strategy catalog in the background with an offline fallback.
- Provide fixture-driven replay and tests for detection, catalog refresh and stat scaling.
- Document data provenance in the README and existing third-party asset notice.

## Impact

- Affected specs: a new `stratfu-overlays` capability.
- Affected code: desktop Rust and Svelte, new `wakfocus-dungeons` crate, existing combat-meter log watcher.
- Network: catalog and version downloads from stratfu.fr; combat logs stay local.
- The existing Kikimeter behavior must remain unchanged.

## Approval

Approved by Zacaria on 2026-12-19 through Kanban card t_3564c4d3 (« Réimplémenter les fenêtres monstres et donjons de Stratf'Overlay dans WakFocus »), which specifies this scope. Implementation may start.
