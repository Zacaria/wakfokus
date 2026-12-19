import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");
const overlaySource = readFileSync(new URL("../Kikimeter.svelte", import.meta.url), "utf8");
const headSource = readFileSync(new URL("../KikiHead.svelte", import.meta.url), "utf8");
const kikimeterSource = readFileSync(new URL("./kikimeter.ts", import.meta.url), "utf8");
const switchSource = readFileSync(new URL("./components/ui/switch/Switch.svelte", import.meta.url), "utf8");
const apiSource = readFileSync(new URL("./api.ts", import.meta.url), "utf8");
const nativeSource = readFileSync(new URL("../../src-tauri/src/main.rs", import.meta.url), "utf8");
const typesSource = readFileSync(new URL("./types.ts", import.meta.url), "utf8");

test("Kikimeter configuration lives in a dedicated WakFocus tab", () => {
  assert.match(appSource, /TabsTrigger value="kikimeter">Kikimeter/);
  assert.match(appSource, /setKikimeterCharacterClass/);
  assert.match(appSource, /resetKikimeterCharacter/);
  assert.match(appSource, /deleteKikimeterCharacter/);
  assert.match(kikimeterSource, /Combats/);
  assert.match(kikimeterSource, /KO/);
});

test("compact Kikimeter has next-focus and active-player affordances without an options menu", () => {
  assert.match(overlaySource, /focusNextWindow/);
  assert.match(overlaySource, /aria-label="Fenêtre Wakfu suivante"/);
  assert.match(overlaySource, /rankedPlayers\.slice\(0, 6\)/);
  assert.match(overlaySource, /active_character/);
  assert.doesNotMatch(overlaySource, /optionsOpen|toggleOptions|setKikimeterExpanded/);
  assert.match(overlaySource, /state = \{ \.\.\.state, \.\.\.event\.payload \}/);
});

test("compact Kikimeter retains snapshot rows while reporting a log error", () => {
  assert.match(
    overlaySource,
    /\$: rankedPlayers = rankPlayers\(viewedSnapshot\.players, selectedMetric\)/,
  );
  assert.doesNotMatch(overlaySource, /rankedPlayers = state\.error \? \[\]/);
});

test("compact Kikimeter shows all four live metrics in the approved ratio grid", () => {
  assert.match(overlaySource, /\{#each KIKIMETER_METRICS as metric\}/);
  assert.match(overlaySource, /class="metric-grid"/);
  assert.match(overlaySource, /class="metric-item"/);
  assert.match(overlaySource, /src=\{metric\.icon\}/);
  assert.match(overlaySource, /\{@const value = metricValue\(player, metric\.id\)\}/);
  assert.match(overlaySource, /use:countTo=\{\{ value, format: n => formatter\.format\(Math\.round\(n\)\) \}\}/);
  assert.match(overlaySource, /formatter\.format\(value\)/);
  assert.match(overlaySource, /maximumMetricValues/);
  assert.match(overlaySource, /maximumValues\[metric\.id\]/);
  assert.match(
    overlaySource,
    /\.bar-fill[^}]*background: var\(--metric-color\)/s,
  );
  assert.doesNotMatch(overlaySource, /\.bar-fill[^}]*var\(--meter-color\)/s);
  assert.doesNotMatch(overlaySource, /class="metric-icon-rail"/);
  assert.doesNotMatch(overlaySource, /chooseMetric/);

  for (const color of ["var(--dealt)", "var(--received)", "var(--healing)", "var(--shields)"]) {
    assert.ok(kikimeterSource.includes(color));
  }
});

