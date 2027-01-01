import { invoke } from '@tauri-apps/api/tauri';
import { listen } from '@tauri-apps/api/event';
import type { Catalog, Monster, StratfuState } from './stratfu';

const params = new URLSearchParams(location.search);
export const demo = params.has('demo');
async function json<T>(url: string): Promise<T> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`Chargement impossible (${response.status})`);
  return response.json();
}
export async function loadCatalog(): Promise<Catalog> {
  if (demo) return json<Catalog>(params.get('catalog') || '/demo/stratfu-catalog.sample.json');
  return JSON.parse(await invoke<string>('get_dungeon_catalog')) as Catalog;
}
export async function loadMonsters(): Promise<{ monsters: Record<string, Monster> }> {
  if (demo) return json('/data/stratfu/monsters.json');
  return JSON.parse(await invoke<string>('get_monster_sheets'));
}
export async function loadState(): Promise<StratfuState> {
  if (!demo) return invoke<StratfuState>('get_stratfu_state');
  const url = params.get('state');
  if (url) return json<StratfuState>(url);
  try {
    return await json<StratfuState>('/demo/stratfu-womewo.json');
  } catch {
    return json<StratfuState>('/demo/stratfu-womewo.sample.json');
  }
}
export async function subscribe(update: (state: StratfuState) => void): Promise<() => void> {
  if (demo) {
    update(await loadState());
    return () => {};
  }
  let received = false;
  const unlisten = await listen<StratfuState>('stratfu-state', (event) => {
    received = true;
    update(event.payload);
  });
  try {
    const initial = await loadState();
    if (!received) update(initial);
  } catch (error) {
    unlisten();
    throw error;
  }
  return unlisten;
}
export async function selectDungeon(slug: string | null): Promise<StratfuState | undefined> {
  if (!demo) return invoke<StratfuState>('select_dungeon', { slug });
}
export async function refreshCatalog(): Promise<StratfuState | undefined> {
  if (!demo) return invoke<StratfuState>('refresh_dungeon_catalog');
}
