export type PermissionState =
  'granted' | 'screen_recording_required' | 'accessibility_required' | 'unknown';

export type NotificationPosition =
  'top_left' | 'top' | 'top_right' | 'center' | 'bottom_left' | 'bottom' | 'bottom_right';

export type Theme = 'dark' | 'light';
export type KikimeterMetric = 'dealt' | 'received' | 'healing' | 'shields';
export type KikimeterStatus = 'waiting' | 'active' | 'partial' | 'ended' | 'paused' | 'error';

export interface WindowPosition {
  x: number;
  y: number;
}

export interface AuxWindowConfig {
  visible: boolean;
  position?: WindowPosition | null;
}

export type TurnMethod = 'journal' | 'ocr';
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
export type CaptureRegion = Rect;
export interface DetectionConfig {
  pass_region?: CaptureRegion | null;
  pass_template?: { width: number; height: number; data: number[] } | null;
  pass_template_size?: number;
  match_threshold?: number;
  pass_detection_enabled?: boolean;
  player_name_region?: CaptureRegion | null;
  timeline_region?: CaptureRegion | null;
  pa_pm_region?: CaptureRegion | null;
  scan_interval_ms?: number;
  ocr_enabled?: boolean;
  ocr_sample_interval_ms?: number;
  ocr_confirmations?: number;
}
export interface DetectionProfile {
  name: string;
  detection: DetectionConfig;
}
export interface CalibrationContext {
  window: { handle: number; title: string; bounds: Rect };
  pass_region: CaptureRegion;
  name_region: CaptureRegion;
  timeline_region: CaptureRegion;
  pa_pm_region: CaptureRegion;
}
export interface RegionCapture {
  width: number;
  height: number;
  rgba: number[];
}
export type AlertKind =
  'pointe_affutee' | 'resistance_champetre' | 'balise_affutee' | 'puissance_draconique';
export interface Alert {
  id: number;
  kind: AlertKind;
  actor: string;
}
export interface SouffleurPayload {
  voice: boolean;
  alerts: Alert[];
  session: SouffleurSession;
}
export interface SouffleurSession {
  xp_per_hour: number | null;
  fights: number;
  kamas: number;
  loot: { name: string; amount: number }[];
  xp: { name: string; amount: number; breed: number | null }[];
  hunts: { name: string; ago: number | null; tracked: number }[];
}
export interface SouffleurConfig {
  enabled: boolean;
  voice: boolean;
  click_through: boolean;
  characters: string[];
  alerts: AlertKind[];
  hunted: string[];
  position: WindowPosition | null;
}

export interface UserConfig {
  setup_done: boolean;
  game_dir?: string | null;
  turn_method: TurnMethod;
  detection: DetectionConfig;
  detection_profiles: DetectionProfile[];
  active_profile?: string | null;
  follow_turn: boolean;
  notify_user: boolean;
  notify_user_end_turn: boolean;
  enable_song: boolean;
  notification_position: NotificationPosition;
  theme: Theme;
  aux_window: AuxWindowConfig;
  kikimeter: KikimeterConfig;
  souffleur: SouffleurConfig;
  stratfu: { expanded: boolean };
  ui_defaults_version?: number;
}

export interface KikimeterConfig {
  enabled: boolean;
  visible: boolean;
  log_path?: string | null;
  position?: WindowPosition | null;
  opacity: number;
  scale: number;
  click_through: boolean;
  always_on_top: boolean;
  selected_metric: KikimeterMetric;
}

export interface KikimeterPlayer {
  name: string;
  breed?: number | null;
  player_id?: number | null;
  damage_dealt: number;
  damage_received: number;
  healing: number;
  shields: number;
  eliminations: number;
  suffered_kos: number;
}

export type KikimeterFaceReaction = 'hit' | 'heal_given' | 'healed' | 'berserk' | 'kill' | 'ko';

export interface KikimeterFace {
  reaction?: KikimeterFaceReaction | null;
  reaction_seq: number;
  knocked_out: boolean;
  berserk: boolean;
}

export interface KikimeterSnapshot {
  status: KikimeterStatus;
  partial: boolean;
  players: KikimeterPlayer[];
  ignored_lines: number;
}

export interface KikimeterStatePayload {
  config: KikimeterConfig;
  snapshot: KikimeterSnapshot;
  faces?: Record<string, KikimeterFace>;
  encounter_generation: number;
  history: KikimeterHistorySnapshot;
  active_character?: string | null;
  log_path?: string | null;
  expected_log_path?: string | null;
  log_healthy: boolean;
  error?: string | null;
  history_error?: string | null;
}

export interface KikimeterCharacterHistory {
  name: string;
  detected_breed?: number | null;
  class_override?: number | null;
  sex?: 'male' | 'female' | null;
  hair_color?: string | null;
  skin_color?: string | null;
  player_id?: number | null;
  damage_dealt: number;
  damage_received: number;
  healing: number;
  shields: number;
  fights: number;
  eliminations: number;
  suffered_kos: number;
}

export interface KikimeterHistorySnapshot {
  version: number;
  characters: KikimeterCharacterHistory[];
  encounters: KikimeterEncounterHistory[];
}

export interface KikimeterEncounterHistory {
  id: number;
  completed_at_ms: number;
  partial: boolean;
  players: KikimeterPlayer[];
}

export interface WindowSnapshot {
  handle: number;
  title: string;
  character_name: string;
  is_player_turn: boolean;
  last_update: string;
  in_fight: boolean;
  screen?: {
    in_fight: boolean;
    pass_visible: boolean;
    pass_similarity?: number | null;
    name_read?: string | null;
  } | null;
}

export interface RuntimeSnapshot {
  ocr_models_missing: boolean;
  permission: PermissionState;
  windows: WindowSnapshot[];
}

export interface AppStatePayload {
  config: UserConfig;
  runtime: RuntimeSnapshot;
  logs: string[];
  aux_visible: boolean;
}

export interface TurnEventPayload {
  kind:
    | 'player_turn'
    | 'active_character_observed'
    | 'active_character_cleared'
    | 'end_turn'
    | 'permission_required'
    | 'permission_restored';
  character_name?: string;
  timestamp: string;
  window_handle?: number;
  window_title?: string;
  permission?: PermissionState;
}

export interface BackendStatusPayload {
  message: string;
  severity: 'success' | 'error' | 'warning' | 'default';
}

export interface NotificationPayload {
  message: string;
  event_type: 'player_turn' | 'end_turn';
  character_name?: string;
  window_handle?: number;
  position: NotificationPosition;
  duration_ms: number;
}

export interface TurnFollowPayload {
  game_dir: string | null;
  needs_accessibility: boolean;
  enabled: boolean;
  java_option: string;
  signal: 'off' | 'missing' | 'waiting' | 'received';
  last_character: string | null;
  last_turn_at: string | null;
  error: string | null;
}
