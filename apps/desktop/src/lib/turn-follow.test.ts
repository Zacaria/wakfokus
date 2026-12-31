import test from 'node:test';
import assert from 'node:assert/strict';
import { turnFollowText } from './turn-follow.ts';
import type { TurnFollowPayload } from './types.ts';
const base: TurnFollowPayload = {
  game_dir: null,
  needs_accessibility: false,
  enabled: false,
  java_option: '',
  signal: 'off',
  last_character: null,
  last_turn_at: null,
  error: null,
};
test('signal text covers all states and errors', () => {
  assert.equal(turnFollowText(base).text, 'Suivi désactivé');
  assert.match(turnFollowText({ ...base, signal: 'missing' }).text, /Vérifiez l'option Java/);
  assert.match(turnFollowText({ ...base, signal: 'waiting' }).text, /En attente du premier tour/);
  assert.equal(turnFollowText({ ...base, signal: 'received' }).text, 'Signal reçu');
  assert.match(
    turnFollowText({
      ...base,
      signal: 'received',
      last_character: 'Fae-Lin',
      last_turn_at: '2026-12-22T12:30:00Z',
    }).text,
    /tour de Fae-Lin à \d\d:\d\d/,
  );
  assert.deepEqual(turnFollowText({ ...base, error: 'Erreur' }), { tone: 'error', text: 'Erreur' });
});
