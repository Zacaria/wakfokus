<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { appWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import type { RuntimeSnapshot, TurnEventPayload } from "$lib/types";

  let currentName = "En attente…";
  let isFocused = false;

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
    });

    let unlistenFocus: (() => void) | null = null;
    let unlistenBlur: (() => void) | null = null;

    appWindow.listen("tauri://focus", () => {
      isFocused = true;
    }).then((fn) => {
      unlistenFocus = fn;
    });

    appWindow.listen("tauri://blur", () => {
      isFocused = false;
    }).then((fn) => {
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
      <p class="text-xs uppercase tracking-wide text-muted-foreground">
        Fenêtre auxiliaire
      </p>
      <div
        class="drag-handle inline-flex items-center gap-1 rounded-full bg-primary/20 px-3 py-1 text-[11px] text-primary shadow-sm"
        data-tauri-drag-region
      >
        <span data-tauri-drag-region class="text-xs">::</span>
        <!-- <span data-tauri-drag-region>Déplacer</span> -->
      </div>
    </div>
    <p class="mt-2 text-lg font-semibold">{currentName}</p>
    <p class="text-xs text-muted-foreground">Nom du personnage en cours</p>
  </div>
</div>
