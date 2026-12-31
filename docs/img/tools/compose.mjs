// README visuals: hero banner + framed feature shots from the raw captures of capture.mjs.
// Usage: PW_MODULE=<playwright index.mjs> node docs/img/tools/compose.mjs <rawdir> [outdir=docs/img]
// Fonts are the app's own (apps/desktop/node_modules/@fontsource-variable); nothing is fetched.
import fs from 'node:fs';
import path from 'node:path';
const [raw, OUT = 'docs/img'] = process.argv.slice(2);
if (!raw) {
  console.error('Usage: node docs/img/tools/compose.mjs <rawdir> [outdir]');
  process.exit(2);
}
const pw = (await import(process.env.PW_MODULE ?? 'playwright')).default;
const BG = '#0b0e16',
  INK = '#eef4fc',
  DOT = [53, 227, 195]; // --win, --foreground, --dealt
const fontDir = 'apps/desktop/node_modules/@fontsource-variable';
const woff = (f) =>
  'data:font/woff2;base64,' + fs.readFileSync(path.join(fontDir, f)).toString('base64');
const fonts = `@font-face{font-family:Brico;font-weight:200 800;src:url(${woff('bricolage-grotesque/files/bricolage-grotesque-latin-wght-normal.woff2')})}
@font-face{font-family:Inst;font-weight:400 700;src:url(${woff('instrument-sans/files/instrument-sans-latin-wght-normal.woff2')})}`;
const img = (f) => 'data:image/png;base64,' + fs.readFileSync(path.join(raw, f)).toString('base64');
// Ordered (Bayer 8x8) dither glows in the accent colour; body data-glows = [[x, y, radius, strength], ...] in 0..1 units.
const dither = `<canvas id="d"></canvas><script>
const c=document.getElementById('d'),W=innerWidth,H=innerHeight,s=3;c.width=W/s;c.height=H/s;c.style.cssText='position:absolute;inset:0;width:100%;height:100%;image-rendering:pixelated;z-index:0';
const x=c.getContext('2d'),im=x.createImageData(c.width,c.height),B=[0,32,8,40,2,34,10,42,48,16,56,24,50,18,58,26,12,44,4,36,14,46,6,38,60,28,52,20,62,30,54,22,3,35,11,43,1,33,9,41,51,19,59,27,49,17,57,25,15,47,7,39,13,45,5,37,63,31,55,23,61,29,53,21];
const G=JSON.parse(document.body.dataset.glows);
for(let j=0;j<c.height;j++)for(let i=0;i<c.width;i++){let v=0;for(const g of G){const dx=(i/c.width-g[0])/g[2],dy=(j/c.height-g[1])/(g[2]*W/H);v+=g[3]*Math.exp(-(dx*dx+dy*dy))}
const on=v*64>B[(j%8)*8+i%8],k=(j*c.width+i)*4;im.data[k]=${DOT[0]};im.data[k+1]=${DOT[1]};im.data[k+2]=${DOT[2]};im.data[k+3]=on?Math.min(70,22+v*34):0}
x.putImageData(im,0,0);</script>`;
const base = `${fonts}*{box-sizing:border-box}html,body{margin:0}body{width:100vw;height:100vh;overflow:hidden;position:relative;background:${BG};color:${INK};font-family:Inst,sans-serif}
.card{position:absolute;border-radius:12px;overflow:hidden;border:1px solid rgba(255,255,255,.16);box-shadow:0 40px 90px -20px rgba(0,0,0,.85);z-index:2;background:${BG}}
.card img{display:block;width:100%}.over{z-index:3;border-color:rgba(53,227,195,.45)}
.fade{-webkit-mask-image:linear-gradient(#000 72%,transparent 99%);mask-image:linear-gradient(#000 72%,transparent 99%)}
.copy{position:absolute;left:96px;top:170px;width:560px;z-index:4}.eyebrow{font:700 14px/1 Inst;letter-spacing:.22em;text-transform:uppercase;color:#35e3c3}
h1{font:700 92px/1 Brico;letter-spacing:-.035em;margin:22px 0 26px}.tag{font:600 36px/1.15 Brico;margin:0 0 18px}.sub{font:400 21px/1.5 Inst;margin:0;opacity:.72;max-width:470px}`;
const page = (body, glows) =>
  `<!doctype html><html><head><meta charset="utf-8"><style>${base}</style></head><body data-glows='${JSON.stringify(glows)}'>${dither}${body}</body></html>`;
