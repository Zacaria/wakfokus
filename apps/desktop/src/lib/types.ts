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
  match_threshold?: number;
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

export interface DetectionSnapshot {
  in_fight: boolean;
  boutique_match: boolean;
  pa_pm_match: boolean;
  timeline_pass: boolean;
  timeline_allies: boolean;
  timeline_opponents: boolean;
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
  kind: 'player_turn' | 'end_turn' | 'permission_required' | 'permission_restored';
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
  region: CaptureRegion;
  custom_region?: CaptureRegion | null;
}

export interface RegionCapture {
  width: number;
  height: number;
  rgba: number[];
}
