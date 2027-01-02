import test from 'node:test';
import assert from 'node:assert/strict';
import { parseRoute, formatRoute } from './route.ts';

test('routes round trip and reject invalid input', () => {
  assert.deepEqual(parseRoute('#onglet=statistiques&combat=12'), {
    tab: 'statistiques',
    combat: 12,
  });
  assert.equal(formatRoute({ tab: 'statistiques', combat: 12 }), '#onglet=statistiques&combat=12');
  assert.deepEqual(parseRoute('#onglet=profils'), { tab: 'parametres' });
  assert.deepEqual(parseRoute('#onglet=souffleur'), { tab: 'souffleur' });
  assert.deepEqual(parseRoute('#onglet=journal'), { tab: 'journal' });
  assert.deepEqual(parseRoute('#onglet=unknown&combat=-1'), { tab: 'parametres' });
  assert.deepEqual(parseRoute('#onglet=kikimeter&combat=1oops'), { tab: 'kikimeter' });
});
