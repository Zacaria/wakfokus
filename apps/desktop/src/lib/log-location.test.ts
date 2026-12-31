import { test } from 'node:test';
import assert from 'node:assert/strict';
import { logLocationLines } from './log-location.ts';

test('describes the actual and usual log location', () => {
  assert.deepEqual(
    logLocationLines({
      log_healthy: true,
      log_path: '/logs/wakfu.log',
      expected_log_path: '/logs/wakfu.log',
    }),
    ['Journal lu, à son emplacement habituel : /logs/wakfu.log'],
  );
  assert.deepEqual(
    logLocationLines({ log_healthy: true, log_path: '/other', expected_log_path: '/usual' }),
    ['Journal lu : /other', 'Emplacement habituel : /usual'],
  );
  assert.deepEqual(
    logLocationLines({ log_healthy: false, log_path: '/bad', expected_log_path: '/usual' }),
    ['Journal introuvable', 'Fichier choisi, illisible : /bad', 'Emplacement habituel : /usual'],
  );
  assert.deepEqual(
    logLocationLines({
      log_healthy: false,
      log_path: null,
      config: { log_path: '/chosen' },
      expected_log_path: '/usual',
    }),
    ['Journal introuvable', 'Fichier choisi, illisible : /chosen', 'Emplacement habituel : /usual'],
  );
  assert.deepEqual(logLocationLines({ log_healthy: false }), ['Journal introuvable']);
});
