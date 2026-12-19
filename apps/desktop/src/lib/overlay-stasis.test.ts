import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const source = (name: string) => readFileSync(new URL(`../${name}.svelte`, import.meta.url), 'utf8');

test('Kikimeter garde les maxima indépendants et une animation ralentie', () => {
  const meter = source('Kikimeter');
  assert.match(meter, /maximumValues\[metric\.id\]/);
  assert.match(meter, /use:countTo/);
  assert.match(meter, /motionScale\(\)/);
  assert.match(meter, /--dz-\$\{metric\.id\}-2/);
  assert.doesNotMatch(meter, /transition-duration:\s*\.01ms/);
  assert.match(meter, /Combat partiel/);
});

test('aide de combat : onglets clavier et états nommés', () => {
  const panel = source('KikimeterStratfu');
  assert.match(panel, /role="tablist"/);
  assert.match(panel, /on:keydown=\{tabKeys\}/);
  assert.match(panel, /Aucun monstre en combat/);
  assert.match(panel, /Chargement des données/);
  assert.match(panel, /Réessayer/);
});

test('notification et calibration expliquent leurs états', () => {
  assert.match(source('Overlay'), /describeEvent\("player_turn", currentName\)/);
  assert.match(source('KikimeterHandle'), /Rouvrir le Kikimeter/);
  const calibration = source('CalibrationOverlay');
  assert.match(calibration, /event.key === 'Escape'/);
  assert.match(calibration, /Zone enregistrée/);
  assert.match(calibration, /Capture impossible/);
});
