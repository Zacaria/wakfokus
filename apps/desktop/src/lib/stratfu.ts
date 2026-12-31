export type Curve = 'salles' | 'duo' | 'ub';
const hpMultipliers: Record<Curve, number[]> = {
  salles: [70, 100, 140, 210, 310, 440, 600, 660, 880, 1100],
  duo: [70, 100, 160, 240, 400, 550, 800, 900, 1150, 1400],
  ub: [70, 100, 160, 240, 360, 520, 740, 800, 1000, 1300],
};
const damageMultipliers: Record<Curve, number[]> = {
  salles: [60, 100, 130, 190, 200, 210, 230, 240, 250, 260],
  duo: [60, 100, 140, 200, 210, 220, 240, 250, 260, 270],
  ub: [70, 100, 130, 190, 200, 210, 230, 240, 260, 280],
};
const index = (stasis: number) => Math.min(10, Math.max(1, Math.round(stasis) || 3)) - 1;
export const scaleLevel = (values: number[], level: number, min: number) =>
  (values[0] || 0) + (values[1] || 0) * (level - min);
export const resistancePercent = (score: number, uncapped = false) =>
  Math.min(uncapped ? 99 : 90, Math.floor(100 * (1 - 0.8 ** (score / 100))));
export const hpAtLevel = (
  hp: number[],
  level: number,
  min: number,
  stasis = 3,
  curve: Curve = 'salles',
) => Math.round((scaleLevel(hp, level, min) * hpMultipliers[curve][index(stasis)]) / 100);
export const damageAtLevel = (
  damage: { base: number; slope: number },
  level: number,
  mastery: number,
  stasis = 3,
  curve: Curve = 'salles',
) =>
  Math.round(
    ((damage.base + damage.slope * level) *
      (1 + mastery / 100) *
      damageMultipliers[curve][index(stasis)]) /
      100,
  );