// The app draws its own title bar, so captures are framed as-is (no fake window chrome).
const card = (file, style, cls = '', crop) =>
  crop
    ? `<div class="card ${cls}" style="${style}"><div style="width:100%;aspect-ratio:${crop.w}/${crop.h};background:url(${img(file)}) no-repeat;background-size:${(100 * crop.W) / crop.w}% auto;background-position:${(100 * crop.x) / (crop.W - crop.w)}% ${(100 * crop.y) / (crop.H - crop.h)}%"></div></div>`
    : `<div class="card ${cls}" style="${style}"><img src="${img(file)}"></div>`;
// Turn notification without its transparent margin (raw 840x440, content at 32,268 to 808,408).
const notice = (style) =>
  card('notify-turn.png', style, 'over', { x: 24, y: 260, w: 792, h: 156, W: 840, H: 440 });
const shots = {
  hero: {
    w: 1600,
    h: 900,
    glows: [
      [0.8, 0.25, 0.38, 0.9],
      [0.1, 1, 0.3, 0.6],
    ],
    html: `
    <div class="copy"><div class="eyebrow">Wakfu companion · macOS &amp; Windows</div><h1>WakFocus</h1><p class="tag">Never miss your turn again.</p><p class="sub">It tells you which character has to play, brings that Wakfu window forward, and keeps a live fight meter beside the game.</p></div>
    ${card('main-dark-parametres.png', 'left:700px;top:120px;width:960px;transform:perspective(2600px) rotateY(-8deg) rotateX(2deg);transform-origin:left center', 'fade')}
    ${notice('left:640px;top:70px;width:430px')}
    ${card('kikimeter-demo.png', 'left:1180px;top:470px;width:380px')}`,
  },
  'feature-turn': {
    w: 1600,
    h: 900,
    glows: [
      [0.85, 0.2, 0.4, 1],
      [0.1, 0.85, 0.35, 0.8],
    ],
    html: `
    ${card('main-dark-parametres.png', 'left:150px;top:90px;width:1120px', 'fade')}
    ${notice('left:980px;top:60px;width:520px')}`,
  },
  'feature-kikimeter': {
    w: 1600,
    h: 900,
    glows: [
      [0.75, 0.3, 0.4, 1],
      [0.1, 0.85, 0.35, 0.8],
    ],
    html: `
    ${card('main-dark-kikimeter.png', 'left:110px;top:90px;width:1000px', 'fade')}
    ${card('kikimeter-demo.png', 'left:930px;top:150px;width:560px', 'over')}`,
  },
  'feature-statistics': {
    w: 1600,
    h: 900,
    glows: [
      [0.85, 0.2, 0.4, 1],
      [0.1, 0.8, 0.35, 0.8],
    ],
    html: card('main-dark-statistiques.png', 'left:150px;top:70px;width:1300px', 'fade'),
  },
  'feature-setup': {
    w: 1600,
    h: 900,
    glows: [
      [0.2, 0.2, 0.4, 1],
      [0.9, 0.85, 0.35, 0.8],
    ],
    html: card('main-dark-setup.png', 'left:150px;top:0;width:1300px', ''),
  },
  'feature-diagnostic': {
    w: 1600,
    h: 900,
    glows: [
      [0.2, 0.2, 0.4, 1],
      [0.9, 0.85, 0.35, 0.8],
    ],
    html: card('main-dark-diagnostic.png', 'left:150px;top:70px;width:1300px', 'fade'),
  },
};
const b = await pw.chromium.launch({
  executablePath: process.env.CHROMIUM ?? '/usr/bin/chromium',
  args: ['--no-sandbox'],
});
fs.mkdirSync(OUT, { recursive: true });
for (const [name, s] of Object.entries(shots)) {
  const p = await b.newPage({ viewport: { width: s.w, height: s.h }, deviceScaleFactor: 1.25 });
  p.on('request', (r) => {
    if (/^https?:/.test(r.url())) console.error('external request', r.url());
  });
  await p.setContent(page(s.html, s.glows), { waitUntil: 'load' });
  await p.evaluate(() => document.fonts.ready);
  await p.screenshot({ path: path.join(OUT, name + '.png') });
  console.log(name);
}
await b.close();
