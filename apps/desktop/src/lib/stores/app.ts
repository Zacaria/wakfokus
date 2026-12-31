import { listen } from '@tauri-apps/api/event';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { writable } from 'svelte/store';
import { toast } from '$lib/components/ui/toast';
import type {
  AppStatePayload,
  BackendStatusPayload,
  KikimeterStatePayload,
  RuntimeSnapshot,
  TurnEventPayload,
  UserConfig,
  TurnFollowPayload,
} from '$lib/types';
import { getKikimeterState, loadInitialState, getTurnFollow } from '$lib/api';

export const turnFollow = writable<TurnFollowPayload | null>(null);
export const config = writable<UserConfig | null>(null);
export const runtime = writable<RuntimeSnapshot | null>(null);
export const logs = writable<string[]>([]);
export const ready = writable(false);
export const statusMessage = writable<string>('');
export const lastEvent = writable<TurnEventPayload | null>(null);
export const auxVisible = writable(true);
export const kikimeter = writable<KikimeterStatePayload | null>(null);

let initialized = false;
const unlisten: UnlistenFn[] = [];

export async function initAppState() {
  if (initialized) return;
  const initial = await loadInitialState();
  config.set(initial.config);
  runtime.set(initial.runtime);
  logs.set(initial.logs);
  const auxIsVisible = initial.config?.aux_window?.visible ?? initial.aux_visible ?? true;
  auxVisible.set(auxIsVisible);
  ready.set(true);
  initialized = true;

  unlisten.push(
    await listen<{ runtime: RuntimeSnapshot; logs: string[] }>('runtime_snapshot', (event) => {
      runtime.set(event.payload.runtime);
      logs.set(event.payload.logs);
    }),
  );

  unlisten.push(
    await listen<UserConfig>('config_updated', (event) => {
      config.set(event.payload);
      if (event.payload.aux_window?.visible !== undefined) {
        auxVisible.set(event.payload.aux_window.visible);
      }
    }),
  );

  unlisten.push(
    await listen<BackendStatusPayload>('status_message', (event) => {
      statusMessage.set(event.payload.message);
      toast({
        title: event.payload.message,
        variant: event.payload.severity ?? 'default',
      });
    }),
  );

  unlisten.push(
    await listen<TurnEventPayload>('turn_event', (event) => {
      lastEvent.set(event.payload);
    }),
  );

  unlisten.push(
    await listen<KikimeterStatePayload>('kikimeter_snapshot', (event) => {
      kikimeter.set(event.payload);
    }),
  );

  unlisten.push(
    await listen<TurnFollowPayload>('turn_follow', (event) => turnFollow.set(event.payload)),
  );
  turnFollow.set(await getTurnFollow());
  kikimeter.set(await getKikimeterState());
}

export function disposeListeners() {
  unlisten.forEach((fn) => {
    fn();
  });
  unlisten.length = 0;
  initialized = false;
}
