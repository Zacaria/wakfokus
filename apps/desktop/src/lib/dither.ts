const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

export function bayerCells(level: number): boolean[] {
  return BAYER.map((value) => value < level);
}

export function ditherUrl(color: string, level: number, cell = 2): string {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 4 * cell;
  const context = canvas.getContext('2d');
  if (!context) throw new Error('Canvas 2D context unavailable');
  context.fillStyle = color;
  bayerCells(level).forEach((filled, i) => {
    if (filled) context.fillRect((i % 4) * cell, Math.floor(i / 4) * cell, cell, cell);
  });
  return `url(${canvas.toDataURL()})`;
}

export function installDither(root: HTMLElement = document.documentElement): void {
  const computed = getComputedStyle(root);
  for (const name of ['dealt', 'received', 'healing', 'shields', 'turn', 'accent', 'stasis']) {
    // `--accent` is a shadcn HSL triple in the app; the brand turquoise lives in `--wakfu-accent`.
    const color = computed.getPropertyValue(name === 'accent' ? '--wakfu-accent' : `--${name}`).trim();
    if (!color) continue;
    [4, 8, 12].forEach((level, i) => root.style.setProperty(`--dz-${name}-${i + 1}`, ditherUrl(color, level)));
  }
}
