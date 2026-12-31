import test from 'node:test';
import assert from 'node:assert/strict';
import { bayerCells } from './dither.ts';

test('Bayer levels fill precisely the expected cells', () => {
  assert.deepEqual(bayerCells(4), [
    true,
    false,
    true,
    false,
    false,
    false,
    false,
    false,
    true,
    false,
    true,
    false,
    false,
    false,
    false,
    false,
  ]);
  assert.equal(bayerCells(8).filter(Boolean).length, 8);
  assert.equal(bayerCells(12).filter(Boolean).length, 12);
  assert.equal(bayerCells(0).filter(Boolean).length, 0);
  assert.equal(bayerCells(16).filter(Boolean).length, 16);
});
