import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const overlaySource = readFileSync(new URL("../Kikimeter.svelte", import.meta.url), "utf8");
const notificationOverlaySource = readFileSync(
  new URL("../Overlay.svelte", import.meta.url),
  "utf8",
);
const nativeSource = readFileSync(
  new URL("../../src-tauri/src/main.rs", import.meta.url),
  "utf8",
);

test("Kikimeter avoids live backdrop effects over the game", () => {
  assert.doesNotMatch(overlaySource, /backdrop-filter:/);
  assert.doesNotMatch(overlaySource, /-webkit-backdrop-filter:/);
});

test("Kikimeter follows the combat log through file-change notifications", () => {
  assert.match(nativeSource, /RecommendedWatcher/);
  assert.match(nativeSource, /Watcher::new/);
  assert.match(nativeSource, /read_bounded_available/);
  assert.doesNotMatch(nativeSource, /KIKIMETER_POLL_INTERVAL/);
  assert.match(
    nativeSource,
    /if meter_config\.log_path\.is_none\(\) \{[\s\S]*set_kikimeter_log_path\(Some\(configured_path\.clone\(\)\)\)/,
  );
});

test("hidden Kikimeter keeps history monitoring while the module stays enabled", () => {
  assert.match(
    nativeSource,
    /if !meter_config\.enabled \{[\s\S]*combat_watcher\.lock\(\)\.take\(\)/,
  );
  assert.doesNotMatch(
    nativeSource,
    /if !meter_config\.enabled \|\| !meter_config\.visible/,
  );
  const visibilityCommand = nativeSource.slice(
    nativeSource.indexOf("fn set_kikimeter_visible"),
    nativeSource.indexOf("fn set_kikimeter_log_path"),
  );
  assert.doesNotMatch(visibilityCommand, /configure_kikimeter_watcher/);
});

test("log-path reconfiguration delegates runtime changes to the transactional watcher setup", () => {
  const pathCommand = nativeSource.slice(
    nativeSource.indexOf("fn set_kikimeter_log_path"),
    nativeSource.indexOf("fn set_kikimeter_opacity"),
  );
  assert.match(pathCommand, /configure_kikimeter_watcher/);
  assert.doesNotMatch(pathCommand, /runtime\.(log_path|tailer|meter)/);
});

test("Focus runtime events do not fan out into Kikimeter webviews", () => {
  assert.doesNotMatch(nativeSource, /emit_all\("runtime_snapshot"/);
  assert.doesNotMatch(nativeSource, /emit_all\("turn_event"/);
});

test("combat-log updates only refresh the main settings window when history or health changes", () => {
  assert.match(nativeSource, /let \(live_payload, main_payload\) = match event/);
  assert.match(
    nativeSource,
    /if let Some\(payload\) = main_payload \{[\s\S]*emit_to\("main", "kikimeter_snapshot"/,
  );
  assert.match(
    nativeSource,
    /batch\.lines\.is_empty\(\)[\s\S]*runtime\.pending_history\.is_empty\(\)[\s\S]*runtime\.history_error\.is_none\(\)/,
  );
  assert.match(nativeSource, /fn kikimeter_live_payload/);
  assert.match(nativeSource, /emit_to\("kikimeter", "kikimeter_snapshot", &live_payload\)/);
  assert.match(nativeSource, /pending_detected_players/);
  const detectedCharacterPersistence = nativeSource.slice(
    nativeSource.indexOf("fn persist_detected_characters"),
    nativeSource.indexOf("fn queue_detected_characters"),
  );
  assert.doesNotMatch(
    detectedCharacterPersistence,
    /runtime\.meter\.snapshot\(\)\.players/,
  );
});

test("overflow preserves encounters completed before the skipped suffix", () => {
  const overflowBranch = nativeSource.match(
    /if batch\.dropped_data \{[\s\S]*?\n\s*}/,
  )?.[0] ?? "";
  assert.doesNotMatch(overflowBranch, /discard_completed_encounters/);
  assert.match(overflowBranch, /mark_partial/);
});

test("notification flash updates are event-driven", () => {
  assert.doesNotMatch(notificationOverlaySource, /setInterval\(/);
});
