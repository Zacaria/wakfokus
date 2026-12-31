import assert from 'node:assert/strict';
import { readFileSync, statSync } from 'node:fs';
import test from 'node:test';
import type { KikimeterCharacterHistory } from './types.ts';
import {
  historyMetricValue,
  rankHistoryCharacters,
  toggleHistoryMetric,
  toggleHistorySelection,
} from './kikimeter.ts';

const appSource = readFileSync(new URL('../App.svelte', import.meta.url), 'utf8');
const tauriConfig = readFileSync(
  new URL('../../src-tauri/tauri.conf.json', import.meta.url),
  'utf8',
);

const characters: KikimeterCharacterHistory[] = [
  {
    name: 'Alpha',
    damage_dealt: 900,
    damage_received: 90,
    healing: 30,
    shields: 0,
    fights: 3,
    eliminations: 4,
    suffered_kos: 0,
  },
  {
    name: 'Beta',
    damage_dealt: 800,
    damage_received: 120,
    healing: 0,
    shields: 60,
    fights: 2,
    eliminations: 1,
    suffered_kos: 1,
  },
];

test('history comparison derives honest per-fight values', () => {
  assert.equal(historyMetricValue(characters[0], 'damage_dealt', false), 900);
  assert.equal(historyMetricValue(characters[0], 'damage_dealt', true), 300);
  assert.equal(historyMetricValue({ ...characters[0], fights: 0 }, 'damage_dealt', true), 0);
});

test('history comparison preserves fractional per-fight values', () => {
  assert.equal(
    historyMetricValue({ ...characters[0], damage_dealt: 1_000 }, 'damage_dealt', true),
    1_000 / 3,
  );
});

test('history comparison ranks the selected metric and breaks ties by name', () => {
  assert.deepEqual(
    rankHistoryCharacters(characters, 'damage_received', false).map(({ name }) => name),
    ['Beta', 'Alpha'],
  );
  assert.deepEqual(
    rankHistoryCharacters(
      [characters[0], { ...characters[1], damage_dealt: 600 }],
      'damage_dealt',
      true,
    ).map(({ name }) => name),
    ['Alpha', 'Beta'],
  );
});

test('history comparison selection is capped without dropping existing choices', () => {
  assert.deepEqual(toggleHistorySelection(['Alpha'], 'Beta'), ['Alpha', 'Beta']);
  assert.deepEqual(toggleHistorySelection(['Alpha', 'Beta'], 'Alpha'), ['Beta']);
  assert.deepEqual(toggleHistorySelection(['A', 'B', 'C', 'D', 'E', 'F'], 'G'), [
    'A',
    'B',
    'C',
    'D',
    'E',
    'F',
  ]);
});

test('metric toggles support grouped views while always retaining one metric', () => {
  assert.deepEqual(toggleHistoryMetric(['damage_dealt', 'healing'], 'damage_received'), [
    'damage_dealt',
    'damage_received',
    'healing',
  ]);
  assert.deepEqual(toggleHistoryMetric(['damage_dealt', 'healing'], 'damage_dealt'), ['healing']);
  assert.deepEqual(toggleHistoryMetric(['healing'], 'healing'), ['healing']);
});

test('character history has a dedicated scalable Statistics tab', () => {
  assert.match(appSource, /TabsTrigger value="statistiques">Statistiques/);
  assert.match(appSource, /value="statistiques"/);
  assert.match(appSource, /placeholder="Rechercher un personnage"/);
  assert.match(appSource, /selectedStatisticsCharacters\.length >= 6/);
  assert.match(appSource, /KIKIMETER_COMPARISON_METRICS as metric/);
  assert.match(appSource, /visibleStatisticsMetrics as metric/);
  assert.match(appSource, /selectedStatisticsMetrics\.includes\(metric\.id\)/);
  assert.match(appSource, /\/assets\/kikimeter\/counts\/fights\.png/);
  assert.match(appSource, /\/assets\/kikimeter\/counts\/eliminations\.png/);
  assert.match(appSource, /\/assets\/kikimeter\/counts\/suffered-ko\.png/);
  assert.match(appSource, /\/assets\/kikimeter\/counts\/reset\.png/);
  assert.match(appSource, /character\.eliminations/);
  assert.match(appSource, /selectedStatisticsEliminations/);
  assert.match(appSource, />Totaux</);
  assert.match(appSource, />Par combat</);
});

test('icon-only count metadata ships every generated runtime asset', () => {
  for (const file of ['fights.png', 'eliminations.png', 'suffered-ko.png', 'reset.png']) {
    const asset = new URL(`../../public/assets/kikimeter/counts/${file}`, import.meta.url);
    assert.ok(statSync(asset).size > 0, `${file} is empty`);
  }
  assert.match(appSource, /h-\[18px\] w-\[18px\]/);
  assert.match(appSource, /aria-label=\{`\$\{character\.eliminations\} élimination/);
});

test('main WakFocus window is wide and resizable for comparison graphs', () => {
  const config = JSON.parse(tauriConfig) as {
    tauri: { windows: Array<Record<string, unknown>> };
  };
  const main = config.tauri.windows.find((window) => window.label === 'main');
  assert.ok(main);
  assert.equal(main.resizable, true);
  assert.ok(Number(main.width) >= 960);
  assert.ok(Number(main.height) >= 680);
});
