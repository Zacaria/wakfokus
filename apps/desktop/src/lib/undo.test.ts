import test from 'node:test';
import assert from 'node:assert/strict';
import { get } from 'svelte/store';
import { toasts } from './components/ui/toast/store.ts';
import { deferWithUndo, flushPending, pendingRemovals } from './undo.ts';

test('undo prevents execution', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let calls = 0;
  deferWithUndo({
    key: 'cancel',
    message: 'Supprimé',
    run: () => {
      calls++;
    },
  });
  assert.equal(get(pendingRemovals).has('cancel'), true);
  get(toasts).at(-1)?.action?.run();
  t.mock.timers.tick(6000);
  await Promise.resolve();
  assert.equal(calls, 0);
  assert.equal(get(pendingRemovals).has('cancel'), false);
});

test('delay and flush execute exactly once', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let calls = 0;
  deferWithUndo({
    key: 'delay',
    message: 'Supprimé',
    run: () => {
      calls++;
    },
  });
  t.mock.timers.tick(6000);
  await Promise.resolve();
  assert.equal(calls, 1);
  deferWithUndo({
    key: 'flush',
    message: 'Supprimé',
    run: () => {
      calls++;
    },
  });
  await flushPending();
  t.mock.timers.tick(6000);
  assert.equal(calls, 2);
});

test('failed action restores the item and reports the error', async () => {
  deferWithUndo({
    key: 'failed',
    message: 'Supprimé',
    run: async () => {
      throw new Error('test');
    },
  });
  await flushPending();
  assert.equal(get(pendingRemovals).has('failed'), false);
  assert.equal(get(toasts).at(-1)?.variant, 'error');
});
