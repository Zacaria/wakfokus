<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { appWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { focusNextWindow } from "$lib/api";
  import type { RuntimeSnapshot, TurnEventPayload } from "$lib/types";

  let currentName = "En attente…";
  let isFocused = false;
  let windowStates: { name: string; pass: boolean; fight: boolean }[] = [];

  onMount(() => {
    appWindow.isFocused().then((focused) => {
      isFocused = focused;
    });

    listen<TurnEventPayload>("turn_event", (event) => {
      if (
        event.payload.kind === "player_turn" &&
        event.payload.character_name
      ) {
        currentName = event.payload.character_name;
      }
    });

    listen<{ runtime: RuntimeSnapshot }>("runtime_snapshot", (event) => {
      const active = event.payload.runtime.windows.find(
        (w) => w.is_player_turn
      );
      if (active) {
        currentName = active.character_name;
      }
      windowStates = event.payload.runtime.windows.slice(0, 2).map((w) => ({
        name: w.character_name || w.title,
        pass: w.detection.timeline_pass,
        fight: w.detection.in_fight,
      }));
    });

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
    };
  });
</script>

<div
  class="pointer-events-none flex h-screen w-screen items-end justify-end px-4 py-4"
>
  <div
    class={`pointer-events-auto w-full max-w-xs rounded-2xl border p-3 shadow-2xl transition-colors ${
      isFocused
        ? "border-primary/70 bg-primary/15"
        : "border-primary/30 bg-[rgba(6,9,15,0.9)]"
    }`}
  >
    <div class="flex items-center justify-between">
      <p class="mt-1 text-lg font-semibold">{currentName}</p>
      <div class="flex items-center gap-1">
        <button
          class="rounded-md bg-primary/30 px-2 py-1 text-[11px] text-primary hover:bg-primary/40"
          on:click={() => focusNextWindow()}
        >
          Next
        </button>
        <div
          class="drag-handle inline-flex items-center gap-1 rounded-full bg-primary/20 px-2 py-1 text-[11px] text-primary shadow-sm"
          data-tauri-drag-region
        >
          <span data-tauri-drag-region class="text-xs">::</span>
        </div>
      </div>
    </div>

    {#if windowStates.length}
      <div class="mt-2 space-y-1 text-[11px] text-muted-foreground">
        {#each windowStates as win}
          <div
            class="flex items-center justify-between rounded-md bg-black/20 px-2 py-1"
          >
            <span class="truncate pr-2 text-foreground">{win.name}</span>
            <div class="flex items-center gap-1">
              <span
                class={`rounded px-1 ${win.fight ? "bg-emerald-500/30 text-emerald-100" : "bg-gray-600/40 text-gray-200"}`}
              >
                Fight {win.fight ? "✓" : "·"}
              </span>
              <span
                class={`rounded px-1 ${win.pass ? "bg-amber-500/40 text-amber-100" : "bg-gray-600/40 text-gray-200"}`}
              >
                Pass {win.pass ? "✓" : "·"}
              </span>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
