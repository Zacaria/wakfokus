import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const calibrationSource = readFileSync(
  new URL("../CalibrationOverlay.svelte", import.meta.url),
  "utf8",
);
const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");
const apiSource = readFileSync(new URL("./api.ts", import.meta.url), "utf8");
const nativeSource = readFileSync(
  new URL("../../src-tauri/src/main.rs", import.meta.url),
  "utf8",
);

test("calibrator exposes profile-backed timeline and PA/PM targets", () => {
  assert.match(calibrationSource, /"timeline"/);
  assert.match(calibrationSource, /"pa_pm"/);
  assert.match(calibrationSource, /saveTimelineRegion/);
  assert.match(calibrationSource, /savePaPmRegion/);
  assert.match(calibrationSource, /saveTimelineRegion\(activeRegion, context\.window\.handle\)/);
  assert.match(calibrationSource, /savePaPmRegion\(activeRegion, context\.window\.handle\)/);
  assert.match(apiSource, /save_timeline_region/);
  assert.match(apiSource, /save_pa_pm_region/);
});

test("profile UI exposes the bounded Focus scan interval", () => {
  assert.match(appSource, /Intervalle de détection/);
  assert.match(appSource, /min="200"/);
  assert.match(appSource, /setScanInterval/);
});

test("calibration resets restore fallbacks without requiring a live Wakfu window", () => {
  for (const command of [
    "save_player_name_region",
    "save_timeline_region",
    "save_pa_pm_region",
  ]) {
    const body = nativeSource.match(
      new RegExp(`fn ${command}[\\s\\S]*?\\n}\\n`),
    )?.[0] ?? "";
    assert.match(body, /let stored_region = if let Some\(region\) = region/);
    assert.match(body, /else \{\s*None\s*}/);
  }
});