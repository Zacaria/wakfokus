import assert from "node:assert/strict";
import test from "node:test";

import {
  applyAuthoritativeMutation,
  classAsset,
  keyboardNudge,
  metricValue,
  maximumMetricValues,
  normalizeKikimeterConfig,
  percentOfMax,
  rankPlayers,
} from "./kikimeter.ts";

const players = [
  { name: "Nim", breed: 8, player_id: 1, damage_dealt: 120, damage_received: 70, healing: 0, shields: 0 },
  { name: "Fae", breed: 7, player_id: 2, damage_dealt: 70, damage_received: 120, healing: 35, shields: 40 },
];

test("ranks and measures players by the selected metric", () => {
  assert.deepEqual(rankPlayers(players, "received").map((player) => player.name), ["Fae", "Nim"]);
  assert.equal(metricValue(players[1], "healing"), 35);
  assert.equal(percentOfMax(70, 120), (70 / 120) * 100);
  assert.equal(percentOfMax(1, 1_000), 0.1);
  assert.equal(percentOfMax(0, 0), 0);
});

test("scales each live metric against its own encounter maximum", () => {
  assert.deepEqual(maximumMetricValues(players), {
    dealt: 120,
    received: 120,
    healing: 35,
    shields: 40,
  });
  assert.deepEqual(
    maximumMetricValues([
      ...players,
      { name: "Rook", breed: 1, player_id: 3, damage_dealt: 20, damage_received: 40, healing: 5, shields: 300 },
    ]),
    { dealt: 120, received: 120, healing: 35, shields: 300 },
  );
  assert.deepEqual(maximumMetricValues([]), {
    dealt: 0,
    received: 0,
    healing: 0,
    shields: 0,
  });
});

test("maps known breeds and falls back safely", () => {
  assert.equal(classAsset(8), "/assets/kikimeter/classes/iop.png");
  assert.equal(classAsset(7), "/assets/kikimeter/classes/eniripsa.png");
  assert.equal(classAsset(undefined), null);
  assert.equal(classAsset(99), null);
});

test("normalizes persisted presentation settings", () => {
  assert.deepEqual(
    normalizeKikimeterConfig({ opacity: 150, scale: 12, click_through: true, selected_metric: "shields" }),
    { opacity: 100, scale: 60, click_through: true, selected_metric: "shields" },
  );
});

test("maps keyboard movement to accessible overlay nudges", () => {
  assert.deepEqual(keyboardNudge("ArrowLeft", false), { x: -8, y: 0 });
  assert.deepEqual(keyboardNudge("ArrowDown", true), { x: 0, y: 24 });
  assert.equal(keyboardNudge("Enter", false), null);
});

test("reloads authoritative state after a failed configuration mutation", async () => {
  let reloads = 0;
  const result = await applyAuthoritativeMutation(
    async () => {
      throw new Error("write failed");
    },
    async () => {
      reloads += 1;
      return { opacity: 42 };
    },
  );

  assert.equal(reloads, 1);
  assert.deepEqual(result.value, { opacity: 42 });
  assert.match(result.error ?? "", /write failed/);
});
