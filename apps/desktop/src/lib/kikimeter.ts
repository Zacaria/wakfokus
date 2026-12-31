import manifest from './kikimeter-heads.json' with { type: 'json' };
import type {
  KikimeterCharacterHistory,
  KikimeterConfig,
  KikimeterEncounterHistory,
  KikimeterFace,
  KikimeterFaceReaction,
  KikimeterMetric,
  KikimeterPlayer,
  KikimeterSnapshot,
} from '$lib/types';

export type KikimeterHistoryMetric = 'damage_dealt' | 'damage_received' | 'healing' | 'shields';

const BREED_SLUGS: Record<number, string> = {
  1: 'feca',
  2: 'osamodas',
  3: 'enutrof',
  4: 'sram',
  5: 'xelor',
  6: 'ecaflip',
  7: 'eniripsa',
  8: 'iop',
  9: 'cra',
  10: 'sadida',
  11: 'sacrieur',
  12: 'pandawa',
  13: 'roublard',
  14: 'zobal',
  15: 'ouginak',
  16: 'steamer',
  18: 'eliotrope',
  19: 'huppermage',
  20: 'bellaphone',
};

export const KIKIMETER_CLASSES = [
  { id: 1, label: 'Féca' },
  { id: 2, label: 'Osamodas' },
  { id: 3, label: 'Enutrof' },
  { id: 4, label: 'Sram' },
  { id: 5, label: 'Xélor' },
  { id: 6, label: 'Ecaflip' },
  { id: 7, label: 'Eniripsa' },
  { id: 8, label: 'Iop' },
  { id: 9, label: 'Crâ' },
  { id: 10, label: 'Sadida' },
  { id: 11, label: 'Sacrieur' },
  { id: 12, label: 'Pandawa' },
  { id: 13, label: 'Roublard' },
  { id: 14, label: 'Zobal' },
  { id: 15, label: 'Ouginak' },
  { id: 16, label: 'Steamer' },
  { id: 18, label: 'Eliotrope' },
  { id: 19, label: 'Huppermage' },
  { id: 20, label: 'Bellaphone' },
] as const;

export const KIKIMETER_METRICS: Array<{
  id: KikimeterMetric;
  label: string;
  color: string;
  icon: string;
}> = [
  {
    id: 'dealt',
    label: 'Dégâts infligés',
    color: 'var(--dealt)',
    icon: '/assets/kikimeter/metrics/DMG_IN_PERCENT.png',
  },
  {
    id: 'received',
    label: 'Dégâts reçus',
    color: 'var(--received)',
    icon: '/assets/kikimeter/metrics/BERSERK_DMG.png',
  },
  {
    id: 'healing',
    label: 'Soins',
    color: 'var(--healing)',
    icon: '/assets/kikimeter/metrics/HP.png',
  },
  {
    id: 'shields',
    label: 'Armure donnée',
    color: 'var(--shields)',
    icon: '/assets/kikimeter/metrics/ARMOR_GIVEN.png',
  },
];

export function newestEncounters(
  encounters: KikimeterEncounterHistory[],
): KikimeterEncounterHistory[] {
  return [...encounters].reverse();
}

function encounterMatchesSnapshot(
  snapshot: KikimeterSnapshot,
  encounter: KikimeterEncounterHistory,
): boolean {
  if (
    snapshot.status !== 'ended' ||
    snapshot.partial !== encounter.partial ||
    snapshot.players.length !== encounter.players.length
  ) {
    return false;
  }
  return snapshot.players.every((player, index) => {
    const archived = encounter.players[index];
    return (
      archived !== undefined &&
      player.name === archived.name &&
      player.breed === archived.breed &&
      player.player_id === archived.player_id &&
      player.damage_dealt === archived.damage_dealt &&
      player.damage_received === archived.damage_received &&
      player.healing === archived.healing &&
      player.shields === archived.shields &&
      player.eliminations === archived.eliminations &&
      player.suffered_kos === archived.suffered_kos
    );
  });
}

export function olderFightCursor(
  cursor: number | null,
  liveSnapshot: KikimeterSnapshot,
  newestFirst: KikimeterEncounterHistory[],
): number | null {
  if (newestFirst.length === 0) return null;
  if (cursor === null) {
    const firstOlder = encounterMatchesSnapshot(liveSnapshot, newestFirst[0]) ? 1 : 0;
    return firstOlder < newestFirst.length ? firstOlder : null;
  }
  return Math.min(cursor + 1, newestFirst.length - 1);
}

export function newerFightCursor(cursor: number | null): number | null {
  if (cursor === null || cursor <= 0) return null;
  return cursor - 1;
}

export function fightHistoryPosition(cursor: number, encounterCount: number): number {
  return Math.max(1, encounterCount - cursor);
}

export function rebaseFightCursor(
  selectedEncounterId: number | null,
  newestFirst: KikimeterEncounterHistory[],
): number | null {
  if (selectedEncounterId === null) return null;
  const index = newestFirst.findIndex((encounter) => encounter.id === selectedEncounterId);
  return index >= 0 ? index : null;
}

