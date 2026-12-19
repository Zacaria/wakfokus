import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { storedValueChanges } from "./kikimeter.ts";

const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");

test("a combat snapshot does not pull a slider back while it is dragged", () => {
  const opacityChange = storedValueChanges<number>();
  let slider = 42;

  const firstSnapshot = opacityChange(42);
  if (firstSnapshot !== undefined) slider = firstSnapshot;
  assert.equal(slider, 42);

  slider = 80; // the user drags the thumb
  for (const stored of [42, 42, 42]) {
    // fight snapshots keep arriving with the stored value unchanged
    const next = opacityChange(stored);
    if (next !== undefined) slider = next;
  }
  assert.equal(slider, 80);

  const saved = opacityChange(80); // backend confirms the new value
  if (saved !== undefined) slider = saved;
  assert.equal(slider, 80);

  const external = opacityChange(30); // value changed elsewhere
  if (external !== undefined) slider = external;
  assert.equal(slider, 30);
});

test("the opacity and size sliders follow stored changes only", () => {
  assert.doesNotMatch(appSource, /kikimeterOpacity = \$kikimeter\.config\.opacity/);
  assert.doesNotMatch(appSource, /kikimeterScale = \$kikimeter\.config\.scale/);
  assert.match(appSource, /opacityChange\(\$kikimeter\?\.config\?\.opacity\)/);
  assert.match(appSource, /scaleChange\(\$kikimeter\?\.config\?\.scale\)/);
});