export function stripMarkup(value: string | null | undefined): string {
  return (value || '')
    .replace(/\[\[[^\]|]*\|([^\]]+)\]\]/g, '$1')
    .replace(/\[#[^\s\]]+\s+([^\]]+)\]/g, '$1')
    .replace(/<[^>]*>/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}
const effectElements: Record<string, string> = { '1': 'Feu', '2': 'Eau', '3': 'Terre', '4': 'Air' };
const effectWords: Record<string, string> = {
  caster: 'lanceur',
  enemy: 'ennemis',
  fighter: 'cible',
  deposit: 'gisement',
};
/** Spell effects as a player reads them: no internal ids, no line repeating the damage already shown. */
export function spellEffects(effects: string[]): string[] {
  const lines: string[] = [];
  for (const raw of effects) {
    if (/^(?:↳\s*)?(?:\[enemy\]\s*)?Dommage\b/.test(raw)) continue;
    if (/^Soin\b.*\(Vol de vie\)/.test(raw)) {
      if (!lines.includes('Vol de vie')) lines.push('Vol de vie');
      continue;
    }
    const text = stripMarkup(
      raw
        .replace(/\[#charac [^\]]*\]/g, '')
        .replace(/\[st:\d+\|([^\]]+)\]/g, '$1')
        .replace(/\[el(\d)\]/g, (_, n: string) => effectElements[n] || '')
        .replace(/\[(\w+)\]/g, (_, word: string) => effectWords[word] || ''),
    )
      .replace(/\s*:\)/g, ')')
      .replace(/\s*:$/, ' :')
      .replace(/\(\s*\)/g, '')
      .replace(/\s+/g, ' ')
      .trim();
    if (text && !/^[↳:\s]*$/.test(text) && lines[lines.length - 1] !== text) lines.push(text);
  }
  return lines;
}
export const stasisBonus = (stasis: number) =>
  stasis >= 10 ? 3 : stasis >= 9 ? 2 : stasis >= 5 ? 1 : 0;
export const rangeLabel = (range: number[]) =>
  range[0] === range[1] ? String(range[0] ?? 0) : `${range[0] ?? 0}–${range[1] ?? 0}`;
/** Decor and summoned objects (balises, cadrans): nothing to read in a fight beyond their name. */
export const isInert = (monster: Monster) =>
  !monster.spells.length &&
  !monster.pa &&
  !monster.pm &&
  Object.values(monster.resistances).every(([base, slope]) => !base && !slope);
export function spellsByDanger(monster: Monster, level: number, stasis: number, curve: Curve) {
  return monster.spells
    .map((spell) => {
      const hits = spell.damage.map((damage) => {
        const key = elementKeys[damage.element] || '';
        const mastery = key
          ? monster.mastery[key] || 0
          : Math.max(0, ...Object.values(monster.mastery));
        return {
          element: damage.element,
          key,
          value: damageAtLevel(damage, level, mastery, stasis, curve),
        };
      });
      return {
        spell,
        hits,
        danger: hits.reduce((sum, hit) => sum + hit.value, 0),
        effects: spellEffects(spell.effects),
      };
    })
    .sort((a, b) => b.danger - a.danger);
}
export function findDungeon<T extends { slug: string }>(
  dungeons: T[],
  slug: string | null,
): T | undefined {
  return dungeons.find((d) => d.slug === slug);
}
/** Image sources for a monster, best first: Ankama's encyclopedia, Stratfu, then the bundled strategy portrait. */
export function monsterImages(
  image: number | null | undefined,
  bundled: string | null | undefined,
): string[] {
  const urls =
    typeof image === 'number' && Number.isSafeInteger(image) && image > 0
      ? [
          `https://static.ankama.com/wakfu/portal/game/monster/200/${image}.png`,
          `https://stratfu.fr/data/monsters/${image}.png`,
        ]
      : [];
  return bundled ? [...urls, bundled] : urls;
}
export function imagePath(path: string | null | undefined): string {
  if (
    !path ||
    !/^\/(?!\/)[a-zA-Z0-9_./-]+\.(?:png|webp|jpg|jpeg)$/i.test(path) ||
    path.includes('..')
  )
    return '';
  return '/data/stratfu/img' + path.replace(/\.[^.]+$/, '.webp');
}
export type Detail = {
  title?: string;
  label?: string;
  text?: string;
  warning?: string;
  icon?: string;
  image?: string;
  choices?: Detail[];
  id?: string;
};
export type StrategyMonster = Detail & {
  id: number;
  name: string;
  portrait: string;
  elements: number[];
  phases?: Detail[];
  customSections?: Detail[];
  items?: Detail[];
};
export type Dungeon = {
  slug: string;
  name: string;
  icon: string;
  bossName: string;
  mechanic?: Detail & { items?: Detail[] };
  monsters: StrategyMonster[];
};
export type Catalog = { generatedAt: string; dungeons: Dungeon[] };
export type StratfuState = {
  dungeonSlug: string | null;
  manual: boolean;
  monsters: { breed: number; name: string; level: number | null }[];
  monsterData: {
    generatedAt: string;
    fetchedAt: string | null;
    checkedAt: string | null;
    status: 'updated' | 'unchanged' | 'kept' | 'seed';
    message: string;
  };
  catalog: {
    version: string;
    generatedAt: string;
    fetchedAt: string | null;
    checkedAt: string | null;
    status: 'updated' | 'unchanged' | 'kept' | 'seed';
    message: string;
  };
};
export type Monster = {
  name: string;
  level: number[];
  hp: number[];
  armor: number;
  pa: number;
  pm: number;
  mastery: Record<string, number>;
  resistances: Record<string, number[]>;
  spells: {
    name: string;
    pa: number;
    range: number[];
    damage: { element: string; base: number; slope: number }[];
    effects: string[];
  }[];
  image?: number | null;
};
export const emptyState: StratfuState = {
  dungeonSlug: null,
  manual: false,
  monsters: [],
  monsterData: { generatedAt: '', fetchedAt: null, checkedAt: null, status: 'seed', message: '' },
  catalog: {
    version: '',
    generatedAt: '',
    fetchedAt: '',
    checkedAt: '',
    status: 'seed',
    message: '',
  },
};
export const elements: Record<number, string> = { 1: 'Feu', 2: 'Eau', 3: 'Terre', 4: 'Air' };
export const elementKeys: Record<string, string> = {
  Feu: 'fire',
  Eau: 'water',
  Terre: 'earth',
  Air: 'air',
};
export const dateFr = (value: string) => {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? 'date inconnue' : date.toLocaleDateString('fr-FR');
};
export const timeFr = (value: string | null) => {
  if (!value) return '—';
  const date = new Date(value);
  return Number.isNaN(date.getTime())
    ? '—'
    : date.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
};
