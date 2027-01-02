import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ALERTS, spokenText, unspoken } from './souffleur.ts';

test('alertes et annonces françaises', () => {
  assert.deepEqual(
    ALERTS.map(({ kind }) => spokenText(kind)),
    [
      'Pointe affûtée prête',
      'Résistance Champêtre tombée',
      'Balise affûtée tombée',
      'Puissance draconique tombée',
    ],
  );
});

test('alertes non prononcées, de la plus ancienne à la plus récente', () => {
  const alerts = [3, 2, 1].map((id) => ({ id, kind: 'pointe_affutee' as const, actor: 'Nim' }));
  assert.deepEqual(
    unspoken(1, alerts).map((alert) => alert.id),
    [2, 3],
  );
  assert.deepEqual(unspoken(3, alerts), []);
});
