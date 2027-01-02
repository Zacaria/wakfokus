// Deterministic, fictional Tauri backend shared by the UX audit and the README captures.
// Every name and number here is invented; nothing reads a real Wakfu log or config.
const now = Date.now();
const P = (name, breed, id, d, r, h, s, e = 0, k = 0) => ({
  name,
  breed,
  player_id: id,
  damage_dealt: d,
  damage_received: r,
  healing: h,
  shields: s,
  eliminations: e,
  suffered_kos: k,
});
const kcfg = {
  enabled: true,
  visible: true,
  log_path: '/demo/journal.txt',
  position: null,
  opacity: 90,
  scale: 100,
  click_through: false,
  always_on_top: true,
  selected_metric: 'dealt',
};
const kiki = {
  config: kcfg,
  log_healthy: true,
  log_path: kcfg.log_path,
  encounter_generation: 3,
  active_character: 'Fae-Lin',
  snapshot: {
    status: 'active',
    partial: false,
    ignored_lines: 0,
    players: [
      P('Nim-Aster', 8, 101, 48210, 9640, 1280, 6200, 4),
      P('Fae-Lin', 7, 102, 36140, 12880, 8420, 2400, 2),
      P('Rook', 1, 103, 21980, 15110, 520, 9800, 1),
    ],
  },
  history: {
    version: 2,
    characters: [
      {
        name: 'Nim-Aster',
        detected_breed: 8,
        sex: 'female',
        hair_color: '#3a7bd5',
        skin_color: '#8d5524',
        player_id: 101,
        damage_dealt: 61260,
        damage_received: 11370,
        healing: 980,
        shields: 7700,
        fights: 2,
        eliminations: 5,
        suffered_kos: 0,
      },
      {
        name: 'Fae-Lin',
        detected_breed: 7,
        player_id: 102,
        damage_dealt: 48280,
        damage_received: 16230,
        healing: 12390,
        shields: 3080,
        fights: 2,
        eliminations: 3,
        suffered_kos: 1,
      },
      {
        name: 'Rook',
        detected_breed: 1,
        player_id: 103,
        damage_dealt: 0,
        damage_received: 0,
        healing: 0,
        shields: 0,
        fights: 0,
        eliminations: 0,
        suffered_kos: 0,
      },
    ],
    encounters: [
      {
        id: 1,
        completed_at_ms: now - 18 * 60000,
        partial: true,
        players: [
          P('Nim-Aster', 8, 101, 22140, 4120, 0, 3100, 2),
          P('Fae-Lin', 7, 102, 19820, 6890, 5270, 1200, 1),
        ],
      },
      {
        id: 2,
        completed_at_ms: now - 7 * 60000,
        partial: false,
        players: [
          P('Nim-Aster', 8, 101, 39120, 7250, 980, 4600, 3),
          P('Fae-Lin', 7, 102, 28460, 9340, 7120, 1880, 2, 1),
        ],
      },
    ],
  },
};
const detection = {
  pass_detection_enabled: true,
  pass_template: { width: 1, height: 1, data: [0] },
  match_threshold: 0.1,
  pass_template_size: 32,
  ocr_enabled: true,
  scan_interval_ms: 200,
  ocr_sample_interval_ms: 100,
  ocr_confirmations: 5,
  pass_region: { x: 400, y: 400, width: 100, height: 70 },
};
export const config = {
  setup_done: true,
  game_dir: '/demo/Wakfu',
  turn_method: 'journal',
  detection,
  detection_profiles: [
    { name: 'Écran 1728', detection },
    { name: 'Écran 1440p', detection },
  ],
  active_profile: 'Écran 1728',
  follow_turn: true,
  notify_user: true,
  notify_user_end_turn: false,
  enable_song: true,
  notification_position: 'top_right',
  theme: 'dark',
  aux_window: { visible: true },
  kikimeter: kcfg,
  souffleur: {
    enabled: true,
    voice: false,
    click_through: true,
    characters: ['Nim-Aster'],
    alerts: [],
    hunted: [],
    position: null,
  },
  stratfu: { expanded: true },
  ui_defaults_version: 2,
};
export const runtime = {
  ocr_models_missing: false,
  permission: 'granted',
  windows: [
    {
      handle: 11,
      title: 'Fae-Lin - WAKFU',
      character_name: 'Fae-Lin',
      is_player_turn: true,
      in_fight: true,
      screen: { in_fight: true, pass_visible: true, pass_similarity: 0.04, name_read: 'Fae-Lin' },
      last_update: new Date(now).toISOString(),
    },
    {
      handle: 12,
      title: 'Nim-Aster - WAKFU',
      character_name: 'Nim-Aster',
      is_player_turn: false,
      in_fight: true,
      screen: { in_fight: true, pass_visible: true, pass_similarity: 0.04, name_read: 'Fae-Lin' },
      last_update: new Date(now).toISOString(),
    },
  ],
};
const logs = [
  '2026-12-19T19:41:07+00:00\tplayer_turn\tFae-Lin (Fae-Lin - WAKFU)',
  '2026-12-19T19:40:52+00:00\tend_turn\tNim-Aster (Nim-Aster - WAKFU)',
  '2026-12-19T19:40:31+00:00\tactive_character_observed\tNim-Aster (Nim-Aster - WAKFU)',
  '2026-12-19T19:39:58+00:00\tpermission_restored\t',
];
const configCommands =
  'save_profile load_profile delete_profile save_pass_region save_player_name_region save_timeline_region save_pa_pm_region set_match_threshold set_pass_detection_enabled set_scan_interval set_ocr_sample_interval set_ocr_confirmations set_template_size set_ocr_enabled toggle_notify toggle_notify_end toggle_sound set_notification_position set_theme set_stratfu_expanded'.split(
    ' ',
  );
