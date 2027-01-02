import { WebviewWindow } from '@tauri-apps/api/window';
import type { CalibrationContext, CaptureRegion, RegionCapture, TurnMethod } from '$lib/types';
import { invoke } from '@tauri-apps/api/tauri';
import type {
  AppStatePayload,
  KikimeterMetric,
  KikimeterStatePayload,
  NotificationPosition,
  PermissionState,
  Theme,
  TurnFollowPayload,
  UserConfig,
} from '$lib/types';

export function getSouffleur() {
  return invoke<import('$lib/types').SouffleurPayload>('get_souffleur');
}

export function setSouffleur(
  enabled: boolean,
  voice: boolean,
  clickThrough: boolean,
  alerts: import('$lib/types').AlertKind[],
  hunted: string[],
) {
  return invoke<UserConfig>('set_souffleur', { enabled, voice, clickThrough, alerts, hunted });
}

export function setSouffleurDetail(open: boolean) {
  return invoke<void>('set_souffleur_detail', { open });
}

export function loadInitialState() {
  return invoke<AppStatePayload>('get_initial_state');
}

export function setFollowTurn(enabled: boolean) {
  return invoke<TurnFollowPayload>('set_follow_turn', { enabled });
}
export function getTurnFollow() {
  return invoke<TurnFollowPayload>('get_turn_follow');
}
export function setGameDir(path: string) {
  return invoke<TurnFollowPayload>('set_game_dir', { path });
}
export function finishSetup() {
  return invoke<UserConfig>('finish_setup');
}

export function toggleNotify() {
  return invoke<UserConfig>('toggle_notify');
}

export function toggleNotifyEnd() {
  return invoke<UserConfig>('toggle_notify_end');
}

export function toggleSound() {
  return invoke<UserConfig>('toggle_sound');
}

export function setNotificationPosition(position: NotificationPosition) {
  return invoke<UserConfig>('set_notification_position', { position });
}

export function setTheme(theme: Theme) {
  return invoke<UserConfig>('set_theme', { theme });
}

export function copySoundFile(path: string) {
  return invoke<void>('copy_sound_file', { path });
}

export function focusWindow(handle: number) {
  return invoke<void>('focus_window', { handle });
}

export function focusNextWindow() {
  return invoke<void>('focus_next_window');
}

export function openPermissionSettings(permission: PermissionState) {
  return invoke<void>('open_permission_settings', { permission });
}

export function setAuxVisible(visible: boolean) {
  return invoke<void>('set_aux_window_visible', { visible });
}

export function setStratfuExpanded(expanded: boolean) {
  return invoke<UserConfig>('set_stratfu_expanded', { expanded });
}

export function setKikimeterContentHeight(height: number) {
  return invoke<void>('set_kikimeter_content_height', { height });
}

export function getKikimeterState() {
  return invoke<KikimeterStatePayload>('get_kikimeter_state');
}

export function setKikimeterVisible(visible: boolean) {
  return invoke<KikimeterStatePayload>('set_kikimeter_visible', { visible });
}

export function setKikimeterLogPath(path: string | null) {
  return invoke<KikimeterStatePayload>('set_kikimeter_log_path', { path });
}

export function setKikimeterOpacity(opacity: number) {
  return invoke<KikimeterStatePayload>('set_kikimeter_opacity', { opacity });
}

export function setKikimeterScale(scale: number) {
  return invoke<KikimeterStatePayload>('set_kikimeter_scale', { scale });
}

export function setKikimeterClickThrough(enabled: boolean) {
  return invoke<KikimeterStatePayload>('set_kikimeter_click_through', { enabled });
}

export function setKikimeterAlwaysOnTop(enabled: boolean) {
  return invoke<KikimeterStatePayload>('set_kikimeter_always_on_top', { enabled });
}

export function setKikimeterMetric(metric: KikimeterMetric) {
  return invoke<KikimeterStatePayload>('set_kikimeter_metric', { metric });
}

export function setKikimeterPaused(paused: boolean) {
  return invoke<KikimeterStatePayload>('pause_kikimeter', { paused });
}

