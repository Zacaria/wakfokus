import type { KikimeterConfig, KikimeterMetric, KikimeterPlayer } from "$lib/types";

const BREED_SLUGS: Record<number, string> = {
  1: "feca",
  2: "osamodas",
  3: "enutrof",
  4: "sram",
  5: "xelor",
  6: "ecaflip",
  7: "eniripsa",
  8: "iop",
  9: "cra",
  10: "sadida",
  11: "sacrieur",
  12: "pandawa",
  13: "roublard",
  14: "zobal",
  15: "steamer",
  16: "eliotrope",
  17: "huppermage",
  18: "ouginak",
};

export const KIKIMETER_METRICS: Array<{
  id: KikimeterMetric;
  label: string;
  color: string;
  icon: string;
}> = [
  { id: "dealt", label: "Damage dealt", color: "#c9254b", icon: "/assets/kikimeter/metrics/DMG_IN_PERCENT.png" },
  { id: "received", label: "Damage received", color: "#e34b3d", icon: "/assets/kikimeter/metrics/BERSERK_DMG.png" },
  { id: "healing", label: "Healing", color: "#45afc1", icon: "/assets/kikimeter/metrics/HP.png" },
  { id: "shields", label: "Shields", color: "#43b36b", icon: "/assets/kikimeter/metrics/ARMOR_GIVEN.png" },
];

export function metricValue(player: KikimeterPlayer, metric: KikimeterMetric): number {
  switch (metric) {
    case "received":
      return player.damage_received;
    case "healing":
      return player.healing;
    case "shields":
      return player.shields;
    default:
      return player.damage_dealt;
  }
}

export function rankPlayers(players: KikimeterPlayer[], metric: KikimeterMetric): KikimeterPlayer[] {
  return [...players].sort((left, right) => {
    const metricDifference = metricValue(right, metric) - metricValue(left, metric);
    return metricDifference || left.name.localeCompare(right.name);
  });
}

export function percentOfMax(value: number, maximum: number): number {
  if (maximum <= 0 || value <= 0) return 0;
  return Math.round(Math.min(100, (value / maximum) * 100));
}

export function keyboardNudge(key: string, shifted: boolean): { x: number; y: number } | null {
  const distance = shifted ? 24 : 8;
  switch (key) {
    case "ArrowLeft":
      return { x: -distance, y: 0 };
    case "ArrowRight":
      return { x: distance, y: 0 };
    case "ArrowUp":
      return { x: 0, y: -distance };
    case "ArrowDown":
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

export function normalizeKikimeterConfig(
  config: Pick<KikimeterConfig, "opacity" | "scale" | "click_through" | "selected_metric">,
): Pick<KikimeterConfig, "opacity" | "scale" | "click_through" | "selected_metric"> {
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
