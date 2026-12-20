import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (file: string) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const app = read("App.svelte");
const stratfu = read("KikimeterStratfu.svelte");
const main = read("main.ts");
const css = read("app.css");

test("title bar dither stops before the window buttons, which react on hover", () => {
  const inset = /\.titlebar::before \{[^}]*inset:0 (\d+)px 0/.exec(app);
  assert.ok(inset, "the dither has a right inset");
  // Buttons: 8 px right padding + 2 × 28 px + 4 px gap = 68 px; at least 16 px of air before them.
  assert.ok(Number(inset[1]) >= 68 + 16, `dither right inset ${inset?.[1]} px leaves no room before the buttons`);
  assert.match(app, /class="titlebar [^"]*\bpr-2\b/);
  assert.match(app, /\.title-btn:hover[^{]*\{[^}]*background:/);
  assert.match(app, /\.title-close:hover[^{]*\{[^}]*background:#e5484d/);
  assert.equal((app.match(/class="title-btn[^"]*h-7 w-7/g) ?? []).length, 2);
});

test("the main desktop window paints nothing outside its rounded shell", () => {
  assert.match(main, /'__TAURI_IPC__' in window[\s\S]*?classList\.add\('app-window'\)/);
  assert.match(css, /body\.app-window,\s*html\.app-window \{\s*background-color: transparent;/);
});

test("Kikimeter keeps air under the character and a discreet Stasis menu", () => {
  assert.match(stratfu, /\.panel-shell \{ margin-top:8px; \}/);
  const rule = /\.tabs \.difficulty \{([^}]*)\}/.exec(stratfu)?.[1] ?? "";
  assert.match(rule, /border:0;/);
  assert.match(rule, /background:transparent;/);
  assert.match(stratfu, /\.tabs \.difficulty:hover[^{]*\{[^}]*background:/);
});

test("every Profils and Diagnostic setting carries a help sentence", () => {
  const profils = app.slice(app.indexOf('value="profils"\n'), app.indexOf('value="diagnostic"\n'));
  const diagnostic = app.slice(app.indexOf('value="diagnostic"\n'), app.indexOf('value="journal"'));
  for (const section of [profils, diagnostic]) {
    for (const row of section.match(/<label class="setting-row">[\s\S]*?<\/label>/g) ?? []) {
      assert.match(row, /<small>[^<]{20,}<\/small>/, `setting without help: ${row.slice(0, 90)}`);
    }
  }
  for (const id of ["scan-interval", "name-interval", "name-confirmations"]) {
    const field = profils.slice(profils.indexOf(`for="${id}"`));
    assert.match(field, /^[\s\S]*?\/>\s*<p class="[^"]*text-muted-foreground[^"]*">[^<]{30,}<\/p>/, `${id} has no help`);
  }
  assert.doesNotMatch(profils, /Comment c'est calculé/, "help is visible, not folded");
});
