// Resamples capture.mjs's timestamped frames to 10 fps (holding the last frame 1.5 s) and encodes docs/img/demo.gif.
// Usage: node docs/img/tools/make-gif.mjs <rawdir> [out=docs/img/demo.gif] [speedup=1]
// A slow replay captured with speedup > 1 keeps the GIF smooth when screenshots are slower than 10 fps.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
const [raw, out = 'docs/img/demo.gif', speedup = 1] = process.argv.slice(2);
const dir = path.resolve(raw, 'frames'),
  times = JSON.parse(fs.readFileSync(path.join(dir, 'times.json'))).map((t) => t / Number(speedup));
const seq = fs.mkdtempSync(path.join(path.resolve(raw), 'gif-'));
const pick = (ms) =>
  times.reduce((best, t, i) => (Math.abs(t - ms) < Math.abs(times[best] - ms) ? i : best), 0);
const order = [...Array(Math.floor(times.at(-1) / 100) + 1).keys()]
  .map((k) => pick(k * 100))
  .concat(Array(15).fill(times.length - 1));
order.forEach(
  (i, n) =>
    void fs.symlinkSync(
      path.join(dir, String(i).padStart(4, '0') + '.png'),
      path.join(seq, String(n).padStart(4, '0') + '.png'),
    ),
);
execFileSync(
  'ffmpeg',
  [
    '-loglevel',
    'error',
    '-y',
    '-framerate',
    '10',
    '-i',
    path.join(seq, '%04d.png'),
    '-vf',
    'scale=630:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle',
    '-loop',
    '0',
    out,
  ],
  { stdio: 'inherit' },
);
console.log(out, order.length, 'frames');
