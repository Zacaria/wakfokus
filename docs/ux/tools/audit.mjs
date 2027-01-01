// Audit the real Vite app with a deterministic, fictional Tauri backend.
import fs from 'node:fs';
import path from 'node:path';
import { fixture, installMock, runtime, config } from './mock-tauri.mjs';
const args = process.argv.slice(2);
const out = args.shift();
let base = 'http://127.0.0.1:1420',
  only = 'all';
while (args.length) {
  const flag = args.shift(),
    value = args.shift();
  if (flag === '--base' && value) base = value.replace(/\/$/, '');
  else if (flag === '--only' && ['main', 'overlays'].includes(value)) only = value;
  else {
    console.error(
      'Usage: node docs/ux/tools/audit.mjs <outdir> [--base http://127.0.0.1:1420] [--only main|overlays]',
    );
    process.exit(2);
  }
}
if (!out) {
  console.error('Missing output directory');
  process.exit(2);
}
fs.mkdirSync(out, { recursive: true });
const pw = (await import(process.env.PW_MODULE ?? 'playwright')).default;
const tabs = [
  ['Paramètres', 'parametres'],
  ['Kikimeter', 'kikimeter'],
  ['Statistiques', 'statistiques'],
  ['Diagnostic', 'diagnostic'],
  ['Journal', 'journal'],
];
const report = {
  base,
  surfaces: {},
  offline: { pass: true, details: [] },
  unstubbed: [],
  events: [],
  errors: [],
};
const external = new Set(),
  allowedExternal = new Set(),
  unknown = new Set(),
  events = new Set();
