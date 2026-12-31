import assert from 'node:assert/strict';
import test from 'node:test';
import { tabIndexForKey } from './components/ui/tabs/navigation.ts';
import { motionScale } from './motion.ts';

test('tabs wrap arrows, support endpoints, and ignore other keys', () => {
  assert.equal(tabIndexForKey('ArrowRight', 2, 3), 0);
  assert.equal(tabIndexForKey('ArrowLeft', 0, 3), 2);
  assert.equal(tabIndexForKey('Home', 2, 3), 0);
  assert.equal(tabIndexForKey('End', 0, 3), 2);
  assert.equal(tabIndexForKey('Enter', 0, 3), null);
  assert.equal(tabIndexForKey('Home', 0, 0), null);
});

test('motion module is safe without window and slows reduced motion', () => {
  assert.equal(motionScale(), 1);
  const original = Object.getOwnPropertyDescriptor(globalThis, 'window');
  try {
    Object.defineProperty(globalThis, 'window', {
      configurable: true,
      value: { matchMedia: () => ({ matches: true }) },
    });
    assert.equal(motionScale(), 1.6);
    Object.defineProperty(globalThis, 'window', {
      configurable: true,
      value: { matchMedia: () => ({ matches: false }) },
    });
    assert.equal(motionScale(), 1);
  } finally {
    if (original) Object.defineProperty(globalThis, 'window', original);
    else Reflect.deleteProperty(globalThis, 'window');
  }
});
