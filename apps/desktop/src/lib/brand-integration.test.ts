import assert from "node:assert/strict";
import { existsSync, readFileSync, statSync } from "node:fs";
import test from "node:test";

const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");
const indexSource = readFileSync(new URL("../../index.html", import.meta.url), "utf8");
const tauriConfig = JSON.parse(
  readFileSync(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);

const expectedBundleIcons = [
  "icons/32x32.png",
  "icons/128x128.png",
  "icons/128x128@2x.png",
  "icons/icon.icns",
  "icons/icon.ico",
];

function pngDimensions(url: URL) {
  const image = readFileSync(url);
  assert.equal(image.toString("ascii", 1, 4), "PNG", `${url.pathname} must be a PNG`);
  return {
    width: image.readUInt32BE(16),
    height: image.readUInt32BE(20),
  };
}

test("main window header presents the definitive WakFocus mark", () => {
  assert.match(appSource, /src="\/assets\/brand\/wakfocus-mark\.png"/);
  assert.match(appSource, /alt=""/);
  assert.match(appSource, /aria-hidden="true"/);
});

test("web shell uses the WakFocus mark as its favicon", () => {
  assert.match(
    indexSource,
    /<link rel="icon" type="image\/png" href="\/assets\/brand\/wakfocus-mark\.png" \/>/,
  );
});

test("desktop bundle declares the generated platform icon set", () => {
  assert.deepEqual(tauriConfig.tauri.bundle.icon, expectedBundleIcons);

  for (const relativePath of expectedBundleIcons) {
    const url = new URL(`../../src-tauri/${relativePath}`, import.meta.url);
    assert.ok(existsSync(url), `${relativePath} must exist`);
    assert.ok(statSync(url).size > 0, `${relativePath} must not be empty`);
  }

  assert.deepEqual(
    pngDimensions(new URL("../../src-tauri/icons/32x32.png", import.meta.url)),
    { width: 32, height: 32 },
  );
  assert.deepEqual(
    pngDimensions(new URL("../../src-tauri/icons/128x128@2x.png", import.meta.url)),
    { width: 256, height: 256 },
  );

  const legacyIcon = pngDimensions(
    new URL("../../src-tauri/icons/icon.png", import.meta.url),
  );
  assert.ok(legacyIcon.width >= 512 && legacyIcon.height >= 512);
});