export function shouldReturnToLive(
  _previous: KikimeterSnapshot,
  _next: KikimeterSnapshot,
  previousGeneration: number,
  nextGeneration: number,
): boolean {
  return previousGeneration !== nextGeneration;
}

export const KIKIMETER_HISTORY_METRICS: Array<{
  id: keyof Pick<
    KikimeterCharacterHistory,
    'damage_dealt' | 'damage_received' | 'healing' | 'shields' | 'fights' | 'suffered_kos'
  >;
  label: string;
  icon?: string;
  uiIcon?: 'swords' | 'skull';
}> = [
  {
    id: 'damage_dealt',
    label: 'Dégâts infligés',
    icon: '/assets/kikimeter/metrics/DMG_IN_PERCENT.png',
  },
  {
    id: 'damage_received',
    label: 'Dégâts reçus',
    icon: '/assets/kikimeter/metrics/BERSERK_DMG.png',
  },
  { id: 'healing', label: 'Soins', icon: '/assets/kikimeter/metrics/HP.png' },
  { id: 'shields', label: 'Armure donnée', icon: '/assets/kikimeter/metrics/ARMOR_GIVEN.png' },
  { id: 'fights', label: 'Combats complets', uiIcon: 'swords' },
  { id: 'suffered_kos', label: 'KO subis', uiIcon: 'skull' },
];

export const KIKIMETER_COMPARISON_METRICS: Array<{
  id: KikimeterHistoryMetric;
  label: string;
  icon: string;
  color: string;
}> = [
  {
    id: 'damage_dealt',
    label: 'Dégâts infligés',
    icon: '/assets/kikimeter/metrics/DMG_IN_PERCENT.png',
    color: 'var(--dealt)',
  },
  {
    id: 'damage_received',
    label: 'Dégâts reçus',
    icon: '/assets/kikimeter/metrics/BERSERK_DMG.png',
    color: 'var(--received)',
  },
  {
    id: 'healing',
    label: 'Soins',
    icon: '/assets/kikimeter/metrics/HP.png',
    color: 'var(--healing)',
  },
  {
    id: 'shields',
    label: 'Armure donnée',
    icon: '/assets/kikimeter/metrics/ARMOR_GIVEN.png',
    color: 'var(--shields)',
  },
];

export function toggleHistoryMetric(
  selected: KikimeterHistoryMetric[],
  metric: KikimeterHistoryMetric,
): KikimeterHistoryMetric[] {
  if (selected.includes(metric) && selected.length === 1) return selected;
  const next = selected.includes(metric)
    ? selected.filter((candidate) => candidate !== metric)
    : [...selected, metric];
  return KIKIMETER_COMPARISON_METRICS.map((candidate) => candidate.id).filter((candidate) =>
    next.includes(candidate),
  );
}

export function historyMetricValue(
  character: KikimeterCharacterHistory,
  metric: KikimeterHistoryMetric,
  perFight: boolean,
): number {
  const value = character[metric];
  if (!perFight) return value;
  return character.fights > 0 ? value / character.fights : 0;
}

export function rankHistoryCharacters(
  characters: KikimeterCharacterHistory[],
  metric: KikimeterHistoryMetric,
  perFight: boolean,
): KikimeterCharacterHistory[] {
  return [...characters].sort((left, right) => {
    const difference =
      historyMetricValue(right, metric, perFight) - historyMetricValue(left, metric, perFight);
    return difference || left.name.localeCompare(right.name);
  });
}

export function toggleHistorySelection(selected: string[], name: string, maximum = 6): string[] {
  if (selected.includes(name)) {
    return selected.filter((candidate) => candidate !== name);
  }
  return selected.length < maximum ? [...selected, name] : selected;
}

export function metricValue(player: KikimeterPlayer, metric: KikimeterMetric): number {
  switch (metric) {
    case 'received':
      return player.damage_received;
    case 'healing':
      return player.healing;
    case 'shields':
      return player.shields;
    default:
      return player.damage_dealt;
  }
}

export function maximumMetricValues(players: KikimeterPlayer[]): Record<KikimeterMetric, number> {
  return {
    dealt: Math.max(0, ...players.map((player) => metricValue(player, 'dealt'))),
    received: Math.max(0, ...players.map((player) => metricValue(player, 'received'))),
    healing: Math.max(0, ...players.map((player) => metricValue(player, 'healing'))),
    shields: Math.max(0, ...players.map((player) => metricValue(player, 'shields'))),
  };
}

export function rankPlayers(
  players: KikimeterPlayer[],
  metric: KikimeterMetric,
): KikimeterPlayer[] {
  return [...players].sort((left, right) => {
    const metricDifference = metricValue(right, metric) - metricValue(left, metric);
    return metricDifference || left.name.localeCompare(right.name);
  });
}

export function percentOfMax(value: number, maximum: number): number {
  if (maximum <= 0 || value <= 0) return 0;
  return Math.min(100, (value / maximum) * 100);
}