const kikiCommands =
  'get_kikimeter_state set_kikimeter_visible set_kikimeter_log_path set_kikimeter_opacity set_kikimeter_scale set_kikimeter_click_through set_kikimeter_always_on_top set_kikimeter_metric pause_kikimeter reset_kikimeter clear_kikimeter_fight_history set_kikimeter_character_class set_kikimeter_character_appearance reset_kikimeter_character delete_kikimeter_character'.split(
    ' ',
  );
const voidCommands =
  'copy_sound_file focus_window focus_next_window open_permission_settings set_aux_window_visible set_kikimeter_content_height nudge_kikimeter'.split(
    ' ',
  );

export function fixture(theme, empty, signal = 'waiting', method = 'journal', overrides = {}) {
  const c = structuredClone(config);
  c.theme = theme;
  c.turn_method = method;
  c.follow_turn = signal !== 'off';
  const k = structuredClone(kiki);
  if (empty) {
    k.snapshot = { status: 'idle', partial: false, ignored_lines: 0, players: [] };
    k.history = { version: 2, characters: [], encounters: [] };
    k.active_character = null;
  }
  Object.assign(c, overrides.config);
  const rt = {
    ...structuredClone(runtime),
    ...(empty ? { windows: [] } : {}),
    ...overrides.runtime,
  };
  return {
    turnFollow: {
      enabled: signal !== 'off',
      java_option: '-Xbootclasspath/a:/demo/wakfocus',
      signal,
      last_character: signal === 'received' ? 'Fae-Lin' : null,
      last_turn_at: signal === 'received' ? new Date(now).toISOString() : null,
      error: null,
      game_dir: '/demo/Wakfu',
      needs_accessibility: true,
      ...overrides.turnFollow,
    },
    initial: { config: c, runtime: rt, logs, aux_visible: true },
    config: c,
    kiki: k,
    configCommands,
    kikiCommands,
    voidCommands,
  };
}

