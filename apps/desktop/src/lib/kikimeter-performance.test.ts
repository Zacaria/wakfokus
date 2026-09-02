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
  assert.doesNotMatch(nativeSource, /KIKIMETER_POLL_INTERVAL/);
});

test("hidden Kikimeter removes its file watcher", () => {
  assert.match(
    nativeSource,
    /if !meter_config\.enabled \|\| !meter_config\.visible \{[\s\S]*combat_watcher\.lock\(\)\.take\(\)/,
  );
});

test("Focus runtime events do not fan out into Kikimeter webviews", () => {
  assert.doesNotMatch(nativeSource, /emit_all\("runtime_snapshot"/);
  assert.doesNotMatch(nativeSource, /emit_all\("turn_event"/);
});

test("notification flash updates are event-driven", () => {
  assert.doesNotMatch(notificationOverlaySource, /setInterval\(/);
});
