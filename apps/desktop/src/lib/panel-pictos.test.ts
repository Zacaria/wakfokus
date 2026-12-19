import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const panel = readFileSync(new URL('../KikimeterStratfu.svelte', import.meta.url), 'utf8');
const header = readFileSync(new URL('../Kikimeter.svelte', import.meta.url), 'utf8');
test('header has a boar and expanded state', () => {
  assert.match(header, /class="boar-dot"/);
  assert.doesNotMatch(header, /panel-chevron/);
  assert.match(header, /aria-expanded={expanded}/);
});
test('panel has pictograms and no resistance gauges', () => {
  assert.match(panel, /res-\$\{key\}\.png/);
  assert.match(panel, /element-\$\{icon\}\.png/);
  assert.match(panel, /panel\/pa\.png/);
  assert.match(panel, /panel\/pm\.png/);
  assert.doesNotMatch(panel, /class="resistance"/);
});
test('panel has screen bounded remembered keyboard and pointer resizing', () => {
  assert.match(panel, /window\.screen\.availHeight/);
  assert.match(panel, /wakfocus\.kikimeter\.panelHeight/);
  assert.match(panel, /setPointerCapture/);
  assert.match(panel, /ArrowUp/);
  assert.match(panel, /ArrowDown/);
  assert.match(panel, /Régler la hauteur du panneau/);
  assert.doesNotMatch(panel, /max-height:\s*380px/);
});
