import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { promisify } from 'node:util';
import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte';
import { createServer } from 'vite';

const desktop = resolve(import.meta.dirname, '../..');
const settings = [
  ['Afficher le Kikimeter en jeu', false, 'setKikimeterVisible'],
  ['Toujours au premier plan', true, 'setKikimeterAlwaysOnTop'],
  ['Clic au travers', true, 'setKikimeterClickThrough'],
  ['Détecter le bouton Passer', true, 'handlePassDetectionToggle'],
  ['Lire le nom du personnage', true, 'handleOcrToggle'],
] as const;

async function getRows() {
  const source = await readFile(join(desktop, 'src/App.svelte'), 'utf8');
  return settings.map(([name, description, handler]) => {
    const row = source.match(
      new RegExp(
        `<(?<tag>div|label) class="setting-row"><span><strong>${name}</strong>[\\s\\S]*?<\\/\\k<tag>>`,
      ),
    )?.[0];
    assert.ok(row, `missing row: ${name}`);
    assert.match(row, new RegExp(`<Switch[^>]*ariaLabel="${name}"`), name);
    assert.ok(row.includes(handler), `wrong handler: ${name}`);
    assert.equal(row.includes('<small>'), description, `description: ${name}`);
    return row;
  });
}

test('the five settings have labels wrapping their switches', async () => {
  const rows = await getRows();
  for (const [index, row] of rows.entries()) {
    assert.ok(row.startsWith('<label '), `${settings[index][0]} must be a label`);
  }
});

test('titles, descriptions and switches toggle once', {
  skip: !process.env.SETTING_ROWS_BROWSER,
}, async () => {
  const rows = (await getRows()).map((row, index) =>
    `<!-- svelte-ignore a11y-label-has-associated-control -->${row}`
      .replace(/checked=\{[^}]*\}/, 'checked={false}')
      .replace(/on:change=\{.*?\} \/>/, `on:change={() => record(${index})} />`),
  );
  const dir = await mkdtemp(join(tmpdir(), 'setting-rows-'));
  let server: Awaited<ReturnType<typeof createServer>> | undefined;
  try {
    await writeFile(join(dir, 'package.json'), '{"type":"module","dependencies":{"svelte":"*"}}');
    await symlink(join(desktop, 'node_modules'), join(dir, 'node_modules'));
    await writeFile(
      join(dir, 'Fixture.svelte'),
      `<script>import Switch from '${join(desktop, 'src/lib/components/ui/switch/Switch.svelte')}'; let counts = [0,0,0,0,0]; function record(i) { counts[i]++; window.counts = counts; }</script>${rows.join('\n')}`,
    );
    await writeFile(
      join(dir, 'index.html'),
      `<div id="app"></div><pre id="result">pending</pre><script type="module">
      import Fixture from '/Fixture.svelte'; new Fixture({target: document.getElementById('app')});
      const wait = () => new Promise(resolve => setTimeout(resolve, 30));
      try {
        const rows = [...document.querySelectorAll('.setting-row')];
        if (rows.length !== 5) throw Error('expected five rows');
        for (let i = 0; i < rows.length; i++) {
          const toggle = rows[i].querySelector('[role=switch]');
          for (const selector of ['strong', ...(rows[i].querySelector('small') ? ['small'] : []), '[role=switch]']) {
            const before = toggle.getAttribute('aria-checked');
            const counts = [...(window.counts || [0,0,0,0,0])];
            rows[i].querySelector(selector).click(); await wait();
            if (toggle.getAttribute('aria-checked') === before) throw Error(i + ' ' + selector + ': switch did not toggle');
            if (window.counts.some((value, j) => value !== counts[j] + (j === i ? 1 : 0))) throw Error(i + ' ' + selector + ': wrong change count');
          }
        }
        document.getElementById('result').textContent = 'PASS';
      } catch (error) { document.getElementById('result').textContent = 'FAIL: ' + error.message; }
    </script>`,
    );
    server = await createServer({
      configFile: false,
      root: dir,
      plugins: [svelte({ preprocess: vitePreprocess() })],
      resolve: { alias: { $lib: join(desktop, 'src/lib') } },
      server: { host: '127.0.0.1', port: 0, fs: { allow: [dir, desktop] } },
      logLevel: 'silent',
    });
    await server.listen();
    const address = server.httpServer.address();
    const { stdout } = await promisify(execFile)(
      'chromium',
      [
        '--headless',
        '--no-sandbox',
        '--disable-gpu',
        '--disable-dev-shm-usage',
        '--virtual-time-budget=5000',
        '--dump-dom',
        `http://127.0.0.1:${address.port}/`,
      ],
      { timeout: 30000 },
    );
    assert.match(
      stdout,
      /<pre id="result">PASS<\/pre>/,
      stdout.match(/<pre id="result">.*?<\/pre>/)?.[0],
    );
  } finally {
    await server?.close();
    await rm(dir, { recursive: true, force: true });
  }
});
