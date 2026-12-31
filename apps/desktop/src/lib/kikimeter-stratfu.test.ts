import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('Kikimeter owns an expandable Stratfu panel instead of separate windows', () => {
  const source = readFileSync(new URL('../Kikimeter.svelte', import.meta.url), 'utf8');
  const config = JSON.parse(
    readFileSync(new URL('../../src-tauri/tauri.conf.json', import.meta.url), 'utf8'),
  );
  assert.match(source, /aria-label="Monstres et donjon"/);
  assert.match(source, /aria-expanded=/);
  assert.match(source, /<KikimeterStratfu/);
  assert.ok(
    !config.tauri.windows.some((window: { label: string }) =>
      ['monsters', 'dungeon'].includes(window.label),
    ),
  );
});
