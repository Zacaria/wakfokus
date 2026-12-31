// Rewrites a face_replay timeline for the README GIF: fixture names, played faster.
// Usage: node docs/img/tools/fictional-replay.mjs <replay.json> [speed=2]
import fs from 'node:fs';
const [file, speed = 2] = process.argv.slice(2);
const names = {
  'Le-Caillot': 'Rook',
  "L'Aura": 'Fae-Lin',
  "L'Ombre": 'Nim-Aster',
  'La-Raison': 'Gold-Eye',
  'La-Rune': 'Moss-Kin',
  'La-Sentinelle': 'Ash-Step',
};
let text = fs.readFileSync(file, 'utf8');
for (const [from, to] of Object.entries(names))
  text = text.split(JSON.stringify(from).slice(1, -1)).join(to);
const frames = JSON.parse(text).map((f) => ({ ...f, at_ms: Math.round(f.at_ms / Number(speed)) }));
const seen = new Set(
  frames.flatMap((f) => [
    ...(f.payload.snapshot?.players ?? []).map((p) => p.name),
    ...Object.keys(f.payload.faces ?? {}),
  ]),
);
const unknown = [...seen].filter((n) => !Object.values(names).includes(n));
if (unknown.length) {
  console.error('unmapped player names:', unknown);
  process.exit(1);
}
fs.writeFileSync(file, JSON.stringify(frames));
console.log(frames.length, 'frames,', frames.at(-1).at_ms, 'ms');
