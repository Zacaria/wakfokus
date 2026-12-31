import test from 'node:test';
import assert from 'node:assert/strict';
import { describeLogLine, describeEvent } from './journal.ts';

test('formats known journal entries and preserves unknown lines', () => {
  const date = '2026-12-19T13:14:15Z';
  const time = new Intl.DateTimeFormat('fr-FR', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  }).format(new Date(date));
  assert.deepEqual(describeLogLine(`${date}\tplayer_turn\tNim-Aster (Wakfu)`), {
    time,
    text: "C'est le tour de Nim-Aster",
  });
  assert.deepEqual(describeLogLine(`${date}\tpermission_required\tScreenRecordingRequired`), {
    time,
    text: "Autorisation manquante : Enregistrement de l'écran",
  });
  assert.deepEqual(describeLogLine(`${date}\tpermission_required\tAccessibilityRequired`), {
    time,
    text: 'Autorisation manquante : Accessibilité',
  });
  assert.deepEqual(describeLogLine(`${date}\tpermission_required\tUnknown`), {
    time,
    text: 'Autorisation manquante',
  });
  assert.deepEqual(describeLogLine('bad'), { time: '', text: 'bad' });
  assert.deepEqual(describeLogLine(`${date}\tother\tNim-Aster`), {
    time: '',
    text: `${date}\tother\tNim-Aster`,
  });
  assert.equal(describeEvent('end_turn', 'Fae-Lin'), 'Fin du tour de Fae-Lin');
  assert.equal(describeEvent('active_character_observed', 'Rook'), 'Personnage actif : Rook');
  assert.equal(describeEvent('active_character_cleared', ''), 'Aucun personnage actif');
  assert.equal(describeEvent('permission_restored', ''), 'Autorisations rétablies');
});
