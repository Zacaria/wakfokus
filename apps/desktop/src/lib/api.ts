import { invoke } from "@tauri-apps/api/tauri";
import { WebviewWindow } from "@tauri-apps/api/window";
import type {
  AppStatePayload,
  CalibrationContext,
  CaptureRegion,
  KikimeterMetric,
  KikimeterStatePayload,
  NotificationPosition,
  PassColor,
  PermissionState,
  RegionCapture,
  Theme,
  UserConfig,
} from "$lib/types";

export function loadInitialState() {
  return invoke<AppStatePayload>("get_initial_state");
}

export function toggleFocus() {
  return invoke<UserConfig>("toggle_focus");
}

export function toggleNotify() {
  return invoke<UserConfig>("toggle_notify");
}

export function toggleNotifyEnd() {
  return invoke<UserConfig>("toggle_notify_end");
}

export function toggleSound() {
  return invoke<UserConfig>("toggle_sound");
}

export function setNotificationPosition(position: NotificationPosition) {
  return invoke<UserConfig>("set_notification_position", { position });
}

export function setTheme(theme: Theme) {
  return invoke<UserConfig>("set_theme", { theme });
}

export function setMatchThreshold(value: number) {
  return invoke<UserConfig>("set_match_threshold", { value });
}

export function setTemplateSize(value: number) {
  return invoke<UserConfig>("set_template_size", { value });
}

export function saveProfile(name: string) {
  return invoke<UserConfig>("save_profile", { name });
}

export function loadProfile(name: string) {
  return invoke<UserConfig>("load_profile", { name });
}

export function deleteProfile(name: string) {
  return invoke<UserConfig>("delete_profile", { name });
}

export function copySoundFile(path: string) {
  return invoke<void>("copy_sound_file", { path });
}

export function focusWindow(handle: number) {
  return invoke<void>("focus_window", { handle });
}

export function focusNextWindow() {
  return invoke<void>("focus_next_window");
}

export function openPermissionSettings(permission: PermissionState) {
  return invoke<void>("open_permission_settings", { permission });
}

export function setAuxVisible(visible: boolean) {
  return invoke<void>("set_aux_window_visible", { visible });
}

export function setStratfuWindowVisible(window: 'monsters' | 'dungeon', visible: boolean) {
  return invoke<UserConfig>('set_stratfu_window_visible', { window, visible });
}

export function openDungeonPicker() {
  return invoke<UserConfig>('open_dungeon_picker');
}

export function getKikimeterState() {
  return invoke<KikimeterStatePayload>("get_kikimeter_state");
}

export function setKikimeterVisible(visible: boolean) {
  return invoke<KikimeterStatePayload>("set_kikimeter_visible", { visible });
}

export function setKikimeterLogPath(path: string | null) {
  return invoke<KikimeterStatePayload>("set_kikimeter_log_path", { path });
}

export function setKikimeterOpacity(opacity: number) {
  return invoke<KikimeterStatePayload>("set_kikimeter_opacity", { opacity });
}

export function setKikimeterScale(scale: number) {
  return invoke<KikimeterStatePayload>("set_kikimeter_scale", { scale });
}

export function setKikimeterClickThrough(enabled: boolean) {
  return invoke<KikimeterStatePayload>("set_kikimeter_click_through", { enabled });
}

export function setKikimeterAlwaysOnTop(enabled: boolean) {
  return invoke<KikimeterStatePayload>("set_kikimeter_always_on_top", { enabled });
}

export function setKikimeterMetric(metric: KikimeterMetric) {
  return invoke<KikimeterStatePayload>("set_kikimeter_metric", { metric });
}

export function setKikimeterPaused(paused: boolean) {
  return invoke<KikimeterStatePayload>("pause_kikimeter", { paused });
}

export function resetKikimeter() {
  return invoke<KikimeterStatePayload>("reset_kikimeter");
}

export function clearKikimeterFightHistory() {
  return invoke<KikimeterStatePayload>("clear_kikimeter_fight_history");
}

