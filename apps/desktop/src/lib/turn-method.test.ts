import test from 'node:test';
import assert from 'node:assert/strict';
import { ocrStatusText } from './turn-method.ts';
import { visibleTabs } from './route.ts';
import type { RuntimeSnapshot, UserConfig } from './types';

const config = {
  detection: { pass_detection_enabled: true, pass_template: null, ocr_enabled: false },
} as unknown as UserConfig;
const runtime = {
  permission: 'granted',
  ocr_models_missing: false,
  windows: [{ screen: { in_fight: false } }],
} as unknown as RuntimeSnapshot;
test('OCR status reports the most actionable state', () => {
  assert.match(
    ocrStatusText({ ...runtime, permission: 'screen_recording_required' }, config).text,
    /Autorisez/,
  );
  assert.match(ocrStatusText({ ...runtime, windows: [] }, config).text, /En attente d'une fenêtre/);
  assert.match(ocrStatusText(runtime, config).text, /Calibrez/);
  assert.match(
    ocrStatusText({ ...runtime, ocr_models_missing: true }, {
      detection: { ...config.detection, pass_template: {}, ocr_enabled: true },
    } as unknown as UserConfig).text,
    /Modèles/,
  );
  assert.match(
    ocrStatusText(runtime, {
      detection: { pass_detection_enabled: false, ocr_enabled: false },
    } as unknown as UserConfig).text,
    /Activez/,
  );
  const ready = { detection: { ...config.detection, pass_template: {} } } as unknown as UserConfig;
  assert.equal(ocrStatusText(runtime, ready).text, "Prêt. En attente d'un combat.");
  assert.equal(
    ocrStatusText({ ...runtime, windows: [{ screen: { in_fight: true } }] }, ready).text,
    'Combat détecté.',
  );
});
test('OCR tab exists only for OCR and follows statistics', () => {
  assert.equal(visibleTabs('journal').includes('ocr'), false);
  assert.deepEqual(visibleTabs('ocr').slice(2, 5), ['statistiques', 'ocr', 'diagnostic']);
});
