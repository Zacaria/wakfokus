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

export function unspoken(lastId: number, alerts: Alert[]): Alert[] {
  return alerts.filter((alert) => alert.id > lastId).sort((a, b) => a.id - b.id);
}