export function keyboardNudge(key: string, shifted: boolean): { x: number; y: number } | null {
  const distance = shifted ? 24 : 8;
  switch (key) {
    case 'ArrowLeft':
      return { x: -distance, y: 0 };
    case 'ArrowRight':
      return { x: distance, y: 0 };
    case 'ArrowUp':
      return { x: 0, y: -distance };
    case 'ArrowDown':
      return { x: 0, y: distance };
    default:
      return null;
  }
}

export function classAsset(breed?: number | null): string | null {
  if (!breed) return null;
  const slug = BREED_SLUGS[breed];
  return slug ? `/assets/kikimeter/classes/${slug}.png` : null;
}

/** How long a brief reaction plays before the head returns to its durable state. */
export const FACE_REACTION_MS = 2000;

export interface PlayingReaction {
  seq: number;
  reaction: KikimeterFaceReaction | null;
  until: number;
}

/**
 * Starts the reactions whose sequence changed since the previous payload.
 * On the first payload (`known` is null) nothing plays: those events are past.
 */
export function trackFaceReactions(
  known: Record<string, PlayingReaction> | null,
  faces: Record<string, KikimeterFace> | undefined,
  now: number,
): Record<string, PlayingReaction> {
  const next: Record<string, PlayingReaction> = {};
  for (const [name, face] of Object.entries(faces ?? {})) {
    const previous = known?.[name];
    if (previous && previous.seq === face.reaction_seq) {
      next[name] = previous;
    } else {
      const fresh = known !== null && face.reaction_seq > (previous?.seq ?? 0);
      next[name] = {
        seq: face.reaction_seq,
        reaction: face.reaction ?? null,
        until: fresh && face.reaction ? now + FACE_REACTION_MS : 0,
      };
    }
  }
  return next;
}

export type HeadSex = 'male' | 'female';
export type HeadExpression = KikimeterFaceReaction | 'rest' | 'ko_idle' | 'berserk_idle';
type HeadSpec = {
  slug: string;
  default_sex: HeadSex;
  hair: string | null;
  skin: string;
  frames: Record<HeadSex, Record<HeadExpression, number>>;
};
export const HEAD_MANIFEST = manifest as unknown as Record<number, HeadSpec>;
export function resolveAppearance(
  breed: number | null | undefined,
  character?: Pick<KikimeterCharacterHistory, 'sex' | 'hair_color' | 'skin_color'> | null,
) {
  const spec = breed ? HEAD_MANIFEST[breed] : undefined;
  if (!spec) return null;
  return {
    sex: character?.sex ?? spec.default_sex,
    hair: character?.hair_color ?? spec.hair,
    skin: character?.skin_color ?? spec.skin,
  };
}
export function headSheet(
  breed: number | null | undefined,
  sex: HeadSex,
  expression: HeadExpression,
): string | null {
  const spec = breed ? HEAD_MANIFEST[breed] : undefined;
  return spec
    ? `/assets/kikimeter/heads/${spec.slug}/${sex === 'male' ? 'm' : 'f'}/${expression}.webp`
    : null;
}
export function headFrames(
  breed: number | null | undefined,
  sex: HeadSex,
  expression: HeadExpression,
): number {
  return (breed && HEAD_MANIFEST[breed]?.frames[sex][expression]) || 1;
}
export function headExpression(
  face: KikimeterFace | undefined,
  playing: PlayingReaction | undefined,
  now: number,
  viewingHistory = false,
): HeadExpression {
  if (viewingHistory) return 'rest';
  if (playing?.reaction && playing.until > now) return playing.reaction;
  if (face?.knocked_out) return 'ko_idle';
  if (face?.berserk) return 'berserk_idle';
  return 'rest';
}

export function normalizeKikimeterConfig(
  config: Pick<KikimeterConfig, 'opacity' | 'scale' | 'click_through' | 'selected_metric'>,
): Pick<KikimeterConfig, 'opacity' | 'scale' | 'click_through' | 'selected_metric'> {
  return {
    opacity: Math.max(0, Math.min(100, config.opacity)),
    scale: Math.max(60, Math.min(140, config.scale)),
    click_through: config.click_through,
    selected_metric: config.selected_metric,
  };
}

export async function applyAuthoritativeMutation<T>(
  mutation: () => Promise<T>,
  reload: () => Promise<T>,
): Promise<{ value: T | null; error: string | null }> {
  try {
    return { value: await mutation(), error: null };
  } catch (mutationError) {
    try {
      return { value: await reload(), error: String(mutationError) };
    } catch (reloadError) {
      return {
        value: null,
        error: `${String(mutationError)}; failed to reload current state: ${String(reloadError)}`,
      };
    }
  }
}
/**
 * Returns the stored value only when it differs from the last one seen, so a
 * fresh snapshot carrying an unchanged setting leaves a slider being dragged alone.
 */
export function storedValueChanges<T>(): (stored: T | undefined) => T | undefined {
  let last: T | undefined;
  return (stored) => {
    if (stored === undefined || stored === last) return undefined;
    last = stored;
    return stored;
  };
}
