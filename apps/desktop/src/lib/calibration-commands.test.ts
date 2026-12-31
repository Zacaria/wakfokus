import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
const native = readFileSync(new URL('../../src-tauri/src/main.rs', import.meta.url), 'utf8');
test('native calibration and profile commands are registered', () => {
  for (const command of [
    'get_calibration_context',
    'capture_calibration_region',
    'save_pass_region',
    'save_player_name_region',
    'save_timeline_region',
    'save_pa_pm_region',
    'set_match_threshold',
    'set_pass_detection_enabled',
    'set_scan_interval',
    'set_ocr_sample_interval',
    'set_ocr_confirmations',
    'set_template_size',
    'set_ocr_enabled',
    'save_profile',
    'load_profile',
    'delete_profile',
    'set_turn_method',
  ]) {
    assert.match(native, new RegExp(`\\b${command}\\b`), command);
  }
});
