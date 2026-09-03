import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");
const overlaySource = readFileSync(new URL("../Kikimeter.svelte", import.meta.url), "utf8");
const apiSource = readFileSync(new URL("./api.ts", import.meta.url), "utf8");
const nativeSource = readFileSync(new URL("../../src-tauri/src/main.rs", import.meta.url), "utf8");

test("Kikimeter configuration lives in a dedicated WakFocus tab", () => {
  assert.match(appSource, /TabsTrigger value="kikimeter">Kikimeter/);
  assert.match(appSource, /setKikimeterCharacterClass/);
  assert.match(appSource, /resetKikimeterCharacter/);
  assert.match(appSource, /deleteKikimeterCharacter/);
  assert.match(appSource, /Combats/);
  assert.match(appSource, /KO/);
});

test("compact Kikimeter has next-focus and active-player affordances without an options menu", () => {
  assert.match(overlaySource, /focusNextWindow/);
  assert.match(overlaySource, /aria-label="Fenêtre Wakfu suivante"/);
  assert.match(overlaySource, /rankedPlayers\.slice\(0, 6\)/);
  assert.match(overlaySource, /active_character/);
  assert.doesNotMatch(overlaySource, /optionsOpen|toggleOptions|setKikimeterExpanded/);
  assert.match(overlaySource, /state = \{ \.\.\.state, \.\.\.event\.payload \}/);
});

test("frontend exposes durable character-history commands", () => {
  assert.match(apiSource, /set_kikimeter_character_class/);
  assert.match(apiSource, /reset_kikimeter_character/);
  assert.match(apiSource, /delete_kikimeter_character/);
});

test("settings reload authoritative Kikimeter state after a failed mutation", () => {
  assert.match(appSource, /catch \(error\)[\s\S]*getKikimeterState\(\)/);
});

test("destructive character-history deletion requires named confirmation", () => {
  assert.match(
    appSource,
    /handleDeleteKikimeterCharacter\(name: string\)[\s\S]*confirm\(`Supprimer "\$\{name\}" et tout son historique \?`\)/,
  );
});

test("next-client switching does not return focus to a WakFocus window", () => {
  const focusNext = nativeSource.match(
    /fn focus_next_window[\s\S]*?\n}\n\n#\[tauri::command\]/,
  )?.[0] ?? "";
  assert.doesNotMatch(focusNext, /focus_auxiliary_window/);
});
