const CELL = 64;
const MAX_SHEETS = 200;
const cache = new Map<string, Promise<string>>();

/** Tint unpremultiplied RGBA pixels in place, leaving alpha unchanged. */
export function tintPixels(data: Uint8ClampedArray, rgb: [number, number, number]): void {
  for (let i = 0; i < data.length; i += 4) {
    data[i] = (data[i] * rgb[0]) / 255;
    data[i + 1] = (data[i + 1] * rgb[1]) / 255;
    data[i + 2] = (data[i + 2] * rgb[2]) / 255;
  }
}

function rgb(hex: string): [number, number, number] {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as [number, number, number];
}

async function compose(
  url: string,
  frames: number,
  hair: string | null,
  skin: string,
): Promise<string> {
  const image = new Image();
  image.src = url;
  await image.decode();
  const width = frames * CELL;
  const output = document.createElement('canvas');
  output.width = width;
  output.height = CELL;
  const out = output.getContext('2d');
  if (!out) throw new Error('Canvas unavailable');
  out.drawImage(image, 0, 0, width, CELL, 0, 0, width, CELL);

  for (const [row, color] of [
    [1, hair],
    [2, skin],
  ] as const) {
    if (color === null) continue;
    const layer = document.createElement('canvas');
    layer.width = width;
    layer.height = CELL;
    const ctx = layer.getContext('2d', { willReadFrequently: true });
    if (!ctx) throw new Error('Canvas unavailable');
    ctx.drawImage(image, 0, row * CELL, width, CELL, 0, 0, width, CELL);
    const pixels = ctx.getImageData(0, 0, width, CELL);
    tintPixels(pixels.data, rgb(color));
    ctx.putImageData(pixels, 0, 0);
    out.drawImage(layer, 0, 0);
  }
  // Data URLs remain valid for heads currently displayed after cache eviction.
  return output.toDataURL('image/png');
}

export function tintedSheet(
  url: string,
  frames: number,
  hair: string | null,
  skin: string,
): Promise<string> {
  const key = JSON.stringify([url, frames, hair, skin]);
  const existing = cache.get(key);
  if (existing) return existing;
  const pending = compose(url, frames, hair, skin);
  cache.set(key, pending);
  if (cache.size > MAX_SHEETS) cache.delete(cache.keys().next().value as string);
  void pending.catch(() => {
    if (cache.get(key) === pending) cache.delete(key);
  });
  return pending;
}
