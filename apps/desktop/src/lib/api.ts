import { invoke } from "@tauri-apps/api/tauri";
import type {
  AppStatePayload,
  KikimeterMetric,
  KikimeterStatePayload,
  NotificationPosition,
  PermissionState,
  Theme,
  TurnFollowPayload,
  UserConfig,
} from "$lib/types";

export function loadInitialState() {
  return invoke<AppStatePayload>("get_initial_state");
}

export function setFollowTurn(enabled: boolean) { return invoke<TurnFollowPayload>("set_follow_turn", { enabled }); }
export function getTurnFollow() { return invoke<TurnFollowPayload>("get_turn_follow"); }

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

export function setStratfuExpanded(expanded: boolean) {
  return invoke<UserConfig>('set_stratfu_expanded', { expanded });
}

export function setKikimeterContentHeight(height: number) {
  return invoke<void>('set_kikimeter_content_height', { height });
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
