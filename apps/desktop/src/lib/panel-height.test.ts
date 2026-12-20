import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { panelMaxHeight } from './panel-height.ts';

const panel = readFileSync(new URL('../KikimeterStratfu.svelte', import.meta.url), 'utf8');

test('panneau Monstres : sans réglage, il suit son contenu jusqu’à la hauteur de l’écran', () => {
  assert.equal(panelMaxHeight(900, null), 900);
});

test('panneau Monstres : la hauteur réglée plafonne sans figer ni dépasser l’écran', () => {
  assert.equal(panelMaxHeight(900, 703), 703);
  assert.equal(panelMaxHeight(600, 703), 600);
  assert.equal(panelMaxHeight(900, 40), 120);
});

test('panneau Monstres : aucune hauteur fixe, seulement un plafond', () => {
  assert.doesNotMatch(panel, /style:height=/);
  assert.match(panel, /style:max-height=\{`\$\{maxHeight\}px`\}/);
});

test('panneau Monstres : poignée en trait fin, zone de saisie invisible', () => {
  const grip = panel.match(/\.resize-grip \{([^}]*)\}/)?.[1] ?? '';
  const height = Number(grip.match(/(?:^|;|\s)height:(\d+)px/)?.[1]);
  assert.ok(height <= 8, `poignée de ${height} px`);
  assert.match(panel, /\.resize-grip span \{[^}]*height:2px/);
  assert.match(panel, /\.resize-grip::before \{[^}]*inset:/);
});
