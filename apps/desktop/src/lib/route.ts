import { readable } from 'svelte/store';

export const tabIds = [
  'parametres',
  'kikimeter',
  'souffleur',
  'statistiques',
  'ocr',
  'diagnostic',
  'journal',
] as const;
export type TabId = (typeof tabIds)[number];
export function visibleTabs(method: 'journal' | 'ocr'): readonly TabId[] {
  return method === 'ocr' ? tabIds : tabIds.filter((id) => id !== 'ocr');
}
export type Route = { tab: TabId; combat?: number };

export function parseRoute(hash: string): Route {
  const params = new URLSearchParams(hash.replace(/^#/, ''));
  const value = params.get('onglet');
  const tab: TabId = tabIds.find((id) => id === value) ?? 'parametres';
  const raw = params.get('combat');
  if (raw !== null && /^\d+$/.test(raw)) {
    const combat = Number(raw);
    if (Number.isSafeInteger(combat)) return { tab, combat };
  }
  return { tab };
}

export function formatRoute(route: Route): string {
  const params = new URLSearchParams({ onglet: route.tab });
  if (route.combat !== undefined && Number.isSafeInteger(route.combat) && route.combat >= 0)
    params.set('combat', String(route.combat));
  return `#${params}`;
}

export function readRoute(): Route {
  return parseRoute(typeof window === 'undefined' ? '' : window.location.hash);
}

export function writeRoute(route: Route): void {
  if (typeof window !== 'undefined') window.location.hash = formatRoute(route);
}

export const route = readable<Route>(readRoute(), (set) => {
  if (typeof window === 'undefined') return;
  const sync = () => set(readRoute());
  window.addEventListener('hashchange', sync);
  sync();
  return () => window.removeEventListener('hashchange', sync);
});
