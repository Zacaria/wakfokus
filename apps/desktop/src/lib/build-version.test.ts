import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { buildLabel, resolveCommit } from './build-version.ts';

const appSource = readFileSync(new URL('../App.svelte', import.meta.url), 'utf8');
const attributes = readFileSync(new URL('../../../../.gitattributes', import.meta.url), 'utf8');

test('the label reads version then short commit', () => {
  assert.equal(buildLabel('0.1.0', '2e16885'), 'v0.1.0 · 2e16885');
  assert.equal(buildLabel('0.1.0', ''), 'v0.1.0');
});

test('the commit comes from the environment, then git, then the archive stamp', () => {
  assert.equal(
    resolveCommit({ env: 'abc1234', git: () => 'def5678', stamp: '0123456' }),
    'abc1234',
  );
  assert.equal(resolveCommit({ env: '', git: () => 'def5678', stamp: '0123456' }), 'def5678');
  assert.equal(
    resolveCommit({
      git: () => {
        throw new Error('no repo');
      },
      stamp: '0123456\n',
    }),
    '0123456',
  );
  assert.equal(
    resolveCommit({
      git: () => {
        throw new Error('no repo');
      },
      stamp: '$Format:%h$',
    }),
    '',
  );
});

test('git archive stamps the commit for builds without a repository', () => {
  assert.match(attributes, /apps\/desktop\/build-commit\.txt\s+export-subst/);
  assert.equal(
    readFileSync(new URL('../../build-commit.txt', import.meta.url), 'utf8').trim(),
    '$Format:%h$',
  );
});

test('the main window shows the build in its footer', () => {
  assert.match(
    appSource,
    /<footer[^>]*data-build-version[^>]*>\{buildLabel\(__WAKFOCUS_VERSION__, __WAKFOCUS_COMMIT__\)\}<\/footer>/,
  );
  assert.ok(
    appSource.indexOf('data-build-version') > appSource.indexOf('</Tabs>'),
    'footer sits under the tabs',
  );
});
