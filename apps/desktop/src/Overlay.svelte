<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { appWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { focusNextWindow, loadInitialState } from "$lib/api";
  import { describeEvent } from "$lib/journal";
  import { enter } from "$lib/motion";
  let notification: HTMLElement;
  let noticeError = "";
  import type {
    RuntimeSnapshot,
    TurnEventPayload,
  } from "$lib/types";

  let currentName = "En attente…";
  let isFocused = false;
  let windowStates: RuntimeSnapshot['windows'] = [];
  function applyRuntime(runtime: RuntimeSnapshot) {
    windowStates = runtime.windows;
    currentName = runtime.windows.find(w => w.is_player_turn)?.character_name ?? "En attente…";
  }

  onMount(() => {
    enter([notification], { y: 10, duration: .35 });
    appWindow.isFocused().then((focused) => {
      isFocused = focused;
    });

    void loadInitialState().then(value => applyRuntime(value.runtime)).catch(() => {});
    let unlistenRuntime: (() => void) | null = null;
    let unlistenTurn: (() => void) | null = null;
    void listen<TurnEventPayload>("turn_event", event => {
      if (event.payload.kind === "player_turn" && event.payload.character_name) currentName = event.payload.character_name;
    }).then(fn => unlistenTurn = fn);
    void listen<{ runtime: RuntimeSnapshot }>("runtime_snapshot", event => applyRuntime(event.payload.runtime)).then(fn => unlistenRuntime = fn);

    let unlistenFocus: (() => void) | null = null;
    let unlistenBlur: (() => void) | null = null;

    appWindow
      .listen("tauri://focus", () => {
        isFocused = true;
      })
      .then((fn) => {
        unlistenFocus = fn;
      });

    appWindow
      .listen("tauri://blur", () => {
        isFocused = false;
      })
      .then((fn) => {
        unlistenBlur = fn;
      });

    return () => {
      unlistenFocus?.();
      unlistenBlur?.();
      unlistenRuntime?.();
      unlistenTurn?.();
    };
  });
</script>

<div
  class="pointer-events-none flex h-screen w-screen items-end justify-end px-4 py-4"
>
  <div
    bind:this={notification}
    class={`notification pointer-events-auto w-full rounded-2xl border p-3 shadow-2xl transition-colors ${
      isFocused
        ? "border-primary/70 bg-[rgba(11,14,22,0.96)]"
        : "border-primary/30 bg-[rgba(11,14,22,0.96)]"
    }`}
  >
    <div class="flex items-center gap-2">
      <p class="notice-title min-w-0 flex-1 truncate" title={currentName === "En attente…" ? "En attente du prochain tour" : describeEvent("player_turn", currentName)}>{currentName === "En attente…" ? "En attente du prochain tour" : describeEvent("player_turn", currentName)}</p>
      <div class="flex shrink-0 items-center gap-1">
        <button
          class="notice-button"
          on:click={() => void focusNextWindow().catch(error => noticeError = String(error))}
        >
          Fenêtre suivante
        </button>
        <div
          class="drag-handle inline-flex items-center gap-1 rounded-full bg-primary/20 px-2 py-1 text-[11px] text-primary shadow-sm"
          data-tauri-drag-region
          aria-label="Déplacer la notification"
          title="Déplacer la notification"
        >
          <span data-tauri-drag-region class="text-xs">::</span>
        </div>
      </div>
    </div>

    {#if noticeError}<p role="alert">Impossible de changer de fenêtre : {noticeError}</p>{/if}
    {#if windowStates.length}
      <div class="mt-2 space-y-1 text-[11px] text-muted-foreground">
        {#each windowStates as win (win.handle)}
          <div class="flex items-center justify-between gap-2 rounded-md bg-black/20 px-2 py-1">
            <span class="truncate text-foreground">{win.character_name || win.title}</span>
            <span>{win.is_player_turn ? "Son tour" : "En attente"} · {win.in_fight ? "En combat" : "Hors combat"}</span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .notification { position: relative; max-height: calc(100vh - 2rem); overflow-y: auto; color: #eef3fb; padding-left: 20px; }
  .notification::before { content: ""; position: absolute; inset: 0 auto 0 0; width: 7px; background: var(--dz-turn-2), #5aa9ff; }
  .notice-title { font-family: var(--font-display), sans-serif; font-size: 15px; font-weight: 700; line-height: 1.2; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .notice-button { min-width: 44px; min-height: 44px; padding: 0 10px; color: #eef3fb; background: #222b3c; border: 1px solid #53627a; border-radius: 7px; font-size: 11px; }
  .notice-button:focus-visible { outline: 2px solid white; outline-offset: 2px; }
</style>