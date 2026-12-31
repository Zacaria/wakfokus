import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  spellEffects,
  stasisBonus,
  isInert,
  spellsByDanger,
  rangeLabel,
  type Monster,
} from './stratfu.ts';

const mob = (over: Partial<Monster> = {}): Monster => ({
  name: 'Mob',
  level: [10, 12],
  hp: [100, 1],
  armor: 0,
  pa: 6,
  pm: 3,
  mastery: { fire: 10 },
  resistances: { fire: [100, 0] },
  spells: [],
  ...over,
});

test('effets de sort lisibles : sans identifiants internes ni doublon des dégâts', () => {
  assert.deepEqual(spellEffects(['[#charac RES_AIR_PERCENT] -15 Résistance Air']), [
    '-15 Résistance Air',
  ]);
  assert.deepEqual(spellEffects(['Applique [[st:3434:1|Phéromones]]']), ['Applique Phéromones']);
  assert.deepEqual(
    spellEffects(['Dommage [el3]: 12.5', '↳ Dommage [el1]: 3', '[enemy] Dommage [el2]: 4']),
    [],
  );
  assert.deepEqual(spellEffects(['Soin [el0] (Vol de vie): -1']), ['Vol de vie']);
  assert.deepEqual(
    spellEffects([
      'Si dégâts [el3] sup. à [el4]:',
      'Si [caster] [st:3454|Seconde Maîtrise - Air]:',
    ]),
    ['Si dégâts Terre sup. à Air :', 'Si lanceur Seconde Maîtrise - Air :'],
  );
  assert.deepEqual(spellEffects(['[#charac MP] -2 PM', '[#charac MP] -2 PM']), ['-2 PM']);
  assert.deepEqual(spellEffects(['Applique Venin (À chaque mouvement, par PM utilisé:)']), [
    'Applique Venin (À chaque mouvement, par PM utilisé)',
  ]);
});
test('bonus PA/PM du stasis', () => {
  assert.deepEqual([1, 4, 5, 8, 9, 10].map(stasisBonus), [0, 0, 1, 1, 2, 3]);
});
test('une entité sans sorts, PA, PM ni résistance est rangée à part', () => {
  assert.equal(isInert(mob({ pa: 0, pm: 0, resistances: { fire: [0, 0] } })), true);
  assert.equal(isInert(mob()), false);
});
test('les sorts les plus dangereux passent en premier', () => {
  const spells = [
    { name: 'Soin', pa: 2, range: [0, 0], damage: [], effects: [] },
    {
      name: 'Faible',
      pa: 3,
      range: [1, 1],
      damage: [{ element: 'Feu', base: 5, slope: 0 }],
      effects: [],
    },
    {
      name: 'Fort',
      pa: 4,
      range: [1, 3],
      damage: [{ element: 'Eau', base: 50, slope: 0 }],
      effects: [],
    },
  ];
  assert.deepEqual(
    spellsByDanger(mob({ spells }), 10, 3, 'salles').map((s) => s.spell.name),
    ['Fort', 'Faible', 'Soin'],
  );
});
test('portée compacte', () => {
  assert.equal(rangeLabel([1, 4]), '1–4');
  assert.equal(rangeLabel([2, 2]), '2');
});
test('aucun select natif dans WakFocus', () => {
  const panel = readFileSync(new URL('../KikimeterStratfu.svelte', import.meta.url), 'utf8');
  assert.doesNotMatch(panel, /<select/);
  assert.match(panel, /role="radiogroup"/);
  assert.match(panel, /aria-expanded=\{settingsOpen\}/);
});
