import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const source = (name: string) => readFileSync(new URL(`../${name}.svelte`, import.meta.url), 'utf8');

test('Kikimeter garde les maxima indépendants et une animation ralentie', () => {
  const meter = source('Kikimeter');
  assert.match(meter, /maximumValues\[metric\.id\]/);
  assert.match(meter, /use:countTo/);
  assert.match(meter, /motionScale\(\)/);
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

test('Kikimeter : jauges pleines sans trame, pour lire le chiffre', () => {
  const meter = source('Kikimeter');
  assert.doesNotMatch(meter, /--dz-|metric-dither/);
  assert.doesNotMatch(meter, /\.bar-fill::(before|after)/);
  const app = source('App');
  assert.doesNotMatch(app, /--bar-dither|\.history-bar::after/);
});

test('Kikimeter : poignée dans la barre d\'outils, entre la navigation et les boutons, sans chevauchement', () => {
  const meter = source('Kikimeter');
  const toolbar = meter.match(/<div class="meter-toolbar"[\s\S]*?<section class="ranked">/)?.[0] ?? '';
  const nav = toolbar.indexOf('class="history-nav"');
  const handle = toolbar.indexOf('class="overlay-drag-handle"');
  const tail = toolbar.indexOf('class="toolbar-tail"');
  assert.ok(nav >= 0 && handle > nav && tail > handle, 'poignée entre history-nav et toolbar-tail');
  assert.doesNotMatch(meter, /\.overlay-drag-handle \{[^}]*position: absolute/);
});

test('Kikimeter : boutons discrets (26 px) et têtes de 40 px', () => {
  const meter = source('Kikimeter');
  assert.match(meter, /\.overlay-drag-handle, \.next-window, \.history-arrow \{[^}]*width: 26px;[^}]*height: 26px;/);
  assert.match(meter, /<KikiHead className="class-face" size=\{40\}/);
  assert.match(meter, /:global\(\.class-face\), \.class-fallback \{ width: 40px; height: 40px; flex: 0 0 40px; \}/);
});
