## 1. Profile schema and persistence
- [ ] 1.1 Extend config to store named profiles (metadata + detection settings incl. MAX_DIFF) and expose load/save/delete operations.
- [ ] 1.2 Wire runtime to apply the active profile on startup and after profile changes without restarting.

## 2. UI for profiles and Match Threshold
- [ ] 2.1 Add a profiles tab/section in the main UI with create/save-as/load/delete actions and overwrite confirmation.
- [ ] 2.2 Add a Match Threshold control (slider/input for MAX_DIFF) tied to the current profile and persist changes.

## 3. Validation
- [ ] 3.1 Add tests for profile roundtrip and activation, ensuring defaults remain when no profile is selected.
- [ ] 3.2 Manual: create multiple profiles with different MAX_DIFF values, switch between them, and verify PASS detection uses the selected threshold.
