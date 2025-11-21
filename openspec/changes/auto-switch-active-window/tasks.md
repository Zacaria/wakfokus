## 1. Runtime focus switching
- [x] 1.1 When a turn event targets a window different from the currently focused Wakfu client, refocus that window immediately (keep auxiliary overlay visible).
- [x] 1.2 Ensure switching is no-op for single-window scenarios and respects existing permission/failure handling.

## 2. Validation
- [ ] 2.1 Manual: run with two Wakfu windows, observe auto-switch to the active player on turn change; confirm no unwanted switches when only one window is present.
- [ ] 2.2 Add/adjust tests or logging to verify correct window handles are selected for focus requests.