const browser = await pw.chromium.launch({
  executablePath: process.env.CHROMIUM ?? '/usr/bin/chromium',
  args: ['--no-sandbox'],
});
async function open(
  name,
  width,
  height,
  {
    theme = 'dark',
    empty = false,
    query = '',
    motion = 'no-preference',
    overlay = false,
    signal = 'waiting',
    method = 'journal',
    overrides = {},
  } = {},
) {
  const surface = { checks: {}, errors: [], calls: [], events: [], unstubbed: [] };
  report.surfaces[name] = surface;
  const ctx = await browser.newContext({
    viewport: { width, height },
    locale: 'fr-FR',
    reducedMotion: motion,
  });
  const page = await ctx.newPage();
  page.on('request', (req) => {
    try {
      const u = new URL(req.url());
      if (
        ['http:', 'https:', 'ws:', 'wss:'].includes(u.protocol) &&
        !['127.0.0.1', 'localhost'].includes(u.hostname)
      )
        (name === 'kikimeter-stratfu' && req.resourceType() === 'image'
          ? allowedExternal
          : external
        ).add(req.url());
    } catch {}
  });
  if (name === 'kikimeter-stratfu')
    await page.route('**/*', (route) => {
      const url = new URL(route.request().url());
      return !['127.0.0.1', 'localhost'].includes(url.hostname) &&
        route.request().resourceType() === 'image'
        ? route.abort()
        : route.continue();
    });
  page.on('pageerror', (e) => {
    surface.errors.push({ type: 'pageerror', message: e.message });
  });
  page.on('console', (msg) => {
    if (msg.type() === 'error') surface.errors.push({ type: 'console', message: msg.text() });
  });
  await installMock(page, {
    s: fixture(theme, empty, signal, method, overrides),
    label: query.match(/window=([^&]+)/)?.[1] ?? 'main',
    overlay,
  });
  try {
    await page.goto(`${base}/index.html${query ? '?' + query : ''}`, {
      waitUntil: 'domcontentloaded',
      timeout: 15000,
    });
    await page.waitForTimeout(1000);
  } catch (e) {
    surface.errors.push({ type: 'navigation', message: String(e) });
  }
  return { page, ctx, surface };
}
async function check(surface, name, fn) {
  try {
    const result = await fn();
    surface.checks[name] = result;
  } catch (e) {
    surface.checks[name] = { pass: false, details: `Check error: ${String(e)}` };
  }
}
async function renderCheck(page) {
  return page.evaluate(() => {
    const app = document.querySelector('#app');
    const walker = document.createTreeWalker(app || document.body, NodeFilter.SHOW_TEXT);
    let text = '';
    while (walker.nextNode()) {
      const n = walker.currentNode,
        e = n.parentElement,
        r = e?.getBoundingClientRect(),
        s = e && getComputedStyle(e);
      if (
        n.textContent?.trim() &&
        r?.width &&
        r?.height &&
        s?.display !== 'none' &&
        s?.visibility === 'visible' &&
        !e.closest('[aria-hidden="true"],.sr-only')
      )
        text += n.textContent.trim();
    }
    const errorOverlay = !!document.querySelector('vite-error-overlay');
    return {
      pass: !!app && !!text && !errorOverlay,
      details: { text: text.slice(0, 120), errorOverlay },
    };
  });
}
async function finish({ page, ctx, surface }, name) {
  await check(surface, 'render', () => renderCheck(page));
  try {
    const a = await page.evaluate(() => window.__audit);
    if (a) {
      Object.assign(surface, a);
      a.unstubbed.forEach((x) => {
        unknown.add(x);
      });
      a.events.forEach((x) => {
        events.add(x);
      });
    }
  } catch (e) {
    surface.errors.push({ type: 'collection', message: String(e) });
  }
  surface.checks.errors = {
    pass: !surface.errors.some(
      (e) => e.type === 'pageerror' || e.type === 'navigation' || e.type === 'collection',
    ),
    details: surface.errors,
  };
  surface.checks.unstubbed = { pass: surface.unstubbed.length === 0, details: surface.unstubbed };
  surface.pass = Object.values(surface.checks).every((c) => c.pass);
  console.log(
    `${name}: ${surface.pass ? 'PASS' : 'FAIL'} ${Object.entries(surface.checks)
      .filter(([, v]) => !v.pass)
      .map(([k]) => k)
      .join(', ')}`,
  );
  await ctx.close();
}
async function clickTab(page, label, delay = 900) {
  const name = label === 'Journal' ? /^(Journal|Logs)$/ : label;
  const tab = page.getByRole('tab', { name, exact: label !== 'Journal' });
  const semantic = (await tab.count()) === 1;
  // Legacy markup still uses buttons: navigate it to measure all panels, but fail the role check.
  const target = semantic ? tab : page.getByRole('button', { name, exact: label !== 'Journal' });
  await target.click({ timeout: 2500 });
  if (delay) await page.waitForTimeout(delay);
  return semantic;
}
// Browser-side measurements: text contrast composites translucent ancestors over the page.
async function measure(page, minTarget = 44) {
  return page.evaluate((minTarget) => {
    const visible = (e) => {
      const r = e.getBoundingClientRect(),
        s = getComputedStyle(e);
      return (
        r.width > 0 &&
        r.height > 0 &&
        s.visibility === 'visible' &&
        s.display !== 'none' &&
        !e.closest('[aria-hidden="true"]')
      );
    };
    const small = [];
    for (const e of document.querySelectorAll(
      'button,a[href],input,select,textarea,[role=tab],[role=switch],[role=checkbox],[role=option],summary,[tabindex]:not([tabindex="-1"])',
    )) {
      if (!visible(e)) continue;
      const r = e.getBoundingClientRect();
      let w = r.width,
        h = r.height;
      const labels = [...(e.labels || []), ...(e.closest('label') ? [e.closest('label')] : [])];
      for (const l of labels)
        if (visible(l)) {
          const b = l.getBoundingClientRect();
          w = Math.max(w, b.width);
          h = Math.max(h, b.height);
        }
      for (const pseudo of ['::before', '::after']) {
        const s = getComputedStyle(e, pseudo);
        if (
          s.content === 'none' ||
          s.content === 'normal' ||
          s.position !== 'absolute' ||
          s.visibility === 'hidden' ||
          s.display === 'none'
        )
          continue;
        const num = (v) => (/^-?[\d.]+px$/.test(v) ? parseFloat(v) : null);
        let pw = num(s.width),
          ph = num(s.height),
          left = num(s.left),
          right = num(s.right),
          top = num(s.top),
          bottom = num(s.bottom);
        if (pw === null && left !== null && right !== null) pw = r.width - left - right;
        if (ph === null && top !== null && bottom !== null) ph = r.height - top - bottom;
        if (pw !== null) w = Math.max(w, pw);
        if (ph !== null) h = Math.max(h, ph);
      }
      const threshold = e.closest('[data-compact-targets]') ? 24 : minTarget;
      if (w < threshold || h < threshold)
        small.push({
          tag: e.tagName.toLowerCase(),
          // biome-ignore lint/performance/useDomNodeTextContent: the audit reports the rendered label, not hidden text
          text: (e.getAttribute('aria-label') || e.innerText || e.value || e.type || '')
            .trim()
            .slice(0, 40),
          width: +w.toFixed(1),
          height: +h.toFixed(1),
        });
    }
    const parse = (c) => {
      const m = c.match(/-?[\d.]+(?:e-?\d+)?/gi)?.map(Number);
      if (!m) return [0, 0, 0, 0];
      if (c.startsWith('color(')) return [m[0] * 255, m[1] * 255, m[2] * 255, m[3] ?? 1];
      return [m[0], m[1], m[2], m[3] ?? 1];
    };
    const blend = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
    const luminance = (c) => {
      const f = (v) => {
        v /= 255;
        return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
      };
      return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
    };
    const low = [],
      jargon = [];
    const rx = /\b(Overlay|Match Threshold|instances?|Logs?|Focus)\b/gi;
    for (const e of document.querySelectorAll('body *')) {
      if (!visible(e) || e.closest(':disabled,[aria-disabled="true"],[aria-hidden="true"]'))
        continue;
      const text = [...e.childNodes]
        .filter((n) => n.nodeType === Node.TEXT_NODE)
        .map((n) => n.textContent.trim())
        .filter(Boolean)
        .join(' ');
      if (!text) continue;
      const matches = text.match(rx);
      if (matches) jargon.push({ text: text.slice(0, 120), matches });
      const s = getComputedStyle(e),
        fg = parse(s.color);
      if (!fg[3]) continue;
      let bg = [255, 255, 255, 1],
        chain = [];
      for (let p = e; p; p = p.parentElement)
        chain.push(parse(getComputedStyle(p).backgroundColor));
      for (const c of chain.reverse()) bg = blend(c, bg);
      const color = blend(fg, bg),
        a = luminance(color),
        b = luminance(bg),
        ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05),
        big =
          parseFloat(s.fontSize) >= 24 ||
          (parseFloat(s.fontSize) >= 18.66 && parseInt(s.fontWeight) >= 700);
      if (ratio < (big ? 3 : 4.5))
        low.push({
          tag: e.tagName.toLowerCase(),
          text: text.slice(0, 40),
          ratio: +ratio.toFixed(2),
          threshold: big ? 3 : 4.5,
        });
    }
    return {
      small,
      contrast: low,
      jargon,
      overflow: {
        scrollWidth: document.documentElement.scrollWidth,
        clientWidth: document.documentElement.clientWidth,
      },
    };
  }, minTarget);
}
async function measurements(surface, page, includeJargon, minTarget = 44) {
  let data;
  try {
    data = await measure(page, minTarget);
  } catch (e) {
    for (const key of ['small', 'contrast', 'overflow', ...(includeJargon ? ['jargon'] : [])])
      surface.checks[key] = { pass: false, details: String(e) };
    return;
  }
  for (const key of ['small', 'contrast', ...(includeJargon ? ['jargon'] : [])])
    surface.checks[key] = { pass: data[key].length === 0, details: data[key] };
  surface.checks.overflow = {
    pass: data.overflow.scrollWidth <= data.overflow.clientWidth + 1,
    details: data.overflow,
  };
}
async function screenshot(surface, page, filename) {
  await check(surface, 'screenshot', async () => {
    await page.screenshot({ path: path.join(out, filename), fullPage: true, timeout: 10000 });
    return { pass: true, details: filename };
  });
}
try {
  if (only !== 'overlays') {
    for (const theme of ['dark', 'light'])
      for (const [w, h] of [
        [1280, 800],
        [1040, 720],
        [820, 620],
        [390, 800],
      ]) {
        const p = await open(`main-${theme}-${w}`, w, h, { theme });
        // Each tab is independently named and checked, even if a click fails.
        for (const [label, id] of tabs) {
          const name = `main-${theme}-${w}-${id}`,
            s = { checks: {}, errors: p.surface.errors, calls: [], events: [], unstubbed: [] };
          report.surfaces[name] = s;
          await check(s, 'tab', async () => {
            const semantic = await clickTab(p.page, label);
            return {
              pass: semantic,
              details: semantic ? label : `${label}: role=tab missing; clicked legacy button`,
            };
          });
          await check(s, 'theme', async () => {
            const classes = await p.page.locator('html').getAttribute('class');
            return {
              pass: (classes || '').split(/\s+/).includes(theme),
              details: { expected: theme, classes },
            };
          });
          if ([1040, 1280].includes(w))
            await check(s, 'noscroll', () =>
              p.page.evaluate((id) => {
                const panel = document.querySelector('[role=tabpanel]:not([hidden])');
                const totals = document.querySelector('[data-stats-totals]');
                const rect = totals?.getBoundingClientRect();
                const totalsVisible =
                  id !== 'statistiques' ||
                  (!!rect &&
                    rect.top >= 0 &&
                    rect.bottom <= innerHeight &&
                    rect.left >= 0 &&
                    rect.right <= innerWidth);
                return {
                  pass: !!panel && panel.scrollHeight <= panel.clientHeight + 1 && totalsVisible,
                  details: {
                    scrollHeight: panel?.scrollHeight,
                    clientHeight: panel?.clientHeight,
                    totalsVisible,
                  },
                };
              }, id),
            );
          await screenshot(s, p.page, `${name}.png`);
          await measurements(s, p.page, true);
          await check(s, 'render', () => renderCheck(p.page));
          s.checks.errors = {
            pass: !s.errors.some((e) => e.type === 'pageerror' || e.type === 'navigation'),
            details: s.errors,
          };
          const audit = await p.page.evaluate(() => window.__audit).catch(() => null);
          if (audit) {
            s.calls = audit.calls;
            s.events = audit.events;
            s.unstubbed = audit.unstubbed;
          }
          s.checks.unstubbed = { pass: s.unstubbed.length === 0, details: s.unstubbed };
          s.pass = Object.values(s.checks).every((x) => x.pass);
          console.log(
            `${name}: ${s.pass ? 'PASS' : 'FAIL'} ${Object.entries(s.checks)
              .filter(([, v]) => !v.pass)
              .map(([k]) => k)
              .join(', ')}`,
          );
        }
        await finish(p, `main-${theme}-${w}`);
      }
    for (const theme of ['dark', 'light'])
      for (const [w, h] of [
        [1280, 800],
        [1040, 720],
        [820, 620],
        [390, 800],
      ]) {
        const p = await open(`ocr-${theme}-${w}`, w, h, { theme, method: 'ocr' });
        for (const [label, id] of [
          ['Paramètres', 'parametres'],
          ['OCR', 'ocr'],
          ['Diagnostic', 'diagnostic'],
        ]) {
          const name = `ocr-${theme}-${w}-${id}`,
            s = { checks: {}, errors: p.surface.errors, calls: [], events: [], unstubbed: [] };
          report.surfaces[name] = s;
          await check(s, 'tab', async () => ({
            pass: await clickTab(p.page, label),
            details: label,
          }));
          if ([1040, 1280].includes(w) && id !== 'ocr')
            await check(s, 'noscroll', () =>
              p.page.evaluate(() => {
                const panel = document.querySelector('[role=tabpanel]:not([hidden])');
                return {
                  pass: !!panel && panel.scrollHeight <= panel.clientHeight + 1,
                  details: { scrollHeight: panel?.scrollHeight, clientHeight: panel?.clientHeight },
                };
              }),
            );
          await screenshot(s, p.page, `${name}.png`);
          await measurements(s, p.page, true);
          await check(s, 'render', () => renderCheck(p.page));
          const a = await p.page.evaluate(() => window.__audit);
          Object.assign(s, a);
          s.checks.unstubbed = { pass: !a.unstubbed.length, details: a.unstubbed };
          s.checks.errors = { pass: !s.errors.length, details: s.errors };
          s.pass = Object.values(s.checks).every((c) => c.pass);
          console.log(
            `${name}: ${s.pass ? 'PASS' : 'FAIL'} ${Object.entries(s.checks)
              .filter(([, v]) => !v.pass)
              .map(([k]) => k)
              .join(', ')}`,
          );
        }
        await finish(p, `ocr-${theme}-${w}`);
      }
    const switching = await open('method-switch', 1040, 720);
    await check(switching.surface, 'switch', async () => {
      const page = switching.page;
      const absent = (await page.getByRole('tab', { name: 'OCR' }).count()) === 0;
      await page.getByRole('radio', { name: 'OCR' }).check();
      await page.getByRole('tab', { name: 'OCR' }).waitFor();
      await page.getByRole('radio', { name: 'Journal du jeu' }).check();
      const removed = (await page.getByRole('tab', { name: 'OCR' }).count()) === 0;
      const calls = await page.evaluate(() => window.__audit.calls);
      return {
        pass:
          absent &&
          removed &&
          !calls.includes('get_calibration_context') &&
          !calls.includes('capture_calibration_region'),
        details: { absent, removed, calls },
      };
    });
    await finish(switching, 'method-switch');
    const cal = await open('calibrate', 1280, 800, {
      method: 'ocr',
      query: 'window=calibrate',
      overlay: true,
    });
    await screenshot(cal.surface, cal.page, 'calibrate.png');
    await measurements(cal.surface, cal.page, false);
    await finish(cal, 'calibrate');
    for (const signal of ['off', 'missing', 'waiting', 'received'])
      for (const theme of ['dark', 'light']) {
        const p = await open(`signal-${signal}-${theme}`, 1040, 720, { theme, signal });
        if (signal === 'missing')
          await check(p.surface, 'instructions', async () => {
            const closedAtLaunch = (await p.page.getByRole('dialog').count()) === 0;
            await p.page.getByRole('button', { name: "Ajouter l'option dans le lanceur" }).click();
            await screenshot(p.surface, p.page, `signal-instructions-${theme}.png`);
            await p.page.getByRole('button', { name: 'Plus tard', exact: true }).click();
            return { pass: closedAtLaunch, details: { closedAtLaunch } };
          });
        await screenshot(p.surface, p.page, `signal-${signal}-${theme}.png`);
        if (signal === 'missing')
          await check(p.surface, 'folded-noscroll', async () => {
            return p.page.evaluate(() => {
              const panel = document.querySelector('[role=tabpanel]:not([hidden])');
              return {
                pass: !!panel && panel.scrollHeight <= panel.clientHeight + 1,
                details: { scrollHeight: panel?.scrollHeight, clientHeight: panel?.clientHeight },
              };
            });
          });
        await finish(p, `signal-${signal}-${theme}`);
      }
    const setupStates = {
      game: { turnFollow: { game_dir: null, signal: 'missing' } },
      accessibility: {
        runtime: { permission: 'accessibility_required' },
        turnFollow: { signal: 'missing' },
      },
      java: { turnFollow: { signal: 'missing' } },
      done: {
        turnFollow: {
          signal: 'received',
          last_character: 'Fae-Lin',
          last_turn_at: '2026-12-22T12:30:00Z',
        },
      },
    };
    for (const theme of ['dark', 'light'])
      for (const [w, h] of [
        [1040, 720],
        [820, 620],
        [390, 800],
      ])
        for (const [state, overrides] of Object.entries(setupStates)) {
          const name = `setup-${state}-${theme}-${w}`;
          const p = await open(name, w, h, {
            theme,
            overrides: { ...overrides, config: { setup_done: false } },
          });
          await check(p.surface, 'startup', async () => ({
            pass: await p.page.getByRole('dialog', { name: 'Mise en route' }).isVisible(),
            details: 'First run opens setup',
          }));
          await check(p.surface, 'step', async () => {
            const expected = {
              game: 'Trouver Wakfu',
              accessibility: "Autoriser l'accessibilité",
              java: "Ajouter l'option Java",
            }[state];
            const button = expected && p.page.getByRole('button', { name: new RegExp(expected) });
            const expanded = button ? await button.getAttribute('aria-expanded') : null;
            const done =
              state !== 'done' ||
              (await p.page.getByRole('button', { name: 'Terminer' }).isVisible());
            return {
              pass: done && (!button || expanded === 'true'),
              details: { expected, expanded, done },
            };
          });
          await screenshot(p.surface, p.page, `${name}.png`);
          await measurements(p.surface, p.page, false);
          await check(p.surface, 'modal', async () =>
            p.page.evaluate(() => {
              const d = document.querySelector('[role=dialog]'),
                r = d?.getBoundingClientRect();
              return {
                pass:
                  !!d &&
                  !!document.querySelector('[inert]') &&
                  d.contains(document.activeElement) &&
                  r.top >= 0 &&
                  r.bottom <= innerHeight &&
                  r.left >= 0 &&
                  r.right <= innerWidth,
                details: { rect: r?.toJSON(), active: document.activeElement?.tagName },
              };
            }),
          );
          if (state !== 'done')
            await check(p.surface, 'later', async () => {
              await p.page.getByRole('button', { name: 'Plus tard' }).click();
              await p.page.getByRole('dialog').waitFor({ state: 'detached' });
              return {
                pass:
                  (await p.page.getByRole('dialog').count()) === 0 &&
                  (await p.page.evaluate(() => window.__audit.calls)).includes('finish_setup'),
                details: 'Plus tard persists and closes',
              };
            });
          else
            await check(p.surface, 'finish', async () => {
              await p.page.getByRole('button', { name: 'Terminer' }).click();
              await p.page.getByRole('dialog').waitFor({ state: 'detached' });
              return {
                pass:
                  (await p.page.getByRole('dialog').count()) === 0 &&
                  (await p.page.evaluate(() => window.__audit.calls)).includes('finish_setup'),
                details: 'Terminer persists and closes',
              };
            });
          await finish(p, name);
        }
    const esc = await open('setup-escape', 1040, 720, {
      overrides: {
        config: { setup_done: false },
        turnFollow: { game_dir: null, signal: 'missing' },
      },
    });
    await check(esc.surface, 'escape', async () => {
      await esc.page.keyboard.press('Escape');
      await esc.page.getByRole('dialog').waitFor({ state: 'detached' });
      return {
        pass:
          (await esc.page.getByRole('dialog').count()) === 0 &&
          (await esc.page.evaluate(() => window.__audit.calls)).includes('finish_setup'),
        details: 'Escape persists and closes',
      };
    });
    await finish(esc, 'setup-escape');
    const progress = await open('setup-progress', 1040, 720, {
      overrides: {
        config: { setup_done: false },
        turnFollow: { game_dir: null, signal: 'missing' },
      },
    });
    await check(progress.surface, 'poll', async () => {
      const p = progress.page;
      const before = await p.evaluate(
        () => window.__audit.calls.filter((c) => c === 'get_turn_follow').length,
      );
      await p.evaluate(() => window.__setTurn({ game_dir: '/demo/Wakfu' }));
      await p.waitForTimeout(2300);
      const expanded = await p
        .getByRole('button', { name: /Ajouter l'option Java/ })
        .getAttribute('aria-expanded');
      const after = await p.evaluate(
        () => window.__audit.calls.filter((c) => c === 'get_turn_follow').length,
      );
      return { pass: expanded === 'true' && after > before, details: { expanded, before, after } };
    });
    await finish(progress, 'setup-progress');
    const focus = await open('setup-focus', 1040, 720, { signal: 'missing' });
    await check(focus.surface, 'focus', async () => {
      const p = focus.page,
        opener = p.getByRole('button', { name: "Ajouter l'option dans le lanceur" });
      await opener.click();
      const expanded = await p
        .getByRole('button', { name: /Ajouter l'option Java/ })
        .getAttribute('aria-expanded');
      await p.keyboard.press('Escape');
      await p.getByRole('dialog').waitFor({ state: 'detached' });
      const restored = await opener.evaluate((e) => document.activeElement === e);
      return { pass: expanded === 'true' && restored, details: { expanded, restored } };
    });
    await finish(focus, 'setup-focus');
    const p = await open('keyboard', 1280, 800);
    await check(p.surface, 'keyboard', async () => {
      const steps = [];
      const record = async (step, id) => {
        const v = await p.page.evaluate(() => ({
          hash: location.hash,
          selected: document.querySelector('[role=tab][aria-selected=true]')?.textContent?.trim(),
          focused: document.activeElement?.textContent?.trim(),
          focusedRole: document.activeElement?.getAttribute('role'),
        }));
        const label = tabs.find((t) => t[1] === id)[0];
        steps.push({
          step,
          expected: id,
          ...v,
          pass:
            v.hash === `#onglet=${id}` &&
            (label === 'Journal'
              ? /^(Journal|Logs)$/.test(v.selected || '')
              : v.selected === label) &&
            (step === 'back' || (v.focused === v.selected && v.focusedRole === 'tab')),
        });
      };
      const semantic = await clickTab(p.page, 'Paramètres');
      await p.page
        .getByRole(semantic ? 'tab' : 'button', { name: 'Paramètres', exact: true })
        .focus();
      for (const [key, id] of [
        ['ArrowRight', 'kikimeter'],
        ['End', 'journal'],
        ['Home', 'parametres'],
      ]) {
        await p.page.keyboard.press(key);
        await p.page.waitForTimeout(100);
        await record(key, id);
      }
      await p.page.evaluate(() => history.back());
      await p.page.waitForTimeout(300);
      await record('back', 'journal');
      await p.page.keyboard.press('Tab');
      const focus = await p.page.evaluate(() => {
        const e = document.activeElement,
          s = getComputedStyle(e),
          focused = {
            outline: s.outline,
            boxShadow: s.boxShadow,
            focusVisible: e.matches(':focus-visible'),
            tag: e.tagName,
            role: e.getAttribute('role'),
            text: (e.textContent || e.getAttribute('aria-label') || '').trim().slice(0, 40),
            inPanel: !!e.closest('[role=tabpanel]'),
          };
        e.blur();
        const b = getComputedStyle(e);
        return { ...focused, blurred: { outline: b.outline, boxShadow: b.boxShadow } };
      });
      const focusPass =
        focus.inPanel &&
        focus.focusVisible &&
        (focus.outline !== focus.blurred.outline || focus.boxShadow !== focus.blurred.boxShadow);
      return {
        pass: steps.every((x) => x.pass) && focusPass,
        details: { steps, focus, focusPass },
      };
    });
    await finish(p, 'keyboard');
    const empty = await open('states', 1280, 800, { empty: true });
    for (const [label, id] of tabs.slice(0, 3))
      await check(empty.surface, `states-${id}`, async () => {
        await clickTab(empty.page, label);
        const text = await empty.page.locator('body').innerText();
        const matches = text.match(/\b0\s+(?:instances|fenêtres?|dégâts)\b|\b0\.10\b/gi) || [];
        await empty.page.screenshot({
          path: path.join(out, `main-empty-${id}.png`),
          fullPage: true,
        });
        return {
          pass: matches.length === 0,
          details: { matches, screenshot: `main-empty-${id}.png` },
        };
      });
    await finish(empty, 'states');
    for (const motion of ['reduce', 'no-preference']) {
      const p = await open(`motion-${motion}`, 1280, 800, { motion });
      await check(p.surface, 'motion', async () => {
        await clickTab(p.page, 'Kikimeter', 0);
        const samples = await p.page.evaluate(async () => {
          const result = [],
            until = performance.now() + 600;
          do {
            const a = document.getAnimations();
            result.push({
              count: a.length,
              durations: a.map((x) => x.effect?.getComputedTiming().duration),
            });
            await new Promise((r) => setTimeout(r, 30));
          } while (performance.now() < until);
          return result;
        });
        return {
          pass: samples.some((x) => x.count > 0),
          details: {
            max: Math.max(...samples.map((x) => x.count)),
            durations: [...new Set(samples.flatMap((x) => x.durations))],
          },
        };
      });
      await finish(p, `motion-${motion}`);
    }
  }
  if (only !== 'main')
    for (const [name, w, h, query] of [
      ['kikimeter-demo-420', 420, 260, 'window=kikimeter&demo'],
      ['kikimeter-demo-390', 390, 260, 'window=kikimeter&demo'],
      ['notify', 420, 180, 'window=notify'],
      ['notify-turn', 420, 220, 'window=notify'],
      ['kikimeter-stratfu', 420, 800, 'window=kikimeter&demo&stratfu'],
      ['kikimeter-light', 420, 260, 'window=kikimeter&demo'],
      ['kikimeter-handle', 30, 30, 'window=kikimeter-handle'],
    ]) {
      const p = await open(name, w, h, {
        query,
        overlay: true,
        theme: name === 'kikimeter-light' ? 'light' : 'dark',
      });
      if (name === 'notify-turn') {
        await p.page.evaluate(
          ({ runtime, config }) => {
            window.__emitAudit('config_updated', { ...config, aux_window: { visible: true } });
            window.__emitAudit('turn_event', {
              kind: 'player_turn',
              character_name: 'Fae-Lin',
              timestamp: new Date().toISOString(),
            });
            window.__emitAudit('runtime_snapshot', { runtime });
          },
          { runtime, config },
        );
        await p.page.waitForTimeout(100);
        await screenshot(p.surface, p.page, 'notify-turn-on.png');
        await check(p.surface, 'windows', async () => ({
          pass: await p.page.getByText('Fae-Lin', { exact: true }).isVisible(),
          details: 'Liste des fenêtres',
        }));
      }
      // The Kikimeter sits on the game: discreet 24 px+ controls (WCAG 2.5.8 minimum), owner request 20/12.
      await screenshot(p.surface, p.page, `${name}.png`);
      await measurements(p.surface, p.page, false, name.startsWith('kikimeter-') ? 24 : 44);
      if (name === 'kikimeter-handle') {
        const fills = await p.page.evaluate(() => {
          const controls = document.querySelectorAll('button');
          const r = controls[0]?.getBoundingClientRect();
          return (
            controls.length === 1 &&
            r &&
            r.x === 0 &&
            r.y === 0 &&
            r.width === innerWidth &&
            r.height === innerHeight
          );
        });
        if (fills)
          p.surface.checks.small = {
            pass: true,
            details: 'Unique contrôle : occupe toute la fenêtre 30 × 30.',
          };
      }
      await finish(p, name);
    }
} finally {
  report.offline = {
    pass: external.size === 0,
    details: {
      unexpected: [...external],
      stratfuImageCount: allowedExternal.size,
      stratfuImages: [...allowedExternal],
    },
  };
  report.unstubbed = [...unknown];
  report.events = [...events];
  report.errors = Object.entries(report.surfaces).flatMap(([surface, s]) =>
    s.errors.map((e) => ({ surface, ...e })),
  );
  console.log(
    `offline: ${report.offline.pass ? 'PASS' : 'FAIL'} ${external.size} external request(s)`,
  );
  await browser.close();
  fs.writeFileSync(path.join(out, 'report.json'), JSON.stringify(report, null, 2));
}
if (!report.offline.pass || Object.values(report.surfaces).some((s) => !s.pass))
  process.exitCode = 1;
