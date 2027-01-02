import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ALERTS, frenchVoice, huntValue, spokenText, unspoken } from './souffleur.ts';

test('ancienneté des objets chassés', () => {
  assert.equal(huntValue(null), 'pas encore');
  assert.equal(huntValue(0), 'ce combat');
  assert.equal(huntValue(6), 'il y a 6');
  assert.equal(huntValue(1234), 'il y a 1 234');
});

test('une voix française est choisie, Thomas avant les voix robotiques', () => {
  const daniel = { name: 'Daniel', lang: 'en-GB' };
  const eddy = { name: 'Eddy (French (France))', lang: 'fr-FR' };
  const thomas = { name: 'Thomas', lang: 'fr-FR' };
  assert.equal(frenchVoice([daniel, eddy, thomas]), thomas);
  assert.equal(frenchVoice([daniel, eddy]), eddy);
  assert.equal(frenchVoice([daniel]), null);
});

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
    unspoken(new Set([1, 3]), alerts).map((alert) => alert.id),
    [2],
  );
  assert.deepEqual(unspoken(new Set([1, 2, 3]), alerts), []);
});