export function setKikimeterCharacterClass(name: string, breed: number | null) {
  return invoke<KikimeterStatePayload>("set_kikimeter_character_class", { name, breed });
}

export function setKikimeterCharacterAppearance(
  name: string,
  appearance: { sex: "male" | "female" | null; hair_color: string | null; skin_color: string | null },
) {
  return invoke<KikimeterStatePayload>("set_kikimeter_character_appearance", {
    name,
    sex: appearance.sex,
    hairColor: appearance.hair_color,
    skinColor: appearance.skin_color,
  });
}

export function resetKikimeterCharacter(name: string) {
  return invoke<KikimeterStatePayload>("reset_kikimeter_character", { name });
}

export function deleteKikimeterCharacter(name: string) {
  return invoke<KikimeterStatePayload>("delete_kikimeter_character", { name });
}

export async function nudgeKikimeter(deltaX: number, deltaY: number) {
  return invoke<void>("nudge_kikimeter", { deltaX, deltaY });
}

export async function openCalibrationWindow() {
  const existing = WebviewWindow.getByLabel("calibration");
  if (existing) {
    await existing.show();
    await existing.setFocus();
    return existing;
  }

  const win = new WebviewWindow("calibration", {
    url: "index.html?window=calibrate",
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
    win.once("tauri://created", () => resolve());
    win.once("tauri://error", (event) =>
      reject((event as { payload?: unknown }).payload ?? "window error")
    );
  });

  return win;
}

export function getCalibrationContext() {
  return invoke<CalibrationContext>("get_calibration_context");
}

export function captureCalibrationRegion(
  handle: number | null,
  region: CaptureRegion
) {
  return invoke<RegionCapture>("capture_calibration_region", {
    handle,
    region,
  });
}

export function savePassRegion(
  region: CaptureRegion | null,
  passColors?: PassColor[] | null,
  windowHandle?: number | null
) {
  return invoke<UserConfig>("save_pass_region", { region, passColors, windowHandle: windowHandle ?? null });
}

export function savePlayerNameRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>("save_player_name_region", { region, windowHandle: windowHandle ?? null });
}

export function saveTimelineRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>("save_timeline_region", { region, windowHandle: windowHandle ?? null });
}

export function savePaPmRegion(region: CaptureRegion | null, windowHandle?: number | null) {
  return invoke<UserConfig>("save_pa_pm_region", { region, windowHandle: windowHandle ?? null });
}

export function setPassDetectionEnabled(enabled: boolean) {
  return invoke<UserConfig>("set_pass_detection_enabled", { enabled });
}

export function setOcrSampleInterval(ms: number) {
  return invoke<UserConfig>("set_ocr_sample_interval", { value: ms });
}

export function setScanInterval(ms: number) {
  return invoke<UserConfig>("set_scan_interval", { value: ms });
}

export function setOcrConfirmations(count: number) {
  return invoke<UserConfig>("set_ocr_confirmations", { value: count });
}

export function setOcrEnabled(enabled: boolean) {
  return invoke<UserConfig>("set_ocr_enabled", { enabled });
}

export function setShowPassPreview(enabled: boolean) {
  return invoke<UserConfig>("set_show_pass_preview", { enabled });
}

export function setShowPassSimilarity(enabled: boolean) {
  return invoke<UserConfig>("set_show_pass_similarity", { enabled });
}

export function setShowCheckFlash(enabled: boolean) {
  return invoke<UserConfig>("set_show_check_flash", { enabled });
}

export function setShowFightFlag(enabled: boolean) {
  return invoke<UserConfig>("set_show_fight_flag", { enabled });
}

export function setShowPassFlag(enabled: boolean) {
  return invoke<UserConfig>("set_show_pass_flag", { enabled });
}

export function setShowNameOcr(enabled: boolean) {
  return invoke<UserConfig>("set_show_name_ocr", { enabled });
}

export function setShowOcrDebug(enabled: boolean) {
  return invoke<UserConfig>("set_show_ocr_debug", { enabled });
}
