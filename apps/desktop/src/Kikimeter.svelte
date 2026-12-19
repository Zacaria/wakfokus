<script lang="ts">
  import { motionScale, countTo, revealBars } from "$lib/motion";
  import KikiHead from "./KikiHead.svelte";
  import KikimeterStratfu from "./KikimeterStratfu.svelte";
  import { onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    focusNextWindow,
    getKikimeterState,
    nudgeKikimeter,
    loadInitialState,
    setStratfuExpanded,
    setKikimeterContentHeight,
  } from "$lib/api";
  import {
    applyAuthoritativeMutation,
    classAsset,
    headExpression,
    fightHistoryPosition,
    keyboardNudge,
    KIKIMETER_METRICS,
    maximumMetricValues,
    metricValue,
    newerFightCursor,
    newestEncounters,
    olderFightCursor,
    percentOfMax,
    rankPlayers,
    rebaseFightCursor,
    shouldReturnToLive,
    trackFaceReactions,
    type PlayingReaction,
  } from "$lib/kikimeter";
  import type { KikimeterStatePayload } from "$lib/types";

  const demoMode = new URLSearchParams(window.location.search).has("demo");
  const emptyState: KikimeterStatePayload = {
    config: {
      enabled: true,
      visible: true,
      log_path: null,
      position: null,
      opacity: 42,
      scale: 100,
      click_through: false,
      always_on_top: true,
      selected_metric: "dealt",
    },
    snapshot: { status: "waiting", partial: false, players: [], ignored_lines: 0 },
    encounter_generation: 0,
    history: { version: 2, characters: [], encounters: [] },
    active_character: null,
    log_path: null,
    log_healthy: false,
    error: null,
    history_error: null,
  };
  const demoState: KikimeterStatePayload = {
    ...emptyState,
    log_healthy: true,
    log_path: "/demo/wakfu.log",
    encounter_generation: 3,
    snapshot: {
      status: "active",
      partial: false,
      ignored_lines: 0,
      players: [
        { name: "Nim-Aster", breed: 8, player_id: 101, damage_dealt: 48210, damage_received: 9640, healing: 1280, shields: 6200, eliminations: 4, suffered_kos: 0 },
        { name: "Fae-Lin", breed: 7, player_id: 102, damage_dealt: 36140, damage_received: 12880, healing: 8420, shields: 2400, eliminations: 2, suffered_kos: 0 },
        { name: "Rook", breed: 1, player_id: 103, damage_dealt: 21980, damage_received: 15110, healing: 520, shields: 9800, eliminations: 1, suffered_kos: 0 },
        { name: "Gold-Eye", breed: 3, player_id: 104, damage_dealt: 18940, damage_received: 7420, healing: 0, shields: 5100, eliminations: 1, suffered_kos: 0 },
        { name: "Moss-Kin", breed: 11, player_id: 105, damage_dealt: 12760, damage_received: 6080, healing: 4720, shields: 1800, eliminations: 0, suffered_kos: 0 },
        { name: "Ash-Step", breed: 4, player_id: 106, damage_dealt: 9860, damage_received: 11240, healing: 0, shields: 760, eliminations: 0, suffered_kos: 0 },
      ],
    },
    history: {
      version: 2,
      characters: [{ name: "Nim-Aster", detected_breed: 8, sex: "female", hair_color: "#3a7bd5", skin_color: "#8d5524", damage_dealt: 0, damage_received: 0, healing: 0, shields: 0, fights: 0, eliminations: 0, suffered_kos: 0 }],
      encounters: [
        {
          id: 1,
          completed_at_ms: Date.now() - 18 * 60_000,
          partial: true,
          players: [
            { name: "Nim-Aster", breed: 8, player_id: 101, damage_dealt: 22140, damage_received: 4120, healing: 0, shields: 3100, eliminations: 2, suffered_kos: 0 },
            { name: "Fae-Lin", breed: 7, player_id: 102, damage_dealt: 19820, damage_received: 6890, healing: 5270, shields: 1200, eliminations: 1, suffered_kos: 0 },
          ],
        },
        {
          id: 2,
          completed_at_ms: Date.now() - 7 * 60_000,
          partial: false,
          players: [
            { name: "Nim-Aster", breed: 8, player_id: 101, damage_dealt: 39120, damage_received: 7250, healing: 980, shields: 4600, eliminations: 3, suffered_kos: 0 },
            { name: "Fae-Lin", breed: 7, player_id: 102, damage_dealt: 28460, damage_received: 9340, healing: 7120, shields: 1880, eliminations: 2, suffered_kos: 0 },
          ],
        },
      ],
    },
    active_character: "Fae-Lin",
  };

  let state = demoMode ? demoState : emptyState;
  let localError = "";
  let expanded = demoMode && new URLSearchParams(window.location.search).has("stratfu");
  let meterElement: HTMLElement;
  let expandedTouched = false;
  async function toggleStratfu() {
    expandedTouched = true;
    const next = !expanded;
    if (demoMode) { expanded = next; return; }
    try { expanded = (await setStratfuExpanded(next)).stratfu.expanded; }
    catch (error) { localError = String(error); }
  }
  let formatter = new Intl.NumberFormat("fr-FR");
  let historyCursor: number | null = null;
  let reactions: Record<string, PlayingReaction> | null = null;
  let now = Date.now();
  let faceTimer: ReturnType<typeof setTimeout> | undefined;

  function updateFaces(faces: KikimeterStatePayload["faces"]) {
    now = Date.now();
    reactions = trackFaceReactions(reactions, faces, now);
    const next = Math.min(...Object.values(reactions).map((r) => r.until).filter((until) => until > now));
    clearTimeout(faceTimer);
    if (Number.isFinite(next)) faceTimer = setTimeout(() => (now = Date.now()), next - now + 20);
  }

  // `?demo&replay=<url>` plays a recorded timeline of live payloads (dev clips).
  async function playReplay(url: string) {
    const frames: { at_ms: number; payload: Partial<KikimeterStatePayload> }[] = await (await fetch(url)).json();
    const start = performance.now();
    for (const frame of frames) {
      const wait = frame.at_ms - (performance.now() - start);
      if (wait > 0) await new Promise((resolve) => setTimeout(resolve, wait));
      state = { ...state, ...frame.payload };
      updateFaces(state.faces);
    }
  }

  $: selectedMetric = state.config.selected_metric;
  $: archivedEncounters = newestEncounters(state.history.encounters);
  $: selectedArchivedEncounter = historyCursor === null
    ? null
    : archivedEncounters[historyCursor] ?? null;
  $: viewedSnapshot = selectedArchivedEncounter
    ? {
        status: "ended" as const,
        partial: selectedArchivedEncounter.partial,
        players: selectedArchivedEncounter.players,
        ignored_lines: 0,
      }
    : state.snapshot;
  $: viewingHistory = selectedArchivedEncounter !== null;
  $: olderCursor = olderFightCursor(historyCursor, state.snapshot, archivedEncounters);
  $: canBrowseOlder = olderCursor !== null && olderCursor !== historyCursor;
  $: canBrowseNewer = historyCursor !== null;
  $: rankedPlayers = rankPlayers(viewedSnapshot.players, selectedMetric);
  $: maximumValues = Object.fromEntries(KIKIMETER_METRICS.map(metric => [metric.id, Math.max(0, ...rankedPlayers.map(player => metricValue(player, metric.id)).filter(value => typeof value === 'number' && Number.isFinite(value)))])) as Record<typeof selectedMetric, number>;
  $: statusText = selectedArchivedEncounter
    ? `${selectedArchivedEncounter.partial ? "Combat partiel" : "Combat archivé"} · ${formatHistoryDate(selectedArchivedEncounter.completed_at_ms)}`
    : getStatusText(state);
  $: historyLabel = selectedArchivedEncounter
    ? `Combat ${fightHistoryPosition(historyCursor ?? 0, archivedEncounters.length)}/${archivedEncounters.length} · ${formatHistoryTime(selectedArchivedEncounter.completed_at_ms)}`
    : "En direct";

  onMount(() => {
    revealBars(meterElement.querySelectorAll(".bar-fill"));
    const replay = new URLSearchParams(window.location.search).get("replay");
    let frame = 0;
    const observer = !demoMode ? new ResizeObserver(entries => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => { void setKikimeterContentHeight(Math.ceil(entries[0].contentRect.height + 12)).catch(error => localError = String(error)); });
    }) : null;
    observer?.observe(meterElement);
    if (!demoMode) void loadInitialState().then(value => { if (!expandedTouched) expanded = value.config.stratfu.expanded; }).catch(error => localError = String(error));
    if (demoMode && replay) void playReplay(replay);
    if (demoMode) return;
    const unlisten: UnlistenFn[] = [];
    void (async () => {
      let listening = false;
      try {
        unlisten.push(await listen<Partial<KikimeterStatePayload>>("kikimeter_snapshot", (event) => {
          if (event.payload.snapshot && shouldReturnToLive(
            state.snapshot,
            event.payload.snapshot,
            state.encounter_generation,
            event.payload.encounter_generation ?? state.encounter_generation,
          )) {
            historyCursor = null;
          }
          if (event.payload.history && historyCursor !== null) {
            historyCursor = rebaseFightCursor(
              selectedArchivedEncounter?.id ?? null,
              newestEncounters(event.payload.history.encounters),
            );
          }
          state = { ...state, ...event.payload };
          if (event.payload.faces !== undefined) updateFaces(event.payload.faces);
          localError = "";
        }));
        unlisten.push(await listen<string | null>("kikimeter_active_character", (event) => {
          state = { ...state, active_character: event.payload };
        }));
        listening = true;
      } catch (error) {
        localError = String(error);
      }
      try {
        state = await getKikimeterState();
        updateFaces(state.faces);
        if (listening) localError = "";
      } catch (error) {
        localError = String(error);
      }
    })();
    return () => {
      observer?.disconnect();
      cancelAnimationFrame(frame);
      clearTimeout(faceTimer);
      unlisten.forEach((stop) => stop());
    };
  });

  function getStatusText(payload: KikimeterStatePayload) {
    if (localError) return `Erreur : ${localError}`;
    if (payload.error) return payload.error;
    if (payload.snapshot.status === "paused") return "Combat en pause";
    if (!payload.log_healthy) return "En attente du journal Wakfu";
    if (payload.snapshot.partial) return "Combat partiel — suivi commencé en cours de combat";
    if (payload.snapshot.status === "ended") return "Combat terminé";
    if (payload.snapshot.status === "active") return "Combat en cours";
    return "En attente d’un combat";
  }

  function formatHistoryTime(timestamp: number) {
    return new Intl.DateTimeFormat("fr-FR", {
      hour: "2-digit",
      minute: "2-digit",
    }).format(timestamp);
  }

  function formatHistoryDate(timestamp: number) {
    return new Intl.DateTimeFormat("fr-FR", {
      day: "2-digit",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    }).format(timestamp);
  }

  function browseOlderFight() {
    historyCursor = olderFightCursor(historyCursor, state.snapshot, archivedEncounters);
  }

  function browseNewerFight() {
    historyCursor = newerFightCursor(historyCursor);
  }

  async function run(action: () => Promise<KikimeterStatePayload>) {
    if (demoMode) return;
    localError = "";
    const result = await applyAuthoritativeMutation(action, getKikimeterState);
    if (result.value !== null) {
      state = result.value;

    } else {
      state = { ...state, config: { ...state.config } };
    }
    localError = result.error ?? "";
  }

  function moveWithKeyboard(event: KeyboardEvent) {
    const movement = keyboardNudge(event.key, event.shiftKey);
    if (!movement) return;
    event.preventDefault();
    if (!demoMode) {
      void nudgeKikimeter(movement.x, movement.y).catch((error) => {
        localError = String(error);
      });
    }
  }

  function normalizedName(name: string) {
    return name.trim().toLocaleLowerCase("fr-FR");
  }

  function isActiveCharacter(name: string) {
    return !viewingHistory && Boolean(
      state.active_character && normalizedName(state.active_character) === normalizedName(name),
    );
  }

  function characterFor(name: string, characters: KikimeterStatePayload["history"]["characters"]) {
    return characters.find(character => normalizedName(character.name) === normalizedName(name));
  }
