import { listen } from '@tauri-apps/api/event';
import { loadInitialState } from './api';
import { config } from './stores/app';
import { installDither } from './dither';
import type { UserConfig } from './types';

export function applyTheme(theme: 'dark' | 'light'): void {
  const root = document.documentElement;
  root.classList.remove('dark', 'light');
  root.classList.add(theme);
  installDither();
}

export async function watchTheme(): Promise<() => void> {
  applyTheme('dark');
  let updated = false;
  const unsubscribe = config.subscribe((value) => {
    if (value?.theme) {
      updated = true;
      applyTheme(value.theme);
    }
  });
  let unlisten = () => {};
  try {
    unlisten = await listen<UserConfig>('config_updated', (event) => {
      updated = true;
      applyTheme(event.payload.theme);
    });
    const initial = await loadInitialState();
    if (!updated) applyTheme(initial.config.theme);
  } catch {
    // Browser preview has no Tauri IPC; the initial dark theme remains usable.
  }
  return () => {
    unsubscribe();
    unlisten();
  };
}
