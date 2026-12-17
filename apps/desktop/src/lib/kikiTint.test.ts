import assert from "node:assert/strict";
import test from "node:test";
import { tintPixels } from "./kikiTint.ts";

test("multiplies RGB independently and preserves alpha, including transparent pixels", () => {
  const pixels = new Uint8ClampedArray([255, 128, 64, 127, 100, 200, 255, 0]);
  tintPixels(pixels, [128, 0, 255]);
  assert.deepEqual([...pixels], [128, 0, 64, 127, 50, 0, 255, 0]);
});

test("white leaves shading unchanged and black zeros RGB without changing alpha", () => {
  const pixels = new Uint8ClampedArray([31, 72, 254, 192]);
  tintPixels(pixels, [255, 255, 255]);
  assert.deepEqual([...pixels], [31, 72, 254, 192]);
  tintPixels(pixels, [0, 0, 0]);
  assert.deepEqual([...pixels], [0, 0, 0, 192]);
});
