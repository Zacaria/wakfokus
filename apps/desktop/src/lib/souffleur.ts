import type { Alert, AlertKind, SouffleurSession } from './types';

export const emptySession: SouffleurSession = {
  xp_per_hour: null,
  fights: 0,
  kamas: 0,
  loot: [],
  xp: [],
  hunts: [],
};
export const demoSession: SouffleurSession = {
  xp_per_hour: 124800,
  fights: 18,
  kamas: 4380,
  loot: [
    { name: 'Plume étoilée', amount: 12 },
    { name: 'Anneau de brume', amount: 1 },
  ],
  xp: [
    { name: 'Nim-Aster', amount: 73400, breed: 8 },
    { name: 'Fae-Lin', amount: 51400, breed: 7 },
  ],
  hunts: [
    { name: 'Plume étoilée', ago: 0, tracked: 18 },
    { name: 'Anneau de brume', ago: 6, tracked: 18 },
    { name: 'Gemme solaire', ago: null, tracked: 18 },
  ],
};

export const ALERTS: {
  kind: AlertKind;
  name: string;
  state: 'Prête' | 'Tombée';
  colour: string;
}[] = [
  { kind: 'pointe_affutee', name: 'Pointe affûtée', state: 'Prête', colour: 'var(--dealt)' },
  {
    kind: 'resistance_champetre',
    name: 'Résistance Champêtre',
    state: 'Tombée',
    colour: 'var(--warn)',
  },
  { kind: 'balise_affutee', name: 'Balise affûtée', state: 'Tombée', colour: 'var(--warn)' },
  {
    kind: 'puissance_draconique',
    name: 'Puissance draconique',
    state: 'Tombée',
    colour: 'var(--stasis)',
  },
];

export function huntValue(ago: number | null): string {
  return ago === null
    ? 'pas encore'
    : ago === 0
      ? 'ce combat'
      : `il y a ${ago.toLocaleString('fr-FR')}`;
}

export function spokenText(kind: AlertKind): string {
  const alert = ALERTS.find((entry) => entry.kind === kind);
  if (!alert) throw new Error(`Alerte inconnue : ${kind}`);
  return `${alert.name} ${alert.state.toLocaleLowerCase('fr-FR')}`;
}

// Naming only the language can leave an English voice reading French, so pick one. Thomas, Audrey
// (macOS) and Hortense (Windows) come before the other French voices, some of which sound robotic.
export function frenchVoice<V extends { name: string; lang: string }>(voices: V[]): V | null {
  const french = voices.filter((voice) => /^fr[-_]FR/i.test(voice.lang));
  return french.find((voice) => /thomas|audrey|hortense/i.test(voice.name)) ?? french[0] ?? null;
}

export function unspoken(spoken: Set<number>, alerts: Alert[]): Alert[] {
  return alerts.filter((alert) => !spoken.has(alert.id)).sort((a, b) => a.id - b.id);
}
