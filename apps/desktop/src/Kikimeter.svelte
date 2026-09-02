<script lang="ts">
  import { onMount } from "svelte";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    getKikimeterState,
    nudgeKikimeter,
    resetKikimeter,
    setKikimeterAlwaysOnTop,
    setKikimeterClickThrough,
    setKikimeterExpanded,
    setKikimeterLogPath,
    setKikimeterMetric,
    setKikimeterOpacity,
    setKikimeterPaused,
    setKikimeterScale,
    setKikimeterVisible,
  } from "$lib/api";
  import {
    applyAuthoritativeMutation,
    classAsset,
    keyboardNudge,
    KIKIMETER_METRICS,
    metricValue,
    percentOfMax,
    rankPlayers,
  } from "$lib/kikimeter";
  import type { KikimeterMetric, KikimeterStatePayload } from "$lib/types";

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
    log_path: null,
    log_healthy: false,
    error: null,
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
        { name: "Nim-Aster", breed: 8, player_id: 101, damage_dealt: 48210, damage_received: 9640, healing: 1280, shields: 6200 },
        { name: "Fae-Lin", breed: 7, player_id: 102, damage_dealt: 36140, damage_received: 12880, healing: 8420, shields: 2400 },
        { name: "Rook", breed: 1, player_id: 103, damage_dealt: 21980, damage_received: 15110, healing: 520, shields: 9800 },
      ],
    },
  };

  let state = demoMode ? demoState : emptyState;
  let optionsOpen = false;
  let logPathDraft = state.log_path ?? "";
  let busy = false;
  let localError = "";
  let formatter = new Intl.NumberFormat("en-US");

  $: selectedMetric = state.config.selected_metric;
  $: selectedDefinition = KIKIMETER_METRICS.find((metric) => metric.id === selectedMetric) ?? KIKIMETER_METRICS[0];
  $: rankedPlayers = state.error ? [] : rankPlayers(state.snapshot.players, selectedMetric);
  $: maximumValue = Math.max(0, ...rankedPlayers.map((player) => metricValue(player, selectedMetric)));
  $: statusText = getStatusText(state);

  onMount(() => {
    if (demoMode) return;
    let unlisten: UnlistenFn | undefined;
    void (async () => {
      let listening = false;
      try {
        unlisten = await listen<KikimeterStatePayload>("kikimeter_snapshot", (event) => {
          state = event.payload;
          localError = "";
          if (!optionsOpen) logPathDraft = state.log_path ?? "";
        });
        listening = true;
      } catch (error) {
        localError = String(error);
      }
      try {
        state = await getKikimeterState();
        if (listening) localError = "";
        logPathDraft = state.log_path ?? "";
      } catch (error) {
        localError = String(error);
      }
    })();
    return () => unlisten?.();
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
    busy = true;
    localError = "";
    const result = await applyAuthoritativeMutation(action, getKikimeterState);
    if (result.value !== null) {
      state = result.value;
      logPathDraft = state.log_path ?? "";
    } else {
      state = { ...state, config: { ...state.config } };
    }
    localError = result.error ?? "";
    busy = false;
  }

  async function toggleOptions() {
    const next = !optionsOpen;
    if (demoMode) {
      optionsOpen = next;
      return;
    }
    try {
      await setKikimeterExpanded(next);
      optionsOpen = next;
      localError = "";
    } catch (error) {
      localError = String(error);
    }
  }

  async function closeOptions(): Promise<boolean> {
    if (!optionsOpen) return true;
    if (demoMode) {
      optionsOpen = false;
      return true;
    }
    try {
      await setKikimeterExpanded(false);
      optionsOpen = false;
      localError = "";
      return true;
    } catch (error) {
      localError = String(error);
      return false;
    }
  }

  function chooseMetric(metric: KikimeterMetric) {
    if (demoMode) {
      state = { ...state, config: { ...state.config, selected_metric: metric } };
      return;
    }
    void run(() => setKikimeterMetric(metric));
  }

  function previewOpacity(event: Event) {
    const opacity = Number((event.currentTarget as HTMLInputElement).value);
    state = { ...state, config: { ...state.config, opacity } };
  }

  function previewScale(event: Event) {
    const scale = Number((event.currentTarget as HTMLInputElement).value);
    state = { ...state, config: { ...state.config, scale } };
  }

  function checkboxValue(event: Event) {
    return (event.currentTarget as HTMLInputElement).checked;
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

  async function saveLogPath() {
    await run(() => setKikimeterLogPath(logPathDraft.trim() || null));
  }

  async function enableClickThrough(enabled: boolean) {
    if (demoMode) {
      state = { ...state, config: { ...state.config, click_through: enabled } };
      return;
    }
    if (enabled && !(await closeOptions())) return;
    await run(() => setKikimeterClickThrough(enabled));
  }

  async function updateAlwaysOnTop(enabled: boolean) {
    if (demoMode) {
      state = { ...state, config: { ...state.config, always_on_top: enabled } };
      return;
    }
    await run(() => setKikimeterAlwaysOnTop(enabled));
  }

  function imageFailed(event: Event) {
    (event.currentTarget as HTMLImageElement).hidden = true;
    const fallback = (event.currentTarget as HTMLElement).nextElementSibling;
    if (fallback instanceof HTMLElement) fallback.hidden = false;
  }
</script>

<svelte:window on:keydown={(event) => event.key === "Escape" && void closeOptions()} />

<div
  class="kikimeter-root"
  style={`--overlay-scale:${state.config.scale / 100};--overlay-opacity:${state.config.opacity / 100};--meter-color:${selectedDefinition.color}`}
>
  <section
    class="meter-overlay"
    class:is-paused={state.snapshot.status === "paused"}
    data-selected-metric={selectedMetric}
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
      <nav class="metric-icon-rail" aria-label="Metric mode">
        {#each KIKIMETER_METRICS as metric}
          <button
            type="button"
            aria-label={metric.label}
            title={metric.label}
            aria-pressed={metric.id === selectedMetric}
            on:click={() => chooseMetric(metric.id)}
          >
            <img src={metric.icon} alt="" />
          </button>
        {/each}
      </nav>
      <div class="toolbar-tail">
        {#if state.error || localError || (state.snapshot.status !== "active" && state.snapshot.status !== "waiting")}
          <span class:warn={state.snapshot.status === "paused" || state.snapshot.partial} class:error={Boolean(state.error || localError)} class="state-dot" title={statusText}><span class="sr-only">{statusText}</span></span>
        {/if}
        <button class="overlay-options" type="button" aria-label="Encounter options" title="Encounter options" aria-expanded={optionsOpen} on:click={() => void toggleOptions()}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/></svg>
        </button>
      </div>
    </div>

    <span class="sr-only" aria-live="polite">{statusText}</span>
    <section class="ranked">
      <h2 class="sr-only">{selectedDefinition.label}</h2>
      {#if rankedPlayers.length}
        <div class="player-list">
          {#each rankedPlayers as player, index (player.player_id ?? player.name)}
            {@const value = metricValue(player, selectedMetric)}
            {@const portrait = classAsset(player.breed)}
            <div class="player-row" aria-current={index === 0 ? "true" : undefined}>
              {#if portrait}
                <img class="class-face" src={portrait} alt="" on:error={imageFailed} />
                <span class="class-fallback" hidden aria-hidden="true">{player.name.slice(0, 1)}</span>
              {:else}
                <span class="class-fallback" aria-hidden="true">{player.name.slice(0, 1)}</span>
              {/if}
              <div class="person">
                <div class="bar">
                  <span class="bar-fill" style={`--value:${percentOfMax(value, maximumValue)}%`}></span>
                  <strong class="bar-name">{player.name}</strong>
                  <strong class="bar-value">{formatter.format(value)}</strong>
                </div>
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

  {#if optionsOpen}
    <section class="options-panel" aria-label="Encounter options">
      <div class="options-heading">
        <div>
          <p class="eyebrow">Kikimeter details</p>
          <h2>Encounter options</h2>
        </div>
        <button class="close-button" type="button" aria-label="Close encounter options" on:click={() => void closeOptions()}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m7 7 10 10M17 7 7 17"/></svg>
        </button>
      </div>
      <p class="caption">Combat data stays on this device.</p>

      <div class="option-actions">
        <button type="button" disabled={busy} on:click={() => void run(() => setKikimeterPaused(state.snapshot.status !== "paused"))}>
          {state.snapshot.status === "paused" ? "Resume" : "Pause"}
        </button>
        <button type="button" disabled={busy} on:click={() => void run(resetKikimeter)}>Reset encounter</button>
      </div>

      <div class="configuration">
        <label class="native-check"><input type="checkbox" checked={state.config.always_on_top} aria-label="Keep overlay above Wakfu" on:change={(event) => void updateAlwaysOnTop(checkboxValue(event))} /><span><strong>Keep overlay above Wakfu</strong><small>Window preference</small></span></label>
        <label class="native-check"><input type="checkbox" checked={state.config.click_through} aria-label="Click through overlay" on:change={(event) => void enableClickThrough(checkboxValue(event))} /><span><strong>Click through overlay</strong><small>The move handle remains available</small></span></label>
        <label class="range-control" for="kikimeter-opacity"><span><strong>Overlay opacity</strong><output>{state.config.opacity}%</output></span><input id="kikimeter-opacity" type="range" min="0" max="100" step="1" value={state.config.opacity} on:input={previewOpacity} on:change={() => void run(() => setKikimeterOpacity(state.config.opacity))} /></label>
        <label class="range-control" for="kikimeter-scale"><span><strong>Overlay size</strong><output>{state.config.scale}%</output></span><input id="kikimeter-scale" type="range" min="60" max="140" step="5" value={state.config.scale} on:input={previewScale} on:change={() => void run(() => setKikimeterScale(state.config.scale))} /></label>
        <label class="log-control" for="kikimeter-log"><span><strong>Combat log</strong><small>Leave empty for automatic discovery</small></span><div><input id="kikimeter-log" type="text" bind:value={logPathDraft} placeholder="Automatic" /><button type="button" disabled={busy} on:click={() => void saveLogPath()}>Apply</button></div></label>
      </div>

      <div class="options-footer">
        <span class="source-status"><span class:error={Boolean(state.error || localError)} class:healthy={state.log_healthy}></span>{state.log_healthy ? "Log connected" : "Log not found"}</span>
        <button type="button" class="hide-button" on:click={() => void run(() => setKikimeterVisible(false))}>Hide overlay</button>
      </div>
    </section>
  {/if}
</div>

<style>
  :global(*) { box-sizing: border-box; }
  :global(body) { margin: 0; overflow: hidden; background: transparent; }
  button, input { font: inherit; }
  button:focus-visible, input:focus-visible { outline: 2px solid rgba(255,255,255,.72); outline-offset: 2px; }
  .sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0,0,0,0); white-space: nowrap; border: 0; }
  .kikimeter-root { position: relative; width: 420px; min-height: 145px; transform: scale(var(--overlay-scale)); transform-origin: top left; color: rgba(255,255,255,.98); font: 14px/1.35 Inter, ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
  .meter-overlay { position: relative; width: 420px; padding: 5px 7px 7px; border-radius: 9px; background: rgba(29,30,34,var(--overlay-opacity)); box-shadow: 0 4px 16px rgba(0,0,0,.2); }
  .meter-overlay.is-paused { filter: saturate(.65); }
  .overlay-drag-handle, .metric-icon-rail button, .overlay-options, .close-button { width: 30px; min-width: 30px; height: 30px; min-height: 30px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: transparent; color: rgba(245,247,249,.72); cursor: pointer; }
  .overlay-drag-handle { position: absolute; top: 6px; left: 50%; z-index: 3; transform: translateX(-50%); cursor: grab; }
  .overlay-drag-handle:hover, .metric-icon-rail button:hover, .overlay-options:hover, .close-button:hover { color: white; background: rgba(255,255,255,.09); }
  .overlay-drag-handle svg { width: 17px; height: 8px; fill: currentColor; pointer-events: none; }
  .meter-toolbar { min-height: 32px; display: flex; align-items: center; justify-content: space-between; }
  .metric-icon-rail { display: flex; align-items: center; gap: 2px; }
  .metric-icon-rail button[aria-pressed="true"] { color: white; background: rgba(255,255,255,.14); box-shadow: inset 0 -2px var(--meter-color); }
  .metric-icon-rail img { width: 22px; height: 22px; display: block; }
  .toolbar-tail { display: flex; align-items: center; gap: 1px; }
  .overlay-options { opacity: 0; transition: opacity 120ms ease; }
  .meter-overlay:hover .overlay-options, .meter-overlay:focus-within .overlay-options { opacity: 1; }
  .overlay-options svg { width: 17px; height: 17px; fill: currentColor; }
  .ranked { padding: 0; }
  .player-list { display: grid; }
  .player-row { min-height: 32px; display: flex; align-items: center; gap: 6px; padding: 1px 2px; }
  .class-face, .class-fallback { width: 30px; height: 30px; flex: 0 0 30px; }
  .class-face { object-fit: contain; }
  .class-fallback { display: grid; place-items: center; border-radius: 50%; background: rgba(255,255,255,.14); color: white; font-weight: 700; font-size: 12px; }
  .class-fallback[hidden] { display: none; }
  .person { min-width: 0; flex: 1; }
  .bar { position: relative; height: 28px; overflow: hidden; border-radius: 999px; background: color-mix(in srgb, var(--meter-color) 24%, rgba(255,255,255,.08)); }
  .bar-fill { position: absolute; inset: 0 auto 0 0; width: var(--value); height: 100%; border-radius: 999px; background: var(--meter-color); transition: width 160ms ease, background-color 120ms ease; }
  .bar-name, .bar-value { position: absolute; top: 50%; z-index: 1; transform: translateY(-50%); color: white; font-size: 12px; line-height: 1; text-shadow: 0 1px 2px rgba(0,0,0,.75); }
  .bar-name { left: 8px; max-width: calc(100% - 82px); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar-value { right: 8px; font-variant-numeric: tabular-nums; }
  .empty-state { min-height: 52px; display: flex; align-items: center; justify-content: center; gap: 8px; padding: 8px; color: rgba(245,247,249,.72); font-size: 12px; }
  .state-dot { width: 7px; height: 7px; flex: 0 0 7px; border-radius: 50%; background: rgba(245,247,249,.55); }
  .state-dot.warn { background: #d6a441; }
  .state-dot.error { background: #e34b3d; }
  .options-panel { position: absolute; top: 42px; right: 7px; z-index: 10; width: 406px; padding: 16px; border: 1px solid rgba(255,255,255,.14); border-radius: 10px; background: rgba(29,30,34,.96); box-shadow: 0 14px 38px rgba(0,0,0,.3); }
  .options-heading { display: flex; align-items: flex-start; justify-content: space-between; }
  .eyebrow { margin: 0 0 2px; color: rgba(245,247,249,.62); font-size: 11px; text-transform: uppercase; letter-spacing: .06em; }
  .options-heading h2 { margin: 0; font-size: 17px; }
  .caption { margin: 6px 0 12px; color: rgba(245,247,249,.62); font-size: 12px; }
  .close-button svg { width: 17px; height: 17px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; }
  .option-actions { display: flex; gap: 8px; padding: 0 0 12px; }
  .option-actions button, .log-control button, .hide-button { min-height: 32px; padding: 0 10px; border: 1px solid rgba(255,255,255,.14); border-radius: 7px; background: rgba(255,255,255,.06); color: white; cursor: pointer; }
  .option-actions button:hover, .log-control button:hover, .hide-button:hover { background: rgba(255,255,255,.11); }
  .configuration { border-top: 1px solid rgba(255,255,255,.14); }
  .native-check { display: flex; align-items: flex-start; gap: 10px; min-height: 44px; padding: 8px 0; cursor: pointer; }
  .native-check input { width: 16px; height: 16px; margin: 2px 0 0; accent-color: white; }
  .native-check strong, .native-check small, .log-control strong, .log-control small { display: block; }
  .native-check small, .log-control small { margin-top: 2px; color: rgba(245,247,249,.62); }
  .range-control, .log-control { display: grid; gap: 7px; padding: 10px 0 12px; border-top: 1px solid rgba(255,255,255,.14); }
  .range-control > span { display: flex; justify-content: space-between; gap: 16px; }
  .range-control output { color: rgba(245,247,249,.62); font-variant-numeric: tabular-nums; }
  .range-control input { width: 100%; min-height: 24px; margin: 0; accent-color: white; }
  .log-control > div { display: flex; gap: 7px; }
  .log-control input { min-width: 0; flex: 1; height: 32px; padding: 0 9px; border: 1px solid rgba(255,255,255,.14); border-radius: 7px; background: rgba(0,0,0,.22); color: white; }
  .options-footer { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding-top: 10px; border-top: 1px solid rgba(255,255,255,.14); }
  .source-status { display: flex; align-items: center; gap: 7px; color: rgba(245,247,249,.62); font-size: 12px; }
  .source-status > span { width: 7px; height: 7px; border-radius: 50%; background: rgba(245,247,249,.5); }
  .source-status > span.healthy { background: #43b36b; }
  .source-status > span.error { background: #e34b3d; }
  .hide-button { border-color: transparent; background: transparent; color: rgba(245,247,249,.72); }
  @media (hover: none) { .overlay-options { opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { * { transition-duration: .01ms !important; } }
</style>
