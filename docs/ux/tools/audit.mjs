// Audit the real Vite app with a deterministic, fictional Tauri backend.
import fs from 'node:fs';
import path from 'node:path';
const args = process.argv.slice(2);
const out = args.shift();
let base = 'http://127.0.0.1:1420', only = 'all';
while (args.length) {
  const flag = args.shift(), value = args.shift();
  if (flag === '--base' && value) base = value.replace(/\/$/, '');
  else if (flag === '--only' && ['main', 'overlays'].includes(value)) only = value;
  else { console.error('Usage: node docs/ux/tools/audit.mjs <outdir> [--base http://127.0.0.1:1420] [--only main|overlays]'); process.exit(2); }
}
if (!out) { console.error('Missing output directory'); process.exit(2); }
fs.mkdirSync(out, { recursive: true });
const pw = (await import(process.env.PW_MODULE ?? 'playwright')).default;
const now = Date.now();
const P = (name, breed, id, d, r, h, s, e = 0, k = 0) => ({ name, breed, player_id: id, damage_dealt: d, damage_received: r, healing: h, shields: s, eliminations: e, suffered_kos: k });
const kcfg = { enabled: true, visible: true, log_path: '/demo/wakfu.log', position: null, opacity: 90, scale: 100, click_through: false, always_on_top: true, selected_metric: 'dealt' };
const kiki = { config: kcfg, log_healthy: true, log_path: kcfg.log_path, encounter_generation: 3, active_character: 'Fae-Lin',
  snapshot: { status: 'active', partial: false, ignored_lines: 0, players: [P('Nim-Aster', 8, 101, 48210, 9640, 1280, 6200, 4), P('Fae-Lin', 7, 102, 36140, 12880, 8420, 2400, 2), P('Rook', 1, 103, 21980, 15110, 520, 9800, 1), P('Gold-Eye', 3, 104, 18940, 7420, 0, 5100, 1), P('Moss-Kin', 11, 105, 12760, 6080, 4720, 1800), P('Ash-Step', 4, 106, 9860, 11240, 0, 760)] },
  history: { version: 2, characters: [
    { name: 'Nim-Aster', detected_breed: 8, sex: 'female', hair_color: '#3a7bd5', skin_color: '#8d5524', player_id: 101, damage_dealt: 61260, damage_received: 11370, healing: 980, shields: 7700, fights: 2, eliminations: 5, suffered_kos: 0 },
    { name: 'Fae-Lin', detected_breed: 7, player_id: 102, damage_dealt: 48280, damage_received: 16230, healing: 12390, shields: 3080, fights: 2, eliminations: 3, suffered_kos: 1 },
    { name: 'Rook', detected_breed: 1, player_id: 103, damage_dealt: 0, damage_received: 0, healing: 0, shields: 0, fights: 0, eliminations: 0, suffered_kos: 0 },
    ...['Aube-Claire','Brise-Lame','Cendrevive','Doux-Orage','Étoile-Sauge','Feuille-Rouge','Givre-Doré','Horizon-Bleu','Iris-Lune','Jade-Vif','Kora-Nuit','Lys-Azur','Mistral'].map((name, i) => ({ name, detected_breed: i + 2, player_id: 104 + i, damage_dealt: 1200 * (i + 1), damage_received: 450 * (i + 1), healing: 200 * i, shields: 80 * i, fights: i + 1, eliminations: i % 5, suffered_kos: i % 3 }))],
    encounters: [ { id: 1, completed_at_ms: now - 18 * 60000, partial: true, players: [P('Nim-Aster', 8, 101, 22140, 4120, 0, 3100, 2), P('Fae-Lin', 7, 102, 19820, 6890, 5270, 1200, 1)] }, { id: 2, completed_at_ms: now - 7 * 60000, partial: false, players: [P('Nim-Aster', 8, 101, 39120, 7250, 980, 4600, 3), P('Fae-Lin', 7, 102, 28460, 9340, 7120, 1880, 2, 1)] }] } };
