// Deterministic, fictional Tauri backend shared by the UX audit and the README captures.
// Every name and number here is invented; nothing reads a real Wakfu log or config.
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
export const config = { focus_application: true, notify_user: true, notify_user_end_turn: false, enable_song: true, notification_position: 'top_right', theme: 'dark', aux_window: { visible: true }, detection: { match_threshold: 0.85, pass_template_size: 48, pass_detection_enabled: true, ocr_enabled: true, scan_interval_ms: 200, ocr_sample_interval_ms: 100, ocr_confirmations: 5, pass_region: { x: 1630, y: 980, width: 48, height: 48 } }, detection_profiles: [{ name: 'Mac 1728', detection: {} }, { name: 'Tour 1440p', detection: {} }], active_profile: 'Mac 1728', overlay: { show_pass_preview: true, show_pass_similarity: true, show_fight_flag: true }, kikimeter: kcfg, stratfu: { expanded: true }, ui_defaults_version: 2 };
export const runtime = { permission: 'granted', windows: [ { handle: 11, title: 'Fae-Lin - WAKFU', character_name: 'Fae-Lin', is_player_turn: true, last_update: new Date(now).toISOString(), detection: det }, { handle: 12, title: 'Nim-Aster - WAKFU', character_name: 'Nim-Aster', is_player_turn: false, last_update: new Date(now).toISOString(), detection: { ...det, name_ocr_text: 'Nim-Aster' } }] };
const logs = ['2026-12-19T19:41:07+00:00\tplayer_turn\tFae-Lin (Fae-Lin - WAKFU)', '2026-12-19T19:40:52+00:00\tend_turn\tNim-Aster (Nim-Aster - WAKFU)', '2026-12-19T19:40:31+00:00\tactive_character_observed\tNim-Aster (Nim-Aster - WAKFU)', '2026-12-19T19:39:58+00:00\tpermission_restored\t'];
const configCommands = 'toggle_focus toggle_notify toggle_notify_end toggle_sound set_notification_position set_theme set_match_threshold set_template_size save_profile load_profile delete_profile set_stratfu_expanded save_pass_region save_player_name_region save_timeline_region save_pa_pm_region set_pass_detection_enabled set_ocr_sample_interval set_scan_interval set_ocr_confirmations set_ocr_enabled set_show_pass_preview set_show_pass_similarity set_show_check_flash set_show_fight_flag set_show_pass_flag set_show_name_ocr set_show_ocr_debug'.split(' ');
const kikiCommands = 'get_kikimeter_state set_kikimeter_visible set_kikimeter_log_path set_kikimeter_opacity set_kikimeter_scale set_kikimeter_click_through set_kikimeter_always_on_top set_kikimeter_metric pause_kikimeter reset_kikimeter clear_kikimeter_fight_history set_kikimeter_character_class set_kikimeter_character_appearance reset_kikimeter_character delete_kikimeter_character'.split(' ');
const voidCommands = 'copy_sound_file focus_window focus_next_window open_permission_settings set_aux_window_visible set_kikimeter_content_height nudge_kikimeter'.split(' ');

export function fixture(theme, empty) {
  const c = structuredClone(config); c.theme = theme;
  const k = structuredClone(kiki);
  if (empty) { k.snapshot = { status: 'idle', partial: false, ignored_lines: 0, players: [] }; k.history = { version: 2, characters: [], encounters: [] }; k.active_character = null; }
  return { initial: { config: c, runtime: empty ? { ...runtime, windows: [] } : runtime, logs, aux_visible: true }, config: c, kiki: k, configCommands, kikiCommands, voidCommands };
}

// Installs the fake IPC before the app boots. `window.__emitAudit(event, payload)` pushes a backend event.
export function installMock(page, { s, label, overlay }) {
  return page.addInitScript(({ s, label, overlay }) => {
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
  }, { s, label, overlay });
}
