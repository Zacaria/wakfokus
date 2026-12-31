// Raw 2x captures of the real Vite app on the fictional backend (docs/ux/tools/mock-tauri.mjs).
// Usage: pnpm dev (apps/desktop) with public/replay.json from the face_replay example, then
//   PW_MODULE=<playwright index.mjs> node docs/img/tools/capture.mjs <rawdir>
import fs from 'node:fs';
import path from 'node:path';
import { fixture, installMock, runtime, config } from '../../ux/tools/mock-tauri.mjs';
const out = process.argv[2];
if (!out) {
  console.error('Usage: node docs/img/tools/capture.mjs <rawdir>');
  process.exit(2);
}
const base = process.env.BASE ?? 'http://127.0.0.1:1420';
fs.mkdirSync(path.join(out, 'frames'), { recursive: true });
const pw = (await import(process.env.PW_MODULE ?? 'playwright')).default;
const browser = await pw.chromium.launch({
  executablePath: process.env.CHROMIUM ?? '/usr/bin/chromium',
  args: ['--no-sandbox'],
});
const external = new Set();
async function open(
  width,
  height,
  {
    signal = 'received',
    overrides,
    theme = 'dark',
    query = '',
    overlay = false,
    bg,
    settle = 1500,
  } = {},
) {
  const ctx = await browser.newContext({
    viewport: { width, height },
    deviceScaleFactor: 2,
    locale: 'fr-FR',
  });
  const page = await ctx.newPage();
  page.on('request', (r) => {
    const u = new URL(r.url());
    if (!['127.0.0.1', 'localhost'].includes(u.hostname) && u.protocol.startsWith('http'))
      external.add(r.url());
  });
  page.on('pageerror', (e) => console.error('pageerror', e.message));
  await installMock(page, {
    s: fixture(theme, false, signal, 'journal', overrides),
    label: query.match(/window=([^&]+)/)?.[1] ?? 'main',
    overlay,
  });
  if (bg)
    await page.addInitScript(
      (bg) =>
        document.addEventListener('DOMContentLoaded', () => {
          document.documentElement.style.background = bg;
        }),
      bg,
    );
  await page.goto(`${base}/index.html${query ? '?' + query : ''}`, { waitUntil: 'networkidle' });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(settle);
  return { page, ctx };
}
const shot = (page, name) =>
  page.screenshot({ path: path.join(out, name + '.png') }).then(() => console.log(name));
const tab = async (page, label) => {
  await page.getByRole('tab', { name: label, exact: true }).click();
  await page.waitForTimeout(1200);
};

// Main window, 1040 x 720 (its default size).
for (const theme of ['dark', 'light']) {
  const { page, ctx } = await open(1040, 720, { theme });
  await shot(page, `main-${theme}-parametres`);
  if (theme === 'dark')
    for (const [label, id] of [
      ['Statistiques', 'statistiques'],
      ['Kikimeter', 'kikimeter'],
      ['Journal', 'journal'],
      ['Diagnostic', 'diagnostic'],
    ]) {
      await tab(page, label);
      await shot(page, `main-dark-${id}`);
    }
  await ctx.close();
}
// First launch: the guide waits for the Java option.
{
  const { page, ctx } = await open(1040, 720, {
    signal: 'missing',
    overrides: { config: { setup_done: false } },
  });
  await shot(page, 'main-dark-setup');
  await ctx.close();
}
// Turn notification, drawn over the game (transparent window: dark backdrop).
{
  const { page, ctx } = await open(420, 220, {
    query: 'window=notify',
    overlay: true,
    bg: '#0b0f14',
  });
  await page.evaluate(
    ({ runtime, config }) => {
      window.__emitAudit('config_updated', { ...config, aux_window: { visible: false } });
      window.__emitAudit('turn_event', {
        kind: 'player_turn',
        character_name: 'Fae-Lin',
        timestamp: new Date().toISOString(),
      });
      window.__emitAudit('runtime_snapshot', { runtime });
    },
    { runtime, config },
  );
  await page.waitForTimeout(1200);
  await shot(page, 'notify-turn');
  await ctx.close();
}
// Kikimeter: static demo, then the replayed fight (public/replay.json) as timestamped frames.
{
  const { page, ctx } = await open(420, 300, {
    query: 'window=kikimeter&demo',
    overlay: true,
    bg: '#0b0f14',
  });
  await shot(page, 'kikimeter-demo');
  await ctx.close();
}
{
  // The replay starts on load; frames are timestamped so the GIF step can resample them to real time.
  const { page, ctx } = await open(420, 300, {
    query: 'window=kikimeter&demo&replay=/replay.json',
    overlay: true,
    bg: '#0b0f14',
    settle: 0,
  });
  const seconds = Number(process.env.SECONDS_CLIP ?? 16),
    times = [],
    t0 = Date.now();
  for (let i = 0; Date.now() - t0 < seconds * 1000; i++) {
    times.push(Date.now() - t0);
    await page.screenshot({ path: path.join(out, 'frames', String(i).padStart(4, '0') + '.png') });
  }
  fs.writeFileSync(path.join(out, 'frames', 'times.json'), JSON.stringify(times));
  console.log('frames', times.length);
  await ctx.close();
}
await browser.close();
if (external.size) {
  console.error('external requests:', [...external]);
  process.exitCode = 1;
}