test("active Kikimeter row uses a restrained Wakfu-blue turn rail around the portrait and metric grid", () => {
  assert.match(overlaySource, /--turn-accent: #52c9ef/);
  assert.match(overlaySource, /\.player-row\.is-active::before/);
  assert.match(overlaySource, /\.player-row\.is-active::after/);
  assert.match(overlaySource, /\.player-row\.is-active :global\(\.class-face\)/);
  assert.match(overlaySource, /\.player-row\.is-active \.metric-grid[^{]*\{[^}]*box-shadow:/s);
});

test("head animation is scoped through Svelte CSS rather than an unscoped inline keyframe", () => {
  assert.match(headSource, /\.strip\.animated\s*\{\s*animation:\s*kiki-strip/);
  assert.match(headSource, /class:animated=\{displayed\.frames > 1\}/);
});

test("frontend exposes durable character-history commands", () => {
  assert.match(apiSource, /set_kikimeter_character_class/);
  assert.match(apiSource, /reset_kikimeter_character/);
  assert.match(apiSource, /delete_kikimeter_character/);
  assert.match(apiSource, /clear_kikimeter_fight_history/);
  assert.match(typesSource, /encounters: KikimeterEncounterHistory\[\]/);
});

test("overlay history navigation uses single chevrons and a distinct client-cycle icon", () => {
  assert.match(overlaySource, /aria-label="Combat précédent"/);
  assert.match(overlaySource, /aria-label="Combat suivant"/);
  assert.match(overlaySource, /olderFightCursor/);
  assert.match(overlaySource, /newerFightCursor/);
  assert.match(overlaySource, /history-marker/);
  assert.match(overlaySource, /class="window-cycle-icon"/);
  assert.doesNotMatch(overlaySource, /M8 5l5 5-5 5/);
});

test("recovered partial live fights expose their partial state", () => {
  const statusFunction = overlaySource.match(
    /function getStatusText\(payload: KikimeterStatePayload\) \{[\s\S]*?\n  \}/,
  )?.[0] ?? "";
  const toolbarTail = overlaySource.match(
    /<div class="toolbar-tail">[\s\S]*?<\/div>/,
  )?.[0] ?? "";

  assert.match(statusFunction, /payload\.snapshot\.partial/);
  assert.ok(
    statusFunction.indexOf("payload.snapshot.partial")
      < statusFunction.indexOf('payload.snapshot.status === "active"'),
  );
  assert.match(toolbarTail, /\{#if[^}]*state\.snapshot\.partial/);
});

test("Statistics exposes per-fight detail and an independently confirmed clear action", () => {
  assert.match(appSource, /statisticsView/);
  assert.match(appSource, /value="fights"/);
  assert.match(appSource, /selectedStatisticsEncounter/);
  assert.match(appSource, /clearKikimeterFightHistory/);
  assert.match(appSource, /Effacer les 50 derniers combats/);
});

test("frontend turn-event contract includes active-character clearing", () => {
  assert.match(typesSource, /'active_character_cleared'/);
});

test("settings reload authoritative Kikimeter state after a failed mutation", () => {
  assert.match(appSource, /catch \(error\)[\s\S]*getKikimeterState\(\)/);
});

test("character deletion is deferred with undo and hides the pending character", () => {
  assert.match(appSource, /handleDeleteKikimeterCharacter\(name: string\)[\s\S]*?deferWithUndo\(\{ key: `character:\$\{name\}`/);
  assert.match(appSource, /pendingRemovals\.has\(`character:\$\{character\.name\}`\)/);
  assert.doesNotMatch(appSource, /\bconfirm\(/);
});

test("character classes are selected from an accessible face grid instead of a dropdown", () => {
  assert.doesNotMatch(appSource, /kikimeterClassOptions/);
  assert.match(appSource, /role="dialog"/);
  assert.match(appSource, /aria-modal="true"/);
  assert.match(appSource, /KIKIMETER_CLASSES as characterClass/);
  assert.match(appSource, /aria-label=\{`Choisir la classe \$\{characterClass\.label\}`\}/);
  assert.match(appSource, /aria-pressed=\{characterClass\.id === selectedClassBreed\}/);
  assert.match(appSource, /on:keydown=\{handleClassPickerKeydown\}/);
});

test("Kikimeter settings use Stratfu icons to choose the player sort order", () => {
  assert.doesNotMatch(appSource, /kikimeterMetricOptions/);
  assert.match(appSource, />Trier les personnages par</);
  assert.match(appSource, /KIKIMETER_METRICS as metric/);
  assert.match(appSource, /aria-label=\{`Trier par : \$\{metric\.label\}`\}/);
  assert.match(appSource, /aria-pressed=\{\$kikimeter\.config\.selected_metric === metric\.id\}/);
  assert.match(appSource, /setKikimeterMetric\(metric\.id\)/);
  assert.match(appSource, /src=\{metric\.icon\}/);
});

test("Statistics history and actions use labelled icon controls", () => {
  assert.match(appSource, /KIKIMETER_COMPARISON_METRICS as metric/);
  assert.match(appSource, /aria-label={`Réinitialiser les statistiques de \$\{character\.name\}`}/);
  assert.match(appSource, /\/assets\/kikimeter\/counts\/reset\.png/);
  assert.match(appSource, /aria-label={`Supprimer \$\{character\.name\}`}/);
  assert.match(appSource, /aria-label="Choisir le journal Wakfu"/);
  assert.match(appSource, /aria-label="Détecter automatiquement le journal Wakfu"/);
  assert.match(appSource, /aria-label="Réinitialiser le combat en cours"/);
  assert.match(appSource, /<UiIcon name="trash"/);
  assert.match(appSource, /ariaLabel="Afficher le Kikimeter en jeu"/);
  assert.match(appSource, /ariaLabel="Toujours au premier plan"/);
  assert.match(appSource, /ariaLabel="Clic au travers"/);
  assert.match(switchSource, /aria-label=\{ariaLabel\}/);
  assert.doesNotMatch(appSource, />\s*Reset\s*</);
  assert.match(appSource, /on:click=\{\(\) => handleDeleteProfile\(profile\.name\)\}[\s\S]*?>\s*Supprimer\s*</);
});

test("next-client switching does not return focus to a WakFocus window", () => {
  const focusNext = nativeSource.match(
    /fn focus_next_window[\s\S]*?\n}\n\n#\[tauri::command\]/,
  )?.[0] ?? "";
  assert.doesNotMatch(focusNext, /focus_auxiliary_window/);
});

test("profile and notification switches retain their field handlers", () => {
  assert.doesNotMatch(appSource, /type="checkbox"/);
  for (const [field, key] of [["showCheckFlash", "flash"], ["showFightFlag", "fight"], ["showPassFlag", "pass"], ["showPassSimilarity", "similarity"], ["showPassPreview", "preview"], ["showNameOcr", "name"], ["showOcrDebug", "ocr_debug"]]) {
    assert.match(appSource, new RegExp(`checked=\\{${field}\\}[^\n]*handleAuxToggle\\('${key}', event\\.detail\\)`));
  }
});
