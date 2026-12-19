export type PermissionState =
  | 'granted'
  | 'screen_recording_required'
  | 'accessibility_required'
  | 'unknown';

export type NotificationPosition =
  | 'top_left'
  | 'top'
  | 'top_right'
  | 'center'
  | 'bottom_left'
  | 'bottom'
  | 'bottom_right';

export type Theme = 'dark' | 'light';
export type KikimeterMetric = 'dealt' | 'received' | 'healing' | 'shields';
export type KikimeterStatus = 'waiting' | 'active' | 'partial' | 'ended' | 'paused' | 'error';

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type CaptureRegion = Rect;

export interface WindowPosition {
  x: number;
  y: number;
}

export interface AuxWindowConfig {
  visible: boolean;
  position?: WindowPosition | null;
}

export interface DetectionConfig {
  pass_region?: CaptureRegion | null;
  pass_colors?: PassColor[] | null;
  pass_template?: PassTemplate | null;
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
  show_pass_debug?: boolean;
  show_name_debug?: boolean;
  show_pass_preview?: boolean;
  show_pass_similarity?: boolean;
  show_check_flash?: boolean;
  show_fight_flag?: boolean;
  show_pass_flag?: boolean;
}

export interface UserConfig {
  focus_application: boolean;
  notify_user: boolean;
  notify_user_end_turn: boolean;
  enable_song: boolean;
  notification_position: NotificationPosition;
  theme: Theme;
  aux_window: AuxWindowConfig;
  detection: DetectionConfig;
  detection_profiles?: DetectionProfile[];
  active_profile?: string | null;
  overlay?: OverlayConfig;
  kikimeter: KikimeterConfig;
  stratfu: { monsters_visible: boolean; dungeon_visible: boolean };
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

export type KikimeterFaceReaction = "hit" | "heal_given" | "healed" | "berserk" | "kill" | "ko";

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

export type PassColor = [number, number, number];

export interface PassTemplate {
  width: number;
  height: number;
  data: number[];
}

export interface DetectionProfile {
  name: string;
  detection: DetectionConfig;
}

export interface OverlayConfig {
  show_pass_preview?: boolean;
  show_pass_similarity?: boolean;
  show_check_flash?: boolean;
  show_fight_flag?: boolean;
  show_pass_flag?: boolean;
  show_name_ocr?: boolean;
  show_ocr_debug?: boolean;
}

export interface DetectionSnapshot {
  in_fight: boolean;
  boutique_match: boolean;
  pa_pm_match: boolean;
  timeline_pass: boolean;
  timeline_allies: boolean;
  timeline_opponents: boolean;
  pass_similarity?: number | null;
  pass_preview_width?: number | null;
  pass_preview_height?: number | null;
  pass_preview_rgba?: number[] | null;
  name_ocr_text?: string | null;
  name_ocr_confidence?: number | null;
  raw_name_ocr_text?: string | null;
  raw_name_ocr_confirmed?: boolean;
  raw_name_ocr_count?: number | null;
}

export interface WindowSnapshot {
  handle: number;
  title: string;
  character_name: string;
  is_player_turn: boolean;
  last_update: string;
  detection: DetectionSnapshot;
}

export interface RuntimeSnapshot {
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
  kind: 'player_turn' | 'active_character_observed' | 'active_character_cleared' | 'end_turn' | 'permission_required' | 'permission_restored';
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

export interface CalibrationWindow {
  handle: number;
  title: string;
  bounds: Rect;
}

export interface CalibrationContext {
  window: CalibrationWindow;
  pass_region: CaptureRegion;
  pass_custom_region?: CaptureRegion | null;
  name_region: CaptureRegion;
  name_custom_region?: CaptureRegion | null;
  timeline_region: CaptureRegion;
  timeline_custom_region?: CaptureRegion | null;
  pa_pm_region: CaptureRegion;
  pa_pm_custom_region?: CaptureRegion | null;
}

export interface RegionCapture {
  width: number;
  height: number;
  rgba: number[];
}
