import test from 'node:test';
import assert from 'node:assert/strict';
import { setupSteps, currentStep } from './setup.ts';
import type { TurnFollowPayload } from './types.ts';

const base = {
  enabled: true,
  java_option: '',
  signal: 'missing',
  last_character: null,
  last_turn_at: null,
  error: null,
  game_dir: null,
  needs_accessibility: true,
} satisfies TurnFollowPayload;
test('setup progression derives from observed state', () => {
  const initial = setupSteps(base, 'accessibility_required');
  assert.deepEqual(
    initial.map((s) => [s.id, s.done]),
    [
      ['game', false],
      ['accessibility', false],
      ['java', false],
      ['turn', false],
    ],
  );
  assert.equal(currentStep(initial), 'game');
  const found = { ...base, game_dir: '/demo/Wakfu' };
  assert.equal(currentStep(setupSteps(found, 'accessibility_required')), 'accessibility');
  const waiting = { ...found, signal: 'waiting' as const };
  assert.equal(currentStep(setupSteps(waiting, 'granted')), 'turn');
  assert.equal(currentStep(setupSteps({ ...waiting, signal: 'received' }, 'granted')), null);
  assert.equal(currentStep(setupSteps({ ...found, last_turn_at: '2026-01-01' }, 'granted')), null);
  assert.deepEqual(
    setupSteps({ ...base, needs_accessibility: false }, 'unknown').map((s) => s.id),
    ['game', 'java', 'turn'],
  );
});
