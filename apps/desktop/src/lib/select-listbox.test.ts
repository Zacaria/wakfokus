import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { nextIndex } from './components/ui/select/listbox.ts';

test('arrow navigation clamps to the available options', () => {
  assert.equal(nextIndex('ArrowDown', 0, 3), 1);
  assert.equal(nextIndex('ArrowDown', 2, 3), 2);
  assert.equal(nextIndex('ArrowUp', 1, 3), 0);
  assert.equal(nextIndex('ArrowUp', 0, 3), 0);
  assert.equal(nextIndex('ArrowDown', -1, 3), 0);
  assert.equal(nextIndex('ArrowUp', 0, 0), null);
});

test('Home and End jump to boundaries; other keys are ignored', () => {
  assert.equal(nextIndex('Home', 1, 3), 0);
  assert.equal(nextIndex('End', 1, 3), 2);
  assert.equal(nextIndex('End', 0, 0), null);
  assert.equal(nextIndex('Escape', 1, 3), null);
});

test('Svelte sources contain no native select elements', async () => {
  const root = join(dirname(fileURLToPath(import.meta.url)), '..');
  async function walk(dir: string): Promise<string[]> {
    const entries = await readdir(dir, { withFileTypes: true });
    const files = await Promise.all(
      entries.map(async (entry) => {
        const path = join(dir, entry.name);
        if (entry.isDirectory()) return walk(path);
        if (
          entry.isFile() &&
          path.endsWith('.svelte') &&
          /<select\b/.test(await readFile(path, 'utf8'))
        ) {
          return [relative(root, path)];
        }
        return [];
      }),
    );
    return files.flat();
  }
  assert.deepEqual(await walk(root), []);
});
