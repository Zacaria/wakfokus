import assert from "node:assert/strict";
import test from "node:test";

import {
  applyAuthoritativeMutation,
  classAsset,
  fightHistoryPosition,
  keyboardNudge,
  KIKIMETER_METRICS,
  metricValue,
  maximumMetricValues,
  newerFightCursor,
  newestEncounters,
  normalizeKikimeterConfig,
  olderFightCursor,
  percentOfMax,
  rankPlayers,
  rebaseFightCursor,
  shouldReturnToLive,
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

test("maps breeds 15-20 to the ids the game uses", () => {
  const slugs = { 15: "ouginak", 16: "steamer", 18: "eliotrope", 19: "huppermage", 20: "bellaphone" };
  for (const [id, slug] of Object.entries(slugs)) {
    assert.equal(classAsset(Number(id)), `/assets/kikimeter/classes/${slug}.png`);
  }
  assert.equal(classAsset(17), null); // "Désincarné", not a playable class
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

test("navigates encounter history without duplicating the retained live result", () => {
  const latestPlayers = [{
    name: "Nim",
    breed: 8,
    player_id: 1,
    damage_dealt: 120,
    damage_received: 70,
    healing: 0,
    shields: 0,
    eliminations: 1,
    suffered_kos: 0,
  }];
  const encounters = newestEncounters([
    { id: 1, completed_at_ms: 1_000, partial: false, players: [{ ...latestPlayers[0], damage_dealt: 40 }] },
    { id: 2, completed_at_ms: 2_000, partial: false, players: [{ ...latestPlayers[0], damage_dealt: 80 }] },
    { id: 3, completed_at_ms: 3_000, partial: false, players: latestPlayers },
  ]);
  const ended = { status: "ended" as const, partial: false, players: latestPlayers, ignored_lines: 0 };
  const active = { ...ended, status: "active" as const };

  assert.deepEqual(encounters.map((encounter) => encounter.id), [3, 2, 1]);
  assert.equal(olderFightCursor(null, ended, encounters), 1);
  assert.equal(olderFightCursor(null, active, encounters), 0);
  assert.equal(olderFightCursor(1, ended, encounters), 2);
  assert.equal(olderFightCursor(2, ended, encounters), 2);
  assert.equal(newerFightCursor(2), 1);
  assert.equal(newerFightCursor(0), null);
});

test("returns the overlay to live only when a new encounter begins", () => {
  const emptyPlayers: typeof players = [];
  const ended = { status: "ended" as const, partial: false, players: emptyPlayers, ignored_lines: 0 };
  const waiting = { ...ended, status: "waiting" as const };
  const active = { ...ended, status: "active" as const };
  const paused = { ...ended, status: "paused" as const, partial: true };
  const partial = { ...ended, status: "partial" as const, partial: true };

  assert.equal(shouldReturnToLive(ended, active, 4, 5), true);
  assert.equal(shouldReturnToLive(waiting, partial, 5, 6), true);
  assert.equal(shouldReturnToLive(active, active, 6, 7), true);
  assert.equal(shouldReturnToLive(active, ended, 7, 8), true);
  assert.equal(shouldReturnToLive(active, active, 7, 7), false);
  assert.equal(shouldReturnToLive(active, ended, 7, 7), false);
  assert.equal(shouldReturnToLive(paused, active, 7, 7), false);
});

test("keeps the selected archived fight stable when a newer fight is inserted", () => {
  const encounters = [
    { id: 3, completed_at_ms: 3_000, partial: false, players: [] },
    { id: 2, completed_at_ms: 2_000, partial: false, players: [] },
    { id: 1, completed_at_ms: 1_000, partial: false, players: [] },
  ];

  assert.equal(rebaseFightCursor(2, encounters), 1);
  assert.equal(rebaseFightCursor(9, encounters), null);
  assert.equal(rebaseFightCursor(null, encounters), null);
});

test("numbers retained fights from oldest to newest", () => {
  assert.equal(fightHistoryPosition(0, 2), 2);
  assert.equal(fightHistoryPosition(1, 2), 1);
});

test("uses French metric labels throughout the desktop UI", () => {
  assert.deepEqual(KIKIMETER_METRICS.map((metric) => metric.label), [
    "Dégâts infligés",
    "Dégâts reçus",
    "Soins",
    "Armure donnée",
  ]);
});
