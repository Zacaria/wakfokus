import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const appSource = readFileSync(new URL('../App.svelte', import.meta.url), 'utf8');

test('configuration tabs keep bounded scrolling in the resizable window', () => {
  assert.match(
    appSource,
    /className="min-h-0 flex-1 overflow-hidden !gap-0"/,
    'the tab shell must be allowed to shrink at the minimum window height',
  );

  for (const value of ['parametres', 'diagnostic']) {
    const content = new RegExp(
      `value="${value}"[\\s\\S]*?className="[^"]*min-h-0[^"]*flex-1[^"]*overflow-y-auto[^"]*"`,
    );
    assert.match(appSource, content, `${value} must own vertical scrolling`);
  }

  const stats = appSource.slice(
    appSource.indexOf('value="statistiques"\n'),
    appSource.indexOf('value="diagnostic"\n'),
  );
  assert.match(stats, /className="(?=[^"]*\bflex\b)(?=[^"]*\bflex-col\b)[^"]*"/);
  assert.match(stats, /<div class="[^"]*overflow-y-auto[^"]*" data-compact-targets>/);
  assert.ok(
    stats.indexOf('data-stats-chart') >= 0 &&
      stats.indexOf('data-stats-chart') < stats.indexOf('data-stats-totals'),
  );
  assert.match(
    appSource,
    /data-compact-targets[\s\S]*?class="[^"]*h-7 w-7[^"]*"[\s\S]*?class="[^"]*h-7 w-7/,
  );
});
