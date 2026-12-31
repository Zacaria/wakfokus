import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { monsterImages } from './stratfu.ts';

test('monster image tries Ankama, then Stratfu, then the bundled portrait', () => {
  assert.deepEqual(monsterImages(100200001, '/data/stratfu/img/a.webp'), [
    'https://static.ankama.com/wakfu/portal/game/monster/200/100200001.png',
    'https://stratfu.fr/data/monsters/100200001.png',
    '/data/stratfu/img/a.webp',
  ]);
  assert.deepEqual(monsterImages(null, null), []);
  assert.deepEqual(monsterImages(-3 as number, null), []);
  assert.deepEqual(monsterImages(1.5 as number, null), []);
});

test('remote monster images are allowed by the CSP and shown beside the sheet', () => {
  const conf = JSON.parse(
    readFileSync(new URL('../../src-tauri/tauri.conf.json', import.meta.url), 'utf8'),
  );
  assert.match(
    conf.tauri.security.csp,
    /img-src 'self' data: https:\/\/static\.ankama\.com https:\/\/stratfu\.fr;/,
  );
  const panel = readFileSync(new URL('../KikimeterStratfu.svelte', import.meta.url), 'utf8');
  assert.match(panel, /monsterImages\(/);
  assert.match(panel, /class="[^"]*mob-fallback"/);
});
