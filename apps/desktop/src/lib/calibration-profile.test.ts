import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
const calibration = readFileSync(new URL('../CalibrationOverlay.svelte', import.meta.url), 'utf8');
const app = readFileSync(new URL('../App.svelte', import.meta.url), 'utf8');
const api = readFileSync(new URL('./api.ts', import.meta.url), 'utf8');
test('calibrator exposes timeline and PA/PM targets and saves their regions', () => {
  for (const target of ['"timeline"', '"pa_pm"', 'saveTimelineRegion', 'savePaPmRegion'])
    assert.ok(calibration.includes(target));
  for (const command of ['save_timeline_region', 'save_pa_pm_region'])
    assert.ok(api.includes(command));
  assert.doesNotMatch(calibration, /passColors|extractTopColors/);
});
test('OCR profiles expose the bounded scan interval', () => {
  assert.match(app, /Intervalle de détection/);
  assert.match(app, /min="200"/);
  assert.match(app, /setScanInterval/);
});
