<script lang="ts">
  import { onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    focusNextWindow,
    getKikimeterState,
    nudgeKikimeter,
  } from "$lib/api";
  import {
    applyAuthoritativeMutation,
    classAsset,
    keyboardNudge,
    KIKIMETER_METRICS,
    maximumMetricValues,
    metricValue,
    percentOfMax,
    rankPlayers,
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
    history: { version: 1, characters: [] },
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
    active_character: "Fae-Lin",
  };

  let state = demoMode ? demoState : emptyState;
  let localError = "";
  let formatter = new Intl.NumberFormat("en-US");

  $: selectedMetric = state.config.selected_metric;
  $: rankedPlayers = rankPlayers(state.snapshot.players, selectedMetric);
  $: maximumValues = maximumMetricValues(rankedPlayers);
  $: statusText = getStatusText(state);

  onMount(() => {
    if (demoMode) return;
    const unlisten: UnlistenFn[] = [];
    void (async () => {
      let listening = false;
      try {
        unlisten.push(await listen<Partial<KikimeterStatePayload>>("kikimeter_snapshot", (event) => {
          state = { ...state, ...event.payload };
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
        if (listening) localError = "";
      } catch (error) {
        localError = String(error);
      }
    })();
    return () => unlisten.forEach((stop) => stop());
  });

  function getStatusText(payload: KikimeterStatePayload) {
    if (localError) return localError;
    if (payload.error) return payload.error;
    if (payload.snapshot.status === "paused") return "Encounter paused";
    if (!payload.log_healthy) return "Waiting for the Wakfu combat log";
    if (payload.snapshot.status === "ended") return "Encounter ended";
    if (payload.snapshot.status === "partial") return "Partial encounter — log attached mid-fight";
    if (payload.snapshot.status === "active") return "Combat detected";
    return "Waiting for combat";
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
    return Boolean(state.active_character && normalizedName(state.active_character) === normalizedName(name));
  }

  function effectiveBreed(name: string, detectedBreed?: number | null) {
    const history = state.history.characters.find(
      (character) => normalizedName(character.name) === normalizedName(name),
    );
    return history?.class_override ?? detectedBreed;
  }

  function imageFailed(event: Event) {
    (event.currentTarget as HTMLImageElement).hidden = true;
    const fallback = (event.currentTarget as HTMLElement).nextElementSibling;
    if (fallback instanceof HTMLElement) fallback.hidden = false;
  }
</script>

<div
  class="kikimeter-root"
  style={`--overlay-scale:${state.config.scale / 100};--overlay-opacity:${state.config.opacity / 100}`}
>
  <section
    class="meter-overlay"
    class:is-paused={state.snapshot.status === "paused"}
    data-sort-metric={selectedMetric}
    aria-label="Kikimeter live encounter"
  >
    <button
      class="overlay-drag-handle"
      type="button"
      aria-label="Move Kikimeter overlay"
      title="Drag to move. Use arrow keys for precise movement."
      on:keydown={moveWithKeyboard}
      data-tauri-drag-region
    >
      <svg viewBox="0 0 24 8" aria-hidden="true"><circle cx="7" cy="2" r="1.2"/><circle cx="12" cy="2" r="1.2"/><circle cx="17" cy="2" r="1.2"/><circle cx="7" cy="6" r="1.2"/><circle cx="12" cy="6" r="1.2"/><circle cx="17" cy="6" r="1.2"/></svg>
    </button>

    <div class="meter-toolbar">
      <div class="toolbar-tail">
        {#if state.error || localError || (state.snapshot.status !== "active" && state.snapshot.status !== "waiting")}
          <span class:warn={state.snapshot.status === "paused" || state.snapshot.partial} class:error={Boolean(state.error || localError)} class="state-dot" title={statusText}><span class="sr-only">{statusText}</span></span>
        {/if}
        <button class="next-window" type="button" aria-label="Fenêtre Wakfu suivante" title="Fenêtre Wakfu suivante" on:click={() => void focusNextWindow().catch((error) => (localError = String(error)))}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m7 6 6 6-6 6M14 6l6 6-6 6"/></svg>
        </button>
      </div>
    </div>

    <span class="sr-only" aria-live="polite">{statusText}</span>
    <section class="ranked">
      <h2 class="sr-only">All combat metrics</h2>
      {#if rankedPlayers.length}
        <div class="player-list">
          {#each rankedPlayers.slice(0, 6) as player (player.player_id ?? player.name)}
            {@const portrait = classAsset(effectiveBreed(player.name, player.breed))}
            {@const active = isActiveCharacter(player.name)}
            <div class="player-row" class:is-active={active} aria-current={active ? "true" : undefined}>
              {#if portrait}
                <img class="class-face" src={portrait} alt="" on:error={imageFailed} />
                <span class="class-fallback" hidden aria-hidden="true">{player.name.slice(0, 1)}</span>
              {:else}
                <span class="class-fallback" aria-hidden="true">{player.name.slice(0, 1)}</span>
              {/if}
              <strong class="player-name">{player.name}</strong>
              <div class="metric-grid">
                {#each KIKIMETER_METRICS as metric}
                  <div
                    class="metric-item"
                    style={`--metric-color:${metric.color}`}
                    aria-label={`${metric.label}: ${formatter.format(metricValue(player, metric.id))}`}
                  >
                    <img class="metric-icon" src={metric.icon} alt="" title={metric.label} />
                    <div class="bar">
                      <span class="bar-fill" style={`--value:${percentOfMax(metricValue(player, metric.id), maximumValues[metric.id])}%`}></span>
                      <strong class="bar-value">{formatter.format(metricValue(player, metric.id))}</strong>
                    </div>
                  </div>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <div class="empty-state">
          <span class:error={Boolean(state.error || localError)} class:warn={state.snapshot.status === "paused"} class="state-dot"></span>
          <span>{statusText}</span>
        </div>
      {/if}
    </section>
  </section>
</div>

<style>
  :global(*) { box-sizing: border-box; }
  :global(body) { margin: 0; overflow: hidden; background: transparent; }
  button { font: inherit; }
  button:focus-visible { outline: 2px solid rgba(255,255,255,.72); outline-offset: 2px; }
  .sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; border: 0; }
  .kikimeter-root { --turn-accent: #52c9ef; position: relative; width: 420px; min-height: 260px; transform: scale(var(--overlay-scale)); transform-origin: top left; color: rgba(255,255,255,.98); font: 14px/1.35 Inter, ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
  .meter-overlay { position: relative; width: 420px; padding: 5px 7px 7px; border-radius: 9px; background: rgba(29,30,34,var(--overlay-opacity)); box-shadow: 0 4px 16px rgba(0,0,0,.2); }
  .meter-overlay.is-paused { filter: saturate(.65); }
  .overlay-drag-handle, .next-window { width: 30px; min-width: 30px; height: 30px; min-height: 30px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: transparent; color: rgba(245,247,249,.72); cursor: pointer; }
  .overlay-drag-handle { position: absolute; top: 6px; left: 50%; z-index: 3; transform: translateX(-50%); cursor: grab; }
  .overlay-drag-handle:hover, .next-window:hover { color: white; background: rgba(255,255,255,.09); }
  .overlay-drag-handle svg { width: 17px; height: 8px; fill: currentColor; pointer-events: none; }
  .meter-toolbar { min-height: 32px; display: flex; align-items: center; justify-content: flex-end; }
  .toolbar-tail { display: flex; align-items: center; gap: 1px; }
  .next-window svg { width: 17px; height: 17px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .ranked { padding: 0; }
  .player-list { display: grid; }
  .player-row { position: relative; min-height: 36px; display: flex; align-items: center; gap: 6px; padding: 1px 2px; }
  .player-row.is-active::before { content: ""; position: absolute; top: 6px; bottom: 6px; left: -2px; width: 2px; border-radius: 999px; background: var(--turn-accent); box-shadow: 0 0 5px rgba(82,201,239,.78); }
  .player-row.is-active::after { content: ""; position: absolute; top: 50%; left: 0; width: 0; height: 0; border-top: 4px solid transparent; border-bottom: 4px solid transparent; border-left: 5px solid var(--turn-accent); filter: drop-shadow(0 0 3px rgba(82,201,239,.72)); transform: translateY(-50%); }
  .player-row.is-active .class-face, .player-row.is-active .class-fallback { position: relative; z-index: 1; border-radius: 50%; box-shadow: 0 0 0 2px var(--turn-accent), 0 0 6px rgba(82,201,239,.72); }
  .player-row.is-active .metric-grid { border-radius: 5px; box-shadow: 0 0 0 1px rgba(164,236,255,.9), 0 0 6px rgba(82,201,239,.58); }
  .class-face, .class-fallback { width: 30px; height: 30px; flex: 0 0 30px; }
  .class-face { object-fit: contain; }
  .class-fallback { display: grid; place-items: center; border-radius: 50%; background: rgba(255,255,255,.14); color: white; font-weight: 700; font-size: 12px; }
  .class-fallback[hidden] { display: none; }
  .player-name { width: 86px; min-width: 0; overflow: hidden; color: white; font-size: 12px; line-height: 1; text-overflow: ellipsis; white-space: nowrap; }
  .metric-grid { min-width: 0; flex: 1; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px 7px; padding: 1px; }
  .metric-item { min-width: 0; display: grid; grid-template-columns: 14px minmax(0, 1fr); align-items: center; gap: 2px; }
  .metric-icon { width: 13px; height: 13px; display: block; object-fit: contain; }
  .bar { position: relative; height: 14px; overflow: hidden; border-radius: 4px; background: color-mix(in srgb, var(--metric-color) 17%, rgba(255,255,255,.075)); }
  .bar-fill { position: absolute; inset: 0 auto 0 0; width: var(--value); height: 100%; border-radius: 999px; background: var(--metric-color); transition: width 160ms ease, background-color 120ms ease; }
  .bar-value { position: absolute; top: 50%; right: 3px; z-index: 1; transform: translateY(-50%); color: white; font-size: 10px; line-height: 1; font-variant-numeric: tabular-nums; text-shadow: 0 1px 2px rgba(0,0,0,.9); }
  .empty-state { min-height: 52px; display: flex; align-items: center; justify-content: center; gap: 8px; padding: 8px; color: rgba(245,247,249,.72); font-size: 12px; }
  .state-dot { width: 7px; height: 7px; flex: 0 0 7px; border-radius: 50%; background: rgba(245,247,249,.55); }
  .state-dot.warn { background: #d6a441; }
  .state-dot.error { background: #e34b3d; }
  @media (prefers-reduced-motion: reduce) { * { transition-duration: .01ms !important; } }
</style>
