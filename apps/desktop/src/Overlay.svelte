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
    UserConfig,
  } from "$lib/types";

  let currentName = "En attente…";
  let isFocused = false;
  let windowStates: {
    name: string;
    pass: boolean;
    fight: boolean;
    lastCheck: number;
    similarity?: number;
    pass_preview_rgba?: number[] | null;
    pass_preview_width?: number | null;
    pass_preview_height?: number | null;
    accepted_name?: string | null;
    raw_name?: string | null;
    raw_confirmed?: boolean;
    confirm_count?: number;
  }[] = [];
  let now = Date.now();
  let flashTimer: ReturnType<typeof setTimeout> | null = null;
  let showPassPreview = true;
  let showPassSimilarity = true;
  let showCheckFlash = true;
  let showFightFlag = true;
  let showPassFlag = true;
  let showNameOcr = true;
  let showOcrDebug = false;
  let showDetails = false;
  let ocrConfirmations = 5;

  function drawPreview(
    canvas: HTMLCanvasElement | null,
    win: {
      pass_preview_rgba?: number[] | null;
      pass_preview_width?: number | null;
      pass_preview_height?: number | null;
    }
  ) {
    if (
      !canvas ||
      !win.pass_preview_rgba ||
      !win.pass_preview_width ||
      !win.pass_preview_height
    ) {
      return;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const imgData = new ImageData(
      new Uint8ClampedArray(win.pass_preview_rgba),
      win.pass_preview_width,
      win.pass_preview_height
    );
    ctx.putImageData(imgData, 0, 0);
  }

  function preview(
    node: HTMLCanvasElement,
    win: {
      pass_preview_rgba?: number[] | null;
      pass_preview_width?: number | null;
      pass_preview_height?: number | null;
    }
  ) {
    drawPreview(node, win);
    return {
      update(next: typeof win) {
        drawPreview(node, next);
      },
    };
  }

  onMount(() => {
    enter([notification], { y: 10, duration: .35 });
    appWindow.isFocused().then((focused) => {
      isFocused = focused;
    });

    let configReceived = false;
    function applyConfig(config: UserConfig) {
      const ov = config.overlay ?? {};
      showDetails = config.aux_window?.visible ?? false;
      showPassPreview = ov.show_pass_preview ?? true;
      showPassSimilarity = ov.show_pass_similarity ?? true;
      showCheckFlash = ov.show_check_flash ?? true;
      showFightFlag = ov.show_fight_flag ?? true;
      showPassFlag = ov.show_pass_flag ?? true;
      showNameOcr = ov.show_name_ocr ?? true;
      showOcrDebug = ov.show_ocr_debug ?? false;
      const det = config.detection;
      ocrConfirmations = det?.ocr_confirmations ?? 5;
    }
    void listen<UserConfig>("config_updated", (event) => { configReceived = true; applyConfig(event.payload); });
    void loadInitialState().then(value => { if (!configReceived) applyConfig(value.config); }).catch(() => {});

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
      const checkedAt = Date.now();
      windowStates = event.payload.runtime.windows.slice(0, 2).map((w) => {
        const acceptedName = w.detection.name_ocr_text;
        const rawName = (w.detection as any).raw_name_ocr_text;
        const rawConfirmed = Boolean(
          (w.detection as any).raw_name_ocr_confirmed
        );
        const confirmCount = (w.detection as any).raw_name_ocr_count ?? 0;
        // Debug log so we can inspect OCR results in the console.
        console.log(
          "[Overlay][OCR]",
          w.character_name || w.title,
          "accepted=",
          acceptedName ?? "<empty>",
          "raw=",
          rawName ?? "<empty>",
          "confirmed=",
          rawConfirmed,
          "count=",
          confirmCount
        );
        return {
          name: w.character_name || w.title,
          pass: w.detection.timeline_pass,
          fight: w.detection.in_fight,
          lastCheck: checkedAt,
          similarity: (w.detection as any).pass_similarity,
          pass_preview_rgba: w.detection.pass_preview_rgba,
          pass_preview_width: w.detection.pass_preview_width,
          pass_preview_height: w.detection.pass_preview_height,
          accepted_name: acceptedName,
          raw_name: rawName,
          raw_confirmed: rawConfirmed,
          confirm_count: confirmCount,
        };
      });
      now = checkedAt;
      if (flashTimer) clearTimeout(flashTimer);
      flashTimer = setTimeout(() => {
        now = Date.now();
      }, 180);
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
      if (flashTimer) clearTimeout(flashTimer);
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
    {#if showDetails && windowStates.length}
      <div class="mt-2 space-y-1 text-[11px] text-muted-foreground">
        <p>Détails techniques</p>
        {#each windowStates as win}
          <div
            class="flex flex-wrap items-center justify-between gap-1 rounded-md bg-black/20 px-2 py-1"
          >
            <div class="flex items-center gap-2">
              {#if showCheckFlash}
                <span class={`h-2 w-2 rounded-full ${win.pass ? "bg-emerald-400" : "bg-gray-400"}`} />
              {/if}
              <span class="truncate pr-2 text-foreground"
                >{win.name.slice(0, 15)}</span
              >
            </div>
            <div class="flex flex-wrap items-center gap-1">
              {#if showFightFlag}
                <span
                  class={`rounded px-1 ${win.fight ? "bg-emerald-500/30 text-emerald-100" : "bg-gray-600/40 text-gray-200"}`}
                >
                  {win.fight ? "En combat" : "Hors combat"}
                </span>
              {/if}
              {#if showPassFlag}
                <span
                  class={`rounded px-1 ${win.pass ? "bg-amber-500/40 text-amber-100" : "bg-gray-600/40 text-gray-200"}`}
                >
                  {win.pass ? "À jouer" : "En attente"}
                </span>
              {/if}
              {#if showPassSimilarity && win.similarity !== undefined}
                <span class="rounded px-1 text-[11px] text-muted-foreground">
                  Ressemblance {(win.similarity ?? 0).toFixed(2).replace(".", ",")}
                </span>
              {/if}
              {#if showOcrDebug && win.raw_name && !win.raw_confirmed}
                <span class="rounded px-1 text-[11px] text-muted-foreground">
                  Confirmations : {win.confirm_count ?? 0}/{ocrConfirmations}
                </span>
              {/if}
              {#if showNameOcr && (win.accepted_name || win.raw_name)}
                {#if win.accepted_name}
                  <span
                    class="rounded px-1 text-[11px] text-foreground bg-white/10"
                  >
                    Nom lu : {win.accepted_name}
                  </span>
                {/if}
                {#if win.raw_name && win.raw_name !== win.accepted_name}
                  <span
                    class={`rounded px-1 text-[11px] ${
                      win.raw_confirmed
                        ? "bg-emerald-500/40 text-emerald-100"
                        : "bg-red-500/40 text-red-100"
                    }`}
                  >
                    {win.accepted_name ? "Lecture brute" : "Nom lu"} : {win.raw_name}
                  </span>
                {/if}
              {/if}
              {#if showPassPreview && win.pass_preview_rgba && win.pass_preview_width && win.pass_preview_height}
                {#if win.pass_preview_rgba.length > 0}
                  <canvas
                    class="h-6 w-6 rounded border border-border/30"
                    width={win.pass_preview_width}
                    height={win.pass_preview_height}
                    use:preview={win}
                  />
                {/if}
              {/if}
            </div>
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
