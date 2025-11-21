<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import type { RuntimeSnapshot, TurnEventPayload } from "$lib/types";

  let currentName = "En attente…";

  onMount(async () => {
    await listen<TurnEventPayload>("turn_event", (event) => {
      if (
        event.payload.kind === "player_turn" &&
        event.payload.character_name
      ) {
        currentName = event.payload.character_name;
      }
    });

    await listen<{ runtime: RuntimeSnapshot }>("runtime_snapshot", (event) => {
      const active = event.payload.runtime.windows.find(
        (w) => w.is_player_turn
      );
      if (active) {
        currentName = active.character_name;
      }
    });
  });
</script>

<div
  class="pointer-events-none flex h-screen w-screen items-end justify-end px-4 py-4"
>
  <div
    class="pointer-events-auto w-full max-w-xs rounded-2xl border border-primary/30 bg-[rgba(6,9,15,0.9)] p-3 shadow-2xl"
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