const det = { in_fight: true, boutique_match: false, pa_pm_match: true, timeline_pass: true, timeline_allies: true, timeline_opponents: true, pass_similarity: 0.93, name_ocr_text: 'Fae-Lin', name_ocr_confidence: 0.88, raw_name_ocr_text: 'Fae-Lin', raw_name_ocr_confirmed: true, raw_name_ocr_count: 5 };
const config = { focus_application: true, notify_user: true, notify_user_end_turn: false, enable_song: true, notification_position: 'top_right', theme: 'dark', aux_window: { visible: true }, detection: { match_threshold: 0.85, pass_template_size: 48, pass_detection_enabled: true, ocr_enabled: true, scan_interval_ms: 200, ocr_sample_interval_ms: 100, ocr_confirmations: 5, pass_region: { x: 1630, y: 980, width: 48, height: 48 } }, detection_profiles: [{ name: 'Mac 1728', detection: {} }, { name: 'Tour 1440p', detection: {} }], active_profile: 'Mac 1728', overlay: { show_pass_preview: true, show_pass_similarity: true, show_fight_flag: true }, kikimeter: kcfg, stratfu: { expanded: true }, ui_defaults_version: 2 };
const runtime = { permission: 'granted', windows: [ { handle: 11, title: 'Fae-Lin - WAKFU', character_name: 'Fae-Lin', is_player_turn: true, last_update: new Date(now).toISOString(), detection: det }, { handle: 12, title: 'Nim-Aster - WAKFU', character_name: 'Nim-Aster', is_player_turn: false, last_update: new Date(now).toISOString(), detection: { ...det, name_ocr_text: 'Nim-Aster' } }] };
const logs = ['2026-12-19T19:41:07+00:00\tplayer_turn\tFae-Lin (Fae-Lin - WAKFU)', '2026-12-19T19:40:52+00:00\tend_turn\tNim-Aster (Nim-Aster - WAKFU)', '2026-12-19T19:40:31+00:00\tactive_character_observed\tNim-Aster (Nim-Aster - WAKFU)', '2026-12-19T19:39:58+00:00\tpermission_restored\t'];
const configCommands = 'toggle_focus toggle_notify toggle_notify_end toggle_sound set_notification_position set_theme set_match_threshold set_template_size save_profile load_profile delete_profile set_stratfu_expanded save_pass_region save_player_name_region save_timeline_region save_pa_pm_region set_pass_detection_enabled set_ocr_sample_interval set_scan_interval set_ocr_confirmations set_ocr_enabled set_show_pass_preview set_show_pass_similarity set_show_check_flash set_show_fight_flag set_show_pass_flag set_show_name_ocr set_show_ocr_debug'.split(' ');
const kikiCommands = 'get_kikimeter_state set_kikimeter_visible set_kikimeter_log_path set_kikimeter_opacity set_kikimeter_scale set_kikimeter_click_through set_kikimeter_always_on_top set_kikimeter_metric pause_kikimeter reset_kikimeter clear_kikimeter_fight_history set_kikimeter_character_class set_kikimeter_character_appearance reset_kikimeter_character delete_kikimeter_character'.split(' ');
const voidCommands = 'copy_sound_file focus_window focus_next_window open_permission_settings set_aux_window_visible set_kikimeter_content_height nudge_kikimeter'.split(' ');
const tabs = [['Paramètres','parametres'],['Kikimeter','kikimeter'],['Statistiques','statistiques'],['Profils','profils'],['Diagnostic','diagnostic'],['Journal','journal']];
const report = { base, surfaces: {}, offline: { pass: true, details: [] }, unstubbed: [], events: [], errors: [] };
const external = new Set(), allowedExternal = new Set(), unknown = new Set(), events = new Set();
const browser = await pw.chromium.launch({ executablePath: process.env.CHROMIUM ?? '/usr/bin/chromium', args: ['--no-sandbox'] });
function fixture(theme, empty) {
  const c = structuredClone(config); c.theme = theme;
  const k = structuredClone(kiki);
  if (empty) { k.snapshot = { status: 'idle', partial: false, ignored_lines: 0, players: [] }; k.history = { version: 2, characters: [], encounters: [] }; k.active_character = null; }
  return { initial: { config: c, runtime: empty ? { ...runtime, windows: [] } : runtime, logs, aux_visible: true }, config: c, kiki: k, configCommands, kikiCommands, voidCommands };
}
async function open(name, width, height, { theme = 'dark', empty = false, query = '', motion = 'no-preference', overlay = false } = {}) {
  const surface = report.surfaces[name] = { checks: {}, errors: [], calls: [], events: [], unstubbed: [] };
  const ctx = await browser.newContext({ viewport: { width, height }, locale: 'fr-FR', reducedMotion: motion });
  const page = await ctx.newPage();
  page.on('request', req => { try { const u = new URL(req.url()); if (['http:', 'https:', 'ws:', 'wss:'].includes(u.protocol) && !['127.0.0.1','localhost'].includes(u.hostname)) (name === 'kikimeter-stratfu' && req.resourceType() === 'image' ? allowedExternal : external).add(req.url()); } catch {} });
  if (name === 'kikimeter-stratfu') await page.route('**/*', route => { const url = new URL(route.request().url()); return !['127.0.0.1','localhost'].includes(url.hostname) && route.request().resourceType() === 'image' ? route.abort() : route.continue(); });
  page.on('pageerror', e => { surface.errors.push({ type: 'pageerror', message: e.message }); });
  page.on('console', msg => { if (msg.type() === 'error') surface.errors.push({ type: 'console', message: msg.text() }); });
  await page.addInitScript(({ s, label, overlay }) => {
    window.__TAURI_METADATA__ = { __windows: [{ label }], __currentWindow: { label } };
    window.__audit = { calls: [], unstubbed: [], events: [] };
    window.__handlers = {};
    window.__emitAudit = (event, payload) => (window.__handlers[event] || []).forEach(id => window[`_${id}`]?.({event, id: 1, payload}));
    window.__TAURI_IPC__ = m => {
      let r = null; const c = m.cmd; window.__audit.calls.push(c);
      if (c === 'get_initial_state') r = s.initial;
      else if (s.kikiCommands.includes(c)) r = s.kiki;
      else if (s.configCommands.includes(c)) r = s.config;
      else if (s.voidCommands.includes(c)) r = null;
      else if (c === 'get_calibration_context') r = { window: { handle: 11, title: 'Fae-Lin', bounds: {x: 0, y: 0, width: 1280, height: 800} }, pass_region: {x: 400, y: 400, width: 100, height: 70}, name_region: null, timeline_region: null, pa_pm_region: null };
      else if (c === 'capture_calibration_region') r = {width: 1, height: 1, rgba: [0,0,0,255]};
      else if (c === 'get_dungeon_catalog') r = JSON.stringify({ generatedAt: '', dungeons: [] });
      else if (c === 'get_monster_sheets') r = JSON.stringify({ monsters: {} });
      else if (['get_stratfu_state','select_dungeon','refresh_dungeon_catalog'].includes(c)) r = { dungeonSlug: null, manual: false, monsters: [], monsterData: { generatedAt:'', fetchedAt:null, checkedAt:null, status:'seed', message:'' }, catalog: { version:'', generatedAt:'', fetchedAt:null, checkedAt:null, status:'seed', message:'' } };
      else if (c === 'tauri') { if (m.__tauriModule === 'Event') { if (m.message?.event) window.__audit.events.push(m.message.event); if (m.message?.cmd === 'listen') (window.__handlers[m.message.event] ||= []).push(m.message.handler); r = 1; } }
      else window.__audit.unstubbed.push(c);
      setTimeout(() => window[`_${m.callback}`]?.(r), 0);
    };
    if (overlay) document.addEventListener('DOMContentLoaded', () => { document.documentElement.style.backgroundColor = 'rgb(128, 128, 128)'; });
  }, { s: fixture(theme, empty), label: query.match(/window=([^&]+)/)?.[1] ?? 'main', overlay });
  try { await page.goto(`${base}/index.html${query ? '?' + query : ''}`, { waitUntil: 'domcontentloaded', timeout: 15000 }); await page.waitForTimeout(1000); }
  catch (e) { surface.errors.push({ type: 'navigation', message: String(e) }); }
  return { page, ctx, surface };
}
async function check(surface, name, fn) {
  try { const result = await fn(); surface.checks[name] = result; }
  catch (e) { surface.checks[name] = { pass: false, details: `Check error: ${String(e)}` }; }
}
async function renderCheck(page) {
  return page.evaluate(() => {
    const app = document.querySelector('#app');
    const walker = document.createTreeWalker(app || document.body, NodeFilter.SHOW_TEXT);
    let text = ''; while (walker.nextNode()) { const n = walker.currentNode, e = n.parentElement, r = e?.getBoundingClientRect(), s = e && getComputedStyle(e); if (n.textContent?.trim() && r?.width && r?.height && s?.display !== 'none' && s?.visibility === 'visible' && !e.closest('[aria-hidden="true"],.sr-only')) text += n.textContent.trim(); }
    const errorOverlay = !!document.querySelector('vite-error-overlay');
    return {pass: !!app && !!text && !errorOverlay, details: {text: text.slice(0,120), errorOverlay}};
  });
}
async function finish({page,ctx,surface}, name) {
  await check(surface, 'render', () => renderCheck(page));
  try { const a = await page.evaluate(() => window.__audit); if (a) { Object.assign(surface, a); a.unstubbed.forEach(x => unknown.add(x)); a.events.forEach(x => events.add(x)); } } catch (e) { surface.errors.push({ type: 'collection', message: String(e) }); }
  surface.checks.errors = { pass: !surface.errors.some(e => e.type === 'pageerror' || e.type === 'navigation' || e.type === 'collection'), details: surface.errors };
  surface.checks.unstubbed = { pass: surface.unstubbed.length === 0, details: surface.unstubbed };
  surface.pass = Object.values(surface.checks).every(c => c.pass);
  console.log(`${name}: ${surface.pass ? 'PASS' : 'FAIL'} ${Object.entries(surface.checks).filter(([,v]) => !v.pass).map(([k]) => k).join(', ')}`);
  await ctx.close();
}
async function clickTab(page, label, delay = 900) {
  const name = label === 'Journal' ? /^(Journal|Logs)$/ : label;
  const tab = page.getByRole('tab', { name, exact: label !== 'Journal' });
  const semantic = await tab.count() === 1;
  // Legacy markup still uses buttons: navigate it to measure all panels, but fail the role check.
  const target = semantic ? tab : page.getByRole('button', { name, exact: label !== 'Journal' });
  await target.click({ timeout: 2500 }); if (delay) await page.waitForTimeout(delay);
  return semantic;
}
// Browser-side measurements: text contrast composites translucent ancestors over the page.
async function measure(page, minTarget = 44) { return page.evaluate((minTarget) => {
  const visible = e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility === 'visible' && s.display !== 'none' && !e.closest('[aria-hidden="true"]'); };
  const small = [];
  for (const e of document.querySelectorAll('button,a[href],input,select,textarea,[role=tab],[role=switch],[role=checkbox],[role=option],summary,[tabindex]:not([tabindex="-1"])')) {
    if (!visible(e)) continue;
    const r = e.getBoundingClientRect(); let w = r.width, h = r.height;
    const labels = [...(e.labels || []), ...(e.closest('label') ? [e.closest('label')] : [])];
    for (const l of labels) if (visible(l)) { const b = l.getBoundingClientRect(); w = Math.max(w,b.width); h = Math.max(h,b.height); }
    for (const pseudo of ['::before','::after']) { const s = getComputedStyle(e,pseudo); if (s.content === 'none' || s.content === 'normal' || s.position !== 'absolute' || s.visibility === 'hidden' || s.display === 'none') continue; const num = v => /^-?[\d.]+px$/.test(v) ? parseFloat(v) : null; let pw = num(s.width), ph = num(s.height), left = num(s.left), right = num(s.right), top = num(s.top), bottom = num(s.bottom); if (pw === null && left !== null && right !== null) pw = r.width-left-right; if (ph === null && top !== null && bottom !== null) ph = r.height-top-bottom; if (pw !== null) w = Math.max(w,pw); if (ph !== null) h = Math.max(h,ph); }
    const threshold = e.closest('[data-compact-targets]') ? 24 : minTarget;
    if (w < threshold || h < threshold) small.push({ tag: e.tagName.toLowerCase(), text: (e.getAttribute('aria-label') || e.innerText || e.value || e.type || '').trim().slice(0,40), width: +w.toFixed(1), height: +h.toFixed(1) });
  }
  const parse = c => { const m = c.match(/-?[\d.]+(?:e-?\d+)?/gi)?.map(Number); if (!m) return [0,0,0,0]; if (c.startsWith('color(')) return [m[0]*255,m[1]*255,m[2]*255,m[3] ?? 1]; return [m[0],m[1],m[2],m[3] ?? 1]; };
  const blend = (a,b) => [0,1,2].map(i => a[i]*a[3] + b[i]*(1-a[3])).concat(1);
  const luminance = c => { const f = v => { v /= 255; return v <= .03928 ? v/12.92 : ((v+.055)/1.055)**2.4; }; return .2126*f(c[0])+.7152*f(c[1])+.0722*f(c[2]); };
  const low = [], jargon = []; const rx = /\b(Overlay|Match Threshold|OCR|instances?|Logs?|Focus)\b/gi;
  for (const e of document.querySelectorAll('body *')) {
    if (!visible(e) || e.closest(':disabled,[aria-disabled="true"],[aria-hidden="true"]')) continue;
    const text = [...e.childNodes].filter(n => n.nodeType === Node.TEXT_NODE).map(n => n.textContent.trim()).filter(Boolean).join(' '); if (!text) continue;
    const matches = text.match(rx); if (matches) jargon.push({ text: text.slice(0,120), matches });
    const s = getComputedStyle(e), fg = parse(s.color); if (!fg[3]) continue;
    let bg = [255,255,255,1], chain = []; for (let p = e; p; p = p.parentElement) chain.push(parse(getComputedStyle(p).backgroundColor));
    for (const c of chain.reverse()) bg = blend(c,bg);
    const color = blend(fg,bg), a = luminance(color), b = luminance(bg), ratio = (Math.max(a,b)+.05)/(Math.min(a,b)+.05), big = parseFloat(s.fontSize) >= 24 || (parseFloat(s.fontSize) >= 18.66 && parseInt(s.fontWeight) >= 700);
    if (ratio < (big ? 3 : 4.5)) low.push({ tag:e.tagName.toLowerCase(), text:text.slice(0,40), ratio:+ratio.toFixed(2), threshold:big ? 3 : 4.5 });
  }
  return { small, contrast: low, jargon, overflow: { scrollWidth: document.documentElement.scrollWidth, clientWidth: document.documentElement.clientWidth } };
}, minTarget); }
async function measurements(surface,page,includeJargon,minTarget = 44) {
  let data; try { data = await measure(page, minTarget); } catch (e) { for (const key of ['small','contrast','overflow',...(includeJargon ? ['jargon'] : [])]) surface.checks[key] = { pass:false, details:String(e) }; return; }
  for (const key of ['small','contrast',...(includeJargon ? ['jargon'] : [])]) surface.checks[key] = { pass:data[key].length === 0, details:data[key] };
  surface.checks.overflow = { pass:data.overflow.scrollWidth <= data.overflow.clientWidth + 1, details:data.overflow };
}
async function screenshot(surface,page,filename) { await check(surface,'screenshot',async () => { await page.screenshot({path:path.join(out,filename),fullPage:true,timeout:10000}); return { pass:true, details:filename }; }); }
try {
  if (only !== 'overlays') {
    for (const theme of ['dark','light']) for (const [w,h] of [[1280,800],[1040,720],[820,620],[390,800]]) {
      const p = await open(`main-${theme}-${w}`,w,h,{theme});
      // Each tab is independently named and checked, even if a click fails.
      for (const [label,id] of tabs) {
        const name = `main-${theme}-${w}-${id}`, s = report.surfaces[name] = { checks:{}, errors:p.surface.errors, calls:[], events:[], unstubbed:[] };
        await check(s,'tab',async () => { const semantic = await clickTab(p.page,label); return {pass:semantic,details:semantic ? label : `${label}: role=tab missing; clicked legacy button`}; });
        await check(s,'theme',async () => { const classes = await p.page.locator('html').getAttribute('class'); return {pass:(classes || '').split(/\s+/).includes(theme),details:{expected:theme,classes}}; });
        if ([1040,1280].includes(w) && id !== 'profils') await check(s,'noscroll',() => p.page.evaluate((id) => {
          const panel = document.querySelector('[role=tabpanel]:not([hidden])');
          const totals = document.querySelector('[data-stats-totals]');
          const rect = totals?.getBoundingClientRect();
          const totalsVisible = id !== 'statistiques' || !!rect && rect.top >= 0 && rect.bottom <= innerHeight && rect.left >= 0 && rect.right <= innerWidth;
          return {pass: !!panel && panel.scrollHeight <= panel.clientHeight + 1 && totalsVisible, details: {scrollHeight: panel?.scrollHeight, clientHeight: panel?.clientHeight, totalsVisible}};
        }, id));
        await screenshot(s,p.page,`${name}.png`); await measurements(s,p.page,true); await check(s,'render',() => renderCheck(p.page));
        s.checks.errors = {pass:!s.errors.some(e => e.type === 'pageerror' || e.type === 'navigation'),details:s.errors};
        const audit = await p.page.evaluate(() => window.__audit).catch(() => null);
        if (audit) { s.calls = audit.calls; s.events = audit.events; s.unstubbed = audit.unstubbed; }
        s.checks.unstubbed = {pass:s.unstubbed.length === 0,details:s.unstubbed};
        s.pass = Object.values(s.checks).every(x=>x.pass);
        console.log(`${name}: ${s.pass ? 'PASS' : 'FAIL'} ${Object.entries(s.checks).filter(([,v])=>!v.pass).map(([k])=>k).join(', ')}`);
      }
      await finish(p, `main-${theme}-${w}`);
    }
    const p = await open('keyboard',1280,800);
    await check(p.surface,'keyboard',async () => {
      const steps = []; const record = async (step,id) => { const v = await p.page.evaluate(() => ({ hash:location.hash, selected:document.querySelector('[role=tab][aria-selected=true]')?.textContent?.trim(), focused:document.activeElement?.textContent?.trim(), focusedRole:document.activeElement?.getAttribute('role') })); const label = tabs.find(t=>t[1]===id)[0]; steps.push({step,expected:id,...v,pass:v.hash===`#onglet=${id}` && (label==='Journal' ? /^(Journal|Logs)$/.test(v.selected||'') : v.selected===label) && (step==='back' || v.focused===v.selected && v.focusedRole==='tab')}); };
      const semantic = await clickTab(p.page,'Paramètres'); await p.page.getByRole(semantic ? 'tab' : 'button',{name:'Paramètres',exact:true}).focus();
      for (const [key,id] of [['ArrowRight','kikimeter'],['End','journal'],['Home','parametres']]) { await p.page.keyboard.press(key); await p.page.waitForTimeout(100); await record(key,id); }
      await p.page.evaluate(() => history.back()); await p.page.waitForTimeout(300); await record('back','journal');
      await p.page.keyboard.press('Tab'); const focus = await p.page.evaluate(() => { const e=document.activeElement, s=getComputedStyle(e), focused={outline:s.outline,boxShadow:s.boxShadow, focusVisible:e.matches(':focus-visible'),tag:e.tagName,role:e.getAttribute('role'),text:(e.textContent||e.getAttribute('aria-label')||'').trim().slice(0,40), inPanel:!!e.closest('[role=tabpanel]')}; e.blur(); const b=getComputedStyle(e); return {...focused, blurred:{outline:b.outline,boxShadow:b.boxShadow}}; });
      const focusPass = focus.inPanel && focus.focusVisible && (focus.outline !== focus.blurred.outline || focus.boxShadow !== focus.blurred.boxShadow);
      return {pass:steps.every(x=>x.pass)&&focusPass,details:{steps,focus,focusPass}};
    }); await finish(p,'keyboard');
    const empty = await open('states',1280,800,{empty:true});
    for (const [label,id] of tabs.slice(0,3)) await check(empty.surface,`states-${id}`,async () => { await clickTab(empty.page,label); const text=await empty.page.locator('body').innerText(); const matches=text.match(/\b0\s+(?:instances|fenêtres?|dégâts)\b|\b0\.10\b/gi)||[]; await empty.page.screenshot({path:path.join(out,`main-empty-${id}.png`),fullPage:true}); return {pass:matches.length===0,details:{matches,screenshot:`main-empty-${id}.png`}}; });
    await finish(empty,'states');
    for (const motion of ['reduce','no-preference']) { const p = await open(`motion-${motion}`,1280,800,{motion}); await check(p.surface,'motion',async () => { await clickTab(p.page,'Kikimeter',0); const samples=await p.page.evaluate(async () => { const result=[], until=performance.now()+600; do { const a=document.getAnimations(); result.push({count:a.length,durations:a.map(x=>x.effect?.getComputedTiming().duration)}); await new Promise(r=>setTimeout(r,30)); } while(performance.now()<until); return result; }); return {pass:samples.some(x=>x.count>0),details:{max:Math.max(...samples.map(x=>x.count)),durations:[...new Set(samples.flatMap(x=>x.durations))]}}; }); await finish(p,`motion-${motion}`); }
  }
  if (only !== 'main') for (const [name,w,h,query] of [['kikimeter-demo-420',420,260,'window=kikimeter&demo'],['kikimeter-demo-390',390,260,'window=kikimeter&demo'],['notify',420,180,'window=notify'],['notify-turn',420,220,'window=notify'],['calibrate',1280,800,'window=calibrate'],['kikimeter-stratfu',420,800,'window=kikimeter&demo&stratfu'],['kikimeter-light',420,260,'window=kikimeter&demo'],['kikimeter-handle',30,30,'window=kikimeter-handle']]) {
    const p=await open(name,w,h,{query,overlay:true,theme:name === 'kikimeter-light' ? 'light' : 'dark'});
    if (name === 'notify-turn') {
      await p.page.evaluate(({runtime, config}) => { window.__emitAudit('config_updated', {...config, aux_window:{visible:true}}); window.__emitAudit('turn_event', {kind:'player_turn', character_name:'Fae-Lin', timestamp:new Date().toISOString()}); window.__emitAudit('runtime_snapshot', {runtime}); }, {runtime,config});
      await p.page.waitForTimeout(100);
      await screenshot(p.surface,p.page,'notify-turn-on.png');
      await check(p.surface,'details-on', async () => ({pass:await p.page.getByText('Détails techniques').isVisible(),details:'Détails activés'}));
      await p.page.evaluate(config => window.__emitAudit('config_updated', {...config, aux_window:{visible:false}}),config);
      await p.page.waitForTimeout(100);
      await p.page.screenshot({path:path.join(out,'notify-turn-off.png')});
      await check(p.surface,'details-off', async () => ({pass:await p.page.getByText('Détails techniques').count() === 0,details:'Détails désactivés'}));
    }
    // The Kikimeter sits on the game: discreet 24 px+ controls (WCAG 2.5.8 minimum), owner request 20/12.
    await screenshot(p.surface,p.page,`${name}.png`); await measurements(p.surface,p.page,false,name.startsWith('kikimeter-') ? 24 : 44);
    if (name === 'kikimeter-handle') { const fills = await p.page.evaluate(() => { const controls = document.querySelectorAll('button'); const r = controls[0]?.getBoundingClientRect(); return controls.length === 1 && r && r.x === 0 && r.y === 0 && r.width === innerWidth && r.height === innerHeight; }); if (fills) p.surface.checks.small = {pass:true,details:'Unique contrôle : occupe toute la fenêtre 30 × 30.'}; }
    await finish(p,name);
  }
} finally {
  report.offline = {pass:external.size===0,details:{unexpected:[...external], stratfuImageCount:allowedExternal.size, stratfuImages:[...allowedExternal]}}; report.unstubbed=[...unknown]; report.events=[...events]; report.errors=Object.entries(report.surfaces).flatMap(([surface,s])=>s.errors.map(e=>({surface,...e})));
  console.log(`offline: ${report.offline.pass ? 'PASS' : 'FAIL'} ${external.size} external request(s)`);
  await browser.close(); fs.writeFileSync(path.join(out,'report.json'),JSON.stringify(report,null,2));
}
if (!report.offline.pass || Object.values(report.surfaces).some(s=>!s.pass)) process.exitCode=1;
