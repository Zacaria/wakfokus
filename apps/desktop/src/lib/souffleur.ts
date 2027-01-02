import type { Alert, AlertKind } from './types';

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