</script>

<div
  class="kikimeter-root"
  role="presentation"
  on:contextmenu|preventDefault
  style={`--overlay-scale:${state.config.scale / 100};--overlay-opacity:${state.config.opacity / 100}`}
>
  <section
    class="meter-overlay"
    bind:this={meterElement}
    class:is-paused={state.snapshot.status === "paused"}
    class:is-history={viewingHistory}
    data-sort-metric={selectedMetric}
    aria-label={viewingHistory ? "Kikimeter combat archivé" : "Kikimeter combat en direct"}
  >
    <button
      class="overlay-drag-handle"
      type="button"
      aria-label="Déplacer le Kikimeter"
      title="Glisser pour déplacer ; utiliser les flèches pour un déplacement précis."
      on:keydown={moveWithKeyboard}
      data-tauri-drag-region
    >
      <svg viewBox="0 0 24 8" aria-hidden="true"><circle cx="7" cy="2" r="1.2"/><circle cx="12" cy="2" r="1.2"/><circle cx="17" cy="2" r="1.2"/><circle cx="7" cy="6" r="1.2"/><circle cx="12" cy="6" r="1.2"/><circle cx="17" cy="6" r="1.2"/></svg>
    </button>

    <div class="meter-toolbar">
      <div class="history-nav" aria-label="Navigation dans l'historique des combats">
        <button
          class="history-arrow"
          type="button"
          aria-label="Combat précédent"
          title="Combat précédent"
          disabled={!canBrowseOlder}
          on:click={browseOlderFight}
        >‹</button>
        <span class="history-marker" class:is-history={viewingHistory} title={statusText}>
          {#if viewingHistory}
            <svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="5.5"/><path d="M8 4.8v3.5l2.2 1.4"/></svg>
          {/if}
          <span>{viewedSnapshot.partial ? "Combat partiel" : historyLabel}</span>
        </span>
        <button
          class="history-arrow"
          type="button"
          aria-label="Combat suivant"
          title="Combat suivant"
          disabled={!canBrowseNewer}
          on:click={browseNewerFight}
        >›</button>
      </div>
      <div class="toolbar-tail">
        {#if viewingHistory || state.error || localError || state.snapshot.partial || (state.snapshot.status !== "active" && state.snapshot.status !== "waiting")}
          <span class:warn={Boolean(selectedArchivedEncounter?.partial) || state.snapshot.status === "paused" || state.snapshot.partial} class:error={Boolean(state.error || localError)} class="state-dot" title={statusText}><span class="sr-only">{statusText}</span></span>
        {/if}
        <button class="next-window" type="button" aria-label="Monstres et donjon" title="Monstres et donjon" aria-expanded={expanded} on:click={toggleStratfu}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6.6 9.6 4.6 4.4l4.8 2.3"/><path d="M17.4 9.6l2-5.2-4.8 2.3"/><path d="M9.4 6.7l1.2-2 1.4 1.5 1.4-1.5 1.2 2"/><path d="M6.6 9.6C6 11 6 12.4 6.6 13.8"/><path d="M17.4 9.6c.6 1.4.6 2.8 0 4.2"/><ellipse cx="12" cy="16.6" rx="3.4" ry="2.6"/><path d="M8.7 18.2c-2 .3-3.3-.8-3.5-3.2"/><path d="M15.3 18.2c2 .3 3.3-.8 3.5-3.2"/><circle class="boar-dot" cx="9.6" cy="10.8" r="1"/><circle class="boar-dot" cx="14.4" cy="10.8" r="1"/><circle class="boar-dot" cx="10.9" cy="16.6" r=".75"/><circle class="boar-dot" cx="13.1" cy="16.6" r=".75"/></svg>
        </button>
        <button class="next-window" type="button" aria-label="Fenêtre Wakfu suivante" title="Fenêtre Wakfu suivante" on:click={() => void focusNextWindow().catch((error) => (localError = String(error)))}>
          <svg class="window-cycle-icon" viewBox="0 0 24 24" aria-hidden="true">
            <rect x="3.5" y="4.5" width="11" height="9" rx="1.4"/>
            <rect x="9.5" y="10.5" width="11" height="9" rx="1.4"/>
            <path d="M16.5 5.2a4.3 4.3 0 0 1 3.8 4.3M20.3 5.6v3.9h-3.9"/>
          </svg>
        </button>
      </div>
    </div>

    <span class="sr-only" aria-live="polite">{statusText}</span>
    <section class="ranked">
      <h2 class="sr-only">Toutes les mesures du combat</h2>
      {#if rankedPlayers.length}
        <div class="player-list">
          {#each rankedPlayers.slice(0, 6) as player (player.player_id ?? player.name)}
            {@const character = characterFor(player.name, state.history.characters)}
            {@const breed = character?.class_override ?? player.breed}
            {@const active = isActiveCharacter(player.name)}
            <div class="player-row" class:is-active={active} aria-current={active ? "true" : undefined}>
              {#if classAsset(breed)}
                <KikiHead className="class-face" size={30} {breed} sex={character?.sex} hair={character?.hair_color} skin={character?.skin_color} expression={headExpression(state.faces?.[player.name], reactions?.[player.name], now, viewingHistory)} playKey={reactions?.[player.name]?.seq ?? 0} />
              {:else}
                <span class="class-fallback" aria-hidden="true">{player.name.slice(0, 1)}</span>
              {/if}
              <strong class="player-name">{player.name}</strong>
              <div class="metric-grid">
                {#each KIKIMETER_METRICS as metric}
                  {@const value = metricValue(player, metric.id)}
                  <div
                    class="metric-item"
                    style={`--metric-color:var(--${metric.id});--metric-dither-2:var(--dz-${metric.id}-2);--metric-dither-1:var(--dz-${metric.id}-1);--motion-scale:${motionScale()}`}
                    aria-label={`${metric.label}: ${value == null ? 'non mesuré' : formatter.format(value)}`}
                  >
                    <img class="metric-icon" src={metric.icon} alt="" title={metric.label} />
                    {#if value == null}
                      <strong aria-label="non mesuré" title="non mesuré">—</strong>
                    {:else}
                      <div class="bar">
                        <span class="bar-fill" style={`--value:${percentOfMax(value, maximumValues[metric.id])}%`}></span>
                        <strong class="bar-value num" use:countTo={{ value, format: n => formatter.format(Math.round(n)) }}>{formatter.format(value)}</strong>
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <div class="empty-state">
          <span class:error={Boolean(state.error || localError)} class:warn={state.snapshot.status === "paused" || state.snapshot.partial} class="state-dot"></span>
          <span>{statusText}</span>
        </div>
      {/if}
    </section>
    {#if expanded}<KikimeterStratfu scale={state.config.scale} />{/if}
  </section>
</div>

<style>
  :global(*) { box-sizing: border-box; }
  :global(body) { margin: 0; overflow: hidden; background: transparent; }
  button { font: inherit; }
  button:focus-visible { outline: 2px solid rgba(255,255,255,.72); outline-offset: 2px; }
  .sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; border: 0; }
  .kikimeter-root { --turn-accent: #52c9ef; position: relative; width: min(420px, 100vw); min-height: 260px; transform: scale(var(--overlay-scale)); transform-origin: top left; color: rgba(255,255,255,.98); font: 14px/1.35 Inter, ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
  .meter-overlay { position: relative; width: 100%; padding: 5px 7px 7px; border-radius: 9px; background: rgba(11,14,22,var(--overlay-opacity)); border: 1px solid rgba(53,227,195,.3); box-shadow: 0 4px 16px rgba(0,0,0,.2); }
  .meter-overlay.is-paused { filter: saturate(.65); }
  .meter-overlay.is-history { box-shadow: inset 0 1px 0 rgba(99,205,236,.34), 0 4px 16px rgba(0,0,0,.2); }
  .overlay-drag-handle, .next-window, .history-arrow { width: 44px; min-width: 44px; height: 44px; min-height: 44px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: transparent; color: rgba(245,247,249,.72); cursor: pointer; }
  .overlay-drag-handle { position: absolute; top: 6px; left: 50%; z-index: 3; transform: translateX(-50%); cursor: grab; }
  .overlay-drag-handle:hover, .next-window:hover, .history-arrow:hover:not(:disabled) { color: white; background: rgba(255,255,255,.09); }
  .overlay-drag-handle svg { width: 17px; height: 8px; fill: currentColor; pointer-events: none; }
  .meter-toolbar { min-height: 32px; display: flex; align-items: center; justify-content: space-between; }
  .history-nav { display: flex; align-items: center; gap: 1px; }
  .history-arrow { width: 44px; min-width: 44px; color: rgba(245,247,249,.8); font-size: 21px; line-height: 1; }
  .history-arrow:disabled { opacity: .24; cursor: default; }
  .history-marker { min-width: 36px; max-width: 120px; display: flex; align-items: center; justify-content: center; gap: 4px; overflow: hidden; color: white; font-size: 11px; font-weight: 760; letter-spacing: .08em; line-height: 1; text-transform: uppercase; white-space: nowrap; }
  .history-marker.is-history { color: #8ee3fa; letter-spacing: .01em; text-transform: none; }
  .history-marker svg { width: 12px; height: 12px; flex: 0 0 12px; fill: none; stroke: currentColor; stroke-width: 1.4; stroke-linecap: round; stroke-linejoin: round; }
  .history-marker span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .toolbar-tail { display: flex; align-items: center; gap: 1px; }
  .next-window svg { width: 17px; height: 17px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .boar-dot { fill: currentColor; stroke: none; }
  .next-window[aria-expanded="true"] { color: #52c9ef; background: rgba(82,201,239,.1); }
  .ranked { padding: 0; }
  .player-list { display: grid; }
  .player-row { position: relative; min-height: 33px; display: flex; align-items: center; gap: 6px; padding: 1px 2px; }
  .player-row.is-active::before { content: ""; position: absolute; top: 6px; bottom: 6px; left: -2px; width: 2px; border-radius: 999px; background: var(--turn-accent); box-shadow: 0 0 5px rgba(82,201,239,.78); }
  .player-row.is-active::after { content: ""; position: absolute; top: 50%; left: 0; width: 0; height: 0; border-top: 4px solid transparent; border-bottom: 4px solid transparent; border-left: 5px solid var(--turn-accent); filter: drop-shadow(0 0 3px rgba(82,201,239,.72)); transform: translateY(-50%); }
  .player-row.is-active :global(.class-face), .player-row.is-active .class-fallback { position: relative; z-index: 1; border-radius: 50%; box-shadow: 0 0 0 2px var(--turn-accent), 0 0 6px rgba(82,201,239,.72); }
  .player-row.is-active .metric-grid { border-radius: 5px; box-shadow: 0 0 0 1px rgba(164,236,255,.9), 0 0 6px rgba(82,201,239,.58); }
  :global(.class-face), .class-fallback { width: 30px; height: 30px; flex: 0 0 30px; }
  .class-fallback { display: grid; place-items: center; border-radius: 50%; background: rgba(255,255,255,.14); color: white; font-weight: 700; font-size: 12px; }
  .player-name { width: 86px; min-width: 0; overflow: hidden; color: white; font-size: 12px; line-height: 1; text-overflow: ellipsis; white-space: nowrap; }
  .metric-grid { min-width: 0; flex: 1; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px 7px; padding: 1px; }
  .metric-item { min-width: 0; display: grid; grid-template-columns: 14px minmax(0, 1fr); align-items: center; gap: 2px; }
  .metric-icon { width: 13px; height: 13px; display: block; object-fit: contain; }
  .bar { position: relative; height: 14px; overflow: hidden; border-radius: 4px; background: color-mix(in srgb, var(--metric-color) 17%, rgba(255,255,255,.075)); }
  .bar-fill { position: absolute; inset: 0 auto 0 0; width: var(--value); height: 100%; border-radius: 999px; background: var(--metric-color); transition: width calc(400ms * var(--motion-scale)) ease; }
  .bar-fill::after { content: ""; position: absolute; right: 0; top: 0; bottom: 0; width: min(16px, 100%); background: linear-gradient(90deg, var(--metric-color) 0 20%, transparent 20%), var(--metric-dither-2) left / 8px 8px; }
  .bar-fill::before { content: ""; position: absolute; right: 0; top: 0; bottom: 0; width: min(16px, 100%); background: rgba(11,14,22,.85); }
  .bar-value { position: absolute; top: 50%; right: 3px; z-index: 1; transform: translateY(-50%); color: white; font-size: 11px; line-height: 1; font-variant-numeric: tabular-nums; text-shadow: 0 1px 2px rgba(0,0,0,.9); }
  .empty-state { min-height: 52px; display: flex; align-items: center; justify-content: center; gap: 8px; padding: 8px; color: rgba(245,247,249,.72); font-size: 12px; }
  .state-dot { width: 7px; height: 7px; flex: 0 0 7px; border-radius: 50%; background: rgba(245,247,249,.55); }
  .state-dot.warn { background: #d6a441; }
  .state-dot.error { background: #e34b3d; }

</style>