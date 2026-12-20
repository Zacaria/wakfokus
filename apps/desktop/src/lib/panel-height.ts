export const PANEL_MIN_HEIGHT = 120;

/**
 * Hauteur maximale du panneau Monstres et donjon. Le panneau suit toujours son contenu ;
 * la hauteur réglée par le joueur (poignée, flèches) ne fait que plafonner, sans jamais laisser de vide.
 */
export function panelMaxHeight(screenMax: number, saved: number | null): number {
  if (saved === null || !Number.isFinite(saved)) return screenMax;
  return Math.min(screenMax, Math.max(PANEL_MIN_HEIGHT, saved));
}
