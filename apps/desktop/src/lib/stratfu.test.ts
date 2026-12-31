import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  resistancePercent,
  scaleLevel,
  hpAtLevel,
  damageAtLevel,
  stripMarkup,
  findDungeon,
  imagePath,
} from './stratfu.ts';

test('résistance suit la formule Wakfu et son plafond', () => {
  assert.equal(resistancePercent(500), 67);
  assert.equal(resistancePercent(2000), 90);
  assert.equal(resistancePercent(2000, true), 98);
});
test('PV et résistances utilisent le niveau relatif au minimum', () => {
  assert.equal(scaleLevel([26523, 265], 160, 158), 27053);
  assert.equal(hpAtLevel([26523, 265], 160, 158, 3), 37874);
  assert.equal(hpAtLevel([100, 0], 1, 1, 3, 'duo'), 160);
});
test('dégâts utilisent le niveau absolu, la maîtrise et le stasis', () => {
  assert.equal(damageAtLevel({ base: 10, slope: 0.5 }, 160, 100, 3), 234);
});
test('texte sans balises ni marqueurs de jeu', () => {
  assert.equal(
    stripMarkup('<b>Armure</b> [#charac ARMOR] [[st:941:3|Brûlure]]'),
    'Armure ARMOR Brûlure',
  );
});
test('recherche de donjon et chemin image local', () => {
  assert.equal(findDungeon([{ slug: 'womewo', name: 'Womewo' }], 'womewo')?.name, 'Womewo');
  assert.equal(findDungeon([{ slug: 'womewo', name: 'Womewo' }], null), undefined);
  assert.equal(imagePath('/155/womewo/boss.png'), '/data/stratfu/img/155/womewo/boss.webp');
  assert.equal(imagePath('https://example.com/a.png'), '');
});