// Installs the fake IPC before the app boots. `window.__emitAudit(event, payload)` pushes a backend event.
export function installMock(page, { s, label, overlay }) {
  return page.addInitScript(
    ({ s, label, overlay }) => {
      window.__TAURI_METADATA__ = { __windows: [{ label }], __currentWindow: { label } };
      window.__audit = { calls: [], unstubbed: [], events: [] };
      window.__handlers = {};
      window.__setTurn = (changes) => Object.assign(s.turnFollow, changes);
      window.__emitAudit = (event, payload) =>
        (window.__handlers[event] || []).forEach((id) => {
          window[`_${id}`]?.({ event, id: 1, payload });
        });
      window.__TAURI_IPC__ = (m) => {
        let r = null;
        const c = m.cmd;
        window.__audit.calls.push(c);
        if (c === 'get_initial_state') r = s.initial;
        else if (c === 'set_turn_method') {
          s.config.turn_method = m.method;
          r = s.config;
          window.__emitAudit('config_updated', s.config);
        } else if (c === 'get_calibration_context')
          r = {
            window: {
              handle: 11,
              title: 'Fae-Lin',
              bounds: { x: 0, y: 0, width: 1280, height: 800 },
            },
            pass_region: { x: 400, y: 400, width: 100, height: 70 },
            name_region: { x: 600, y: 400, width: 100, height: 70 },
            timeline_region: { x: 800, y: 400, width: 100, height: 70 },
            pa_pm_region: { x: 500, y: 500, width: 100, height: 70 },
          };
        else if (c === 'capture_calibration_region')
          r = { width: 1, height: 1, rgba: [0, 0, 0, 255] };
        else if (c === 'get_turn_follow') r = s.turnFollow;
        else if (c === 'set_game_dir') {
          s.turnFollow.game_dir = m.path;
          s.config.game_dir = m.path;
          r = s.turnFollow;
        } else if (c === 'finish_setup') {
          s.config.setup_done = true;
          r = s.config;
        } else if (c === 'set_follow_turn') {
          s.config.follow_turn = m.enabled;
          s.turnFollow.enabled = m.enabled;
          s.turnFollow.signal = m.enabled ? 'waiting' : 'off';
          r = s.turnFollow;
          window.__emitAudit('config_updated', s.config);
        } else if (c === 'set_souffleur') {
          Object.assign(s.config.souffleur, {
            enabled: m.enabled,
            voice: m.voice,
            click_through: m.clickThrough,
            alerts: m.alerts,
            hunted: m.hunted,
          });
          r = s.config;
        } else if (c === 'get_souffleur')
          r = {
            voice: false,
            alerts: [],
            session: { xp_per_hour: null, fights: 0, kamas: 0, loot: [], xp: [], hunts: [] },
          };
        else if (c === 'set_souffleur_detail') r = null;
        else if (s.kikiCommands.includes(c)) r = s.kiki;
        else if (s.configCommands.includes(c)) {
          const fields = {
            set_match_threshold: 'match_threshold',
            set_pass_detection_enabled: 'pass_detection_enabled',
            set_scan_interval: 'scan_interval_ms',
            set_ocr_sample_interval: 'ocr_sample_interval_ms',
            set_ocr_confirmations: 'ocr_confirmations',
            set_template_size: 'pass_template_size',
            set_ocr_enabled: 'ocr_enabled',
            save_pass_region: 'pass_region',
            save_player_name_region: 'player_name_region',
            save_timeline_region: 'timeline_region',
            save_pa_pm_region: 'pa_pm_region',
          };
          if (fields[c]) s.config.detection[fields[c]] = m.enabled ?? m.value ?? m.region ?? null;
          if (c === 'save_profile') {
            s.config.detection_profiles = s.config.detection_profiles.filter(
              (p) => p.name !== m.name,
            );
            s.config.detection_profiles.push({
              name: m.name,
              detection: structuredClone(s.config.detection),
            });
            s.config.active_profile = m.name;
          }
          if (c === 'load_profile') {
            const p = s.config.detection_profiles.find((p) => p.name === m.name);
            if (p) {
              s.config.detection = structuredClone(p.detection);
              s.config.active_profile = p.name;
            }
          }
          if (c === 'delete_profile') {
            s.config.detection_profiles = s.config.detection_profiles.filter(
              (p) => p.name !== m.name,
            );
            if (s.config.active_profile === m.name) s.config.active_profile = null;
          }
          r = s.config;
          window.__emitAudit('config_updated', s.config);
        } else if (s.voidCommands.includes(c)) r = null;
        else if (c === 'get_dungeon_catalog') r = JSON.stringify({ generatedAt: '', dungeons: [] });
        else if (c === 'get_monster_sheets') r = JSON.stringify({ monsters: {} });
        else if (['get_stratfu_state', 'select_dungeon', 'refresh_dungeon_catalog'].includes(c))
          r = {
            dungeonSlug: null,
            manual: false,
            monsters: [],
            monsterData: {
              generatedAt: '',
              fetchedAt: null,
              checkedAt: null,
              status: 'seed',
              message: '',
            },
            catalog: {
              version: '',
              generatedAt: '',
              fetchedAt: null,
              checkedAt: null,
              status: 'seed',
              message: '',
            },
          };
        else if (c === 'tauri') {
          if (m.__tauriModule === 'Event') {
            if (m.message?.event) window.__audit.events.push(m.message.event);
            if (m.message?.cmd === 'listen') {
              window.__handlers[m.message.event] ||= [];
              window.__handlers[m.message.event].push(m.message.handler);
            }
            r = 1;
          }
        } else window.__audit.unstubbed.push(c);
        setTimeout(() => window[`_${m.callback}`]?.(r), 0);
      };
      if (overlay)
        document.addEventListener('DOMContentLoaded', () => {
          document.documentElement.style.backgroundColor = 'rgb(128, 128, 128)';
        });
    },
    { s, label, overlay },
  );
}