export function resetKikimeter() {
  return invoke<KikimeterStatePayload>('reset_kikimeter');
}

export function clearKikimeterFightHistory() {
  return invoke<KikimeterStatePayload>('clear_kikimeter_fight_history');
}

export function setKikimeterCharacterClass(name: string, breed: number | null) {
  return invoke<KikimeterStatePayload>('set_kikimeter_character_class', { name, breed });
}

export function setKikimeterCharacterAppearance(
  name: string,
  appearance: {
    sex: 'male' | 'female' | null;
    hair_color: string | null;
    skin_color: string | null;
  },
) {
  return invoke<KikimeterStatePayload>('set_kikimeter_character_appearance', {
    name,
    sex: appearance.sex,
    hairColor: appearance.hair_color,
    skinColor: appearance.skin_color,
  });
}

export function resetKikimeterCharacter(name: string) {
  return invoke<KikimeterStatePayload>('reset_kikimeter_character', { name });
}

export function deleteKikimeterCharacter(name: string) {
  return invoke<KikimeterStatePayload>('delete_kikimeter_character', { name });
}

export async function nudgeKikimeter(deltaX: number, deltaY: number) {
  return invoke<void>('nudge_kikimeter', { deltaX, deltaY });
}
export async function openCalibrationWindow() {
  const existing = WebviewWindow.getByLabel('calibration');
  if (existing) {
    await existing.show();
    await existing.setFocus();
    return existing;
  }

  const win = new WebviewWindow('calibration', {
    url: 'index.html?window=calibrate',
    visible: true,
    decorations: false,
    transparent: true,
    alwaysOnTop: true,
    focus: true,
    maximized: true,
    fullscreen: false,
    resizable: true,
    skipTaskbar: true,
  });

  await new Promise<void>((resolve, reject) => {
    win.once('tauri://created', () => resolve());
    win.once('tauri://error', (event) =>
      reject((event as { payload?: unknown }).payload ?? 'window error'),
    );
  });

  return win;
}

export function getCalibrationContext() {
  return invoke<CalibrationContext>('get_calibration_context');
}

export function captureCalibrationRegion(handle: number | null, region: CaptureRegion) {
  return invoke<RegionCapture>('capture_calibration_region', {
    handle,
    region,
  });
}

export function savePassRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>('save_pass_region', { region, windowHandle: windowHandle ?? null });
}

export function savePlayerNameRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>('save_player_name_region', {
    region,
    windowHandle: windowHandle ?? null,
  });
}

export function saveTimelineRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>('save_timeline_region', { region, windowHandle: windowHandle ?? null });
}

export function savePaPmRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>('save_pa_pm_region', { region, windowHandle: windowHandle ?? null });
}

export function setPassDetectionEnabled(enabled: boolean) {
  return invoke<UserConfig>('set_pass_detection_enabled', { enabled });
}

export function setOcrSampleInterval(ms: number) {
  return invoke<UserConfig>('set_ocr_sample_interval', { value: ms });
}

export function setScanInterval(ms: number) {
  return invoke<UserConfig>('set_scan_interval', { value: ms });
}

export function setOcrConfirmations(count: number) {
  return invoke<UserConfig>('set_ocr_confirmations', { value: count });
}

export function setOcrEnabled(enabled: boolean) {
  return invoke<UserConfig>('set_ocr_enabled', { enabled });
}

export function setMatchThreshold(value: number) {
  return invoke<UserConfig>('set_match_threshold', { value });
}

export function setTemplateSize(value: number) {
  return invoke<UserConfig>('set_template_size', { value });
}

export function saveProfile(name: string) {
  return invoke<UserConfig>('save_profile', { name });
}

export function loadProfile(name: string) {
  return invoke<UserConfig>('load_profile', { name });
}

export function deleteProfile(name: string) {
  return invoke<UserConfig>('delete_profile', { name });
}

export function setTurnMethod(method: TurnMethod) {
  return invoke<UserConfig>('set_turn_method', { method });
}
