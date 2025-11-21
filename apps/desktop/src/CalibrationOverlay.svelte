<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
import { appWindow } from '@tauri-apps/api/window';
  import Button from '$lib/components/ui/button/Button.svelte';
  import { Toaster, toast } from '$lib/components/ui/toast';
  import { captureCalibrationRegion, getCalibrationContext, savePassRegion } from '$lib/api';
  import type { CalibrationContext, CaptureRegion, RegionCapture } from '$lib/types';

  type DragMode =
    | 'move'
    | 'left'
    | 'right'
    | 'top'
    | 'bottom'
    | 'top-left'
    | 'top-right'
    | 'bottom-left'
    | 'bottom-right';

  let context: CalibrationContext | null = null;
  let region: CaptureRegion | null = null;
  let previewUrl = '';
  let loading = true;
  let capturePending = false;
  let queuedRegion: CaptureRegion | null = null;
  let lastCapture: RegionCapture | null = null;
  let saving = false;
  let errorMessage = '';
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  let dragState:
    | {
        mode: DragMode;
        start: { x: number; y: number };
        region: CaptureRegion;
      }
    | null = null;

  const handles: { mode: DragMode; x: string; y: string; cursor: string }[] = [
    { mode: 'top-left', x: '-6px', y: '-6px', cursor: 'nwse-resize' },
    { mode: 'top-right', x: 'calc(100% - 6px)', y: '-6px', cursor: 'nesw-resize' },
    { mode: 'bottom-left', x: '-6px', y: 'calc(100% - 6px)', cursor: 'nesw-resize' },
    { mode: 'bottom-right', x: 'calc(100% - 6px)', y: 'calc(100% - 6px)', cursor: 'nwse-resize' },
    { mode: 'top', x: '50%', y: '-6px', cursor: 'ns-resize' },
    { mode: 'bottom', x: '50%', y: 'calc(100% - 6px)', cursor: 'ns-resize' },
    { mode: 'left', x: '-6px', y: '50%', cursor: 'ew-resize' },
    { mode: 'right', x: 'calc(100% - 6px)', y: '50%', cursor: 'ew-resize' },
  ];

  const pixelRatio = () => window.devicePixelRatio || 1;

  onMount(() => {
    loadContext();
    const keyHandler = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        appWindow.close();
      }
      if (event.key === 's' && (event.metaKey || event.ctrlKey)) {
        event.preventDefault();
        handleSave();
      }
    };
    window.addEventListener('keydown', keyHandler);
    return () => {
      window.removeEventListener('keydown', keyHandler);
      teardownDrag();
    };
  });

  onDestroy(() => {
    teardownDrag();
  });

  async function loadContext() {
    loading = true;
    errorMessage = '';
    try {
      const snapshot = await getCalibrationContext();
      context = snapshot;
      region = snapshot.region;
      if (region) {
        schedulePreview(region);
      }
    } catch (err) {
      errorMessage = `Aucune fenêtre Wakfu détectée (${String(err)})`;
      toast({ title: errorMessage, variant: 'error' });
    } finally {
      loading = false;
    }
  }

  function clampRegion(next: CaptureRegion): CaptureRegion {
    if (!context) return next;
    const bounds = context.window.bounds;
    const width = Math.min(Math.max(1, Math.round(next.width)), bounds.width);
    const height = Math.min(Math.max(1, Math.round(next.height)), bounds.height);
    const maxX = Math.max(0, bounds.width - width);
    const maxY = Math.max(0, bounds.height - height);
    return {
      x: Math.min(Math.max(0, Math.round(next.x)), maxX),
      y: Math.min(Math.max(0, Math.round(next.y)), maxY),
      width,
      height,
    };
  }

  function updateRegion(next: CaptureRegion) {
    region = clampRegion(next);
    schedulePreview(region);
  }

  function schedulePreview(next: CaptureRegion) {
    queuedRegion = next;
    if (previewTimer) return;
    previewTimer = setTimeout(() => {
      previewTimer = null;
      refreshPreview();
    }, 120);
  }

  async function refreshPreview() {
    if (!context || (!region && !queuedRegion)) return;
    if (capturePending) return;
    const target = queuedRegion ?? region;
    if (!target) {
      capturePending = false;
      return;
    }
    queuedRegion = null;
    capturePending = true;
    try {
      const capture = await captureCalibrationRegion(context.window.handle, target);
      lastCapture = capture;
      previewUrl = buildPreviewUrl(capture);
    } catch (err) {
      toast({ title: `Impossible de capturer la zone: ${String(err)}`, variant: 'error' });
    } finally {
      capturePending = false;
      if (queuedRegion) {
        refreshPreview();
      }
    }
  }

  function buildPreviewUrl(capture: RegionCapture) {
    const canvas = document.createElement('canvas');
    canvas.width = capture.width;
    canvas.height = capture.height;
    const ctx = canvas.getContext('2d');
    if (!ctx) return '';
    const buffer = new Uint8ClampedArray(capture.rgba);
    const image = new ImageData(buffer, capture.width, capture.height);
    ctx.putImageData(image, 0, 0);
    return canvas.toDataURL();
  }

  function startDrag(event: PointerEvent, mode: DragMode) {
    if (!region) return;
    event.preventDefault();
    dragState = {
      mode,
      start: { x: event.clientX, y: event.clientY },
      region: { ...region },
    };
    window.addEventListener('pointermove', handleDragMove);
    window.addEventListener('pointerup', endDrag);
  }

  function handleDragMove(event: PointerEvent) {
    if (!dragState || !region) return;
    event.preventDefault();
    const scale = pixelRatio();
    const dx = (event.clientX - dragState.start.x) * scale;
    const dy = (event.clientY - dragState.start.y) * scale;
    const next: CaptureRegion = { ...dragState.region };

    switch (dragState.mode) {
      case 'move':
        next.x += dx;
        next.y += dy;
        break;
      case 'right':
        next.width += dx;
        break;
      case 'left':
        next.x += dx;
        next.width -= dx;
        break;
      case 'bottom':
        next.height += dy;
        break;
      case 'top':
        next.y += dy;
        next.height -= dy;
        break;
      case 'top-left':
        next.x += dx;
        next.y += dy;
        next.width -= dx;
        next.height -= dy;
        break;
      case 'top-right':
        next.y += dy;
        next.width += dx;
        next.height -= dy;
        break;
      case 'bottom-left':
        next.x += dx;
        next.width -= dx;
        next.height += dy;
        break;
      case 'bottom-right':
        next.width += dx;
        next.height += dy;
        break;
    }

    updateRegion(next);
  }

  function endDrag() {
    teardownDrag();
  }

  function teardownDrag() {
    window.removeEventListener('pointermove', handleDragMove);
    window.removeEventListener('pointerup', endDrag);
    dragState = null;
  }

  function formatRegion(value: CaptureRegion | null) {
    if (!value) return 'Région par défaut (calcul auto)';
    return `x:${value.x}, y:${value.y}, w:${value.width}, h:${value.height}`;
  }

  function extractTopColors(capture: RegionCapture | null): [number, number, number][] {
    if (!capture || capture.rgba.length === 0) return [];
    const counts = new Map<string, number>();
    const data = capture.rgba;
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      const a = data[i + 3];
      if (a === 0) continue;
      const key = `${r},${g},${b}`;
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    const sorted = Array.from(counts.entries()).sort((a, b) => b[1] - a[1]);
    return sorted.slice(0, 2).map(([key]) => key.split(',').map((v) => Number(v)) as [number, number, number]);
  }

  function inputNumber(event: Event): number {
    const target = event.target as HTMLInputElement;
    return Number(target.value);
  }

  async function copyValues() {
    if (!region) return;
    const text = `${region.x},${region.y},${region.width},${region.height}`;
    try {
      await navigator.clipboard.writeText(text);
      toast({ title: 'Valeurs copiées', description: text });
    } catch (err) {
      toast({ title: `Impossible de copier: ${String(err)}`, variant: 'error' });
    }
  }

  async function handleSave() {
    if (!region) return;
    saving = true;
    try {
      const colors = extractTopColors(lastCapture);
      await savePassRegion(region, colors.length ? colors : null);
      toast({ title: 'Région PASS sauvegardée', description: formatRegion(region) });
    } catch (err) {
      toast({ title: `Sauvegarde impossible: ${String(err)}`, variant: 'error' });
    } finally {
      saving = false;
    }
  }

  async function handleReset() {
    saving = true;
    try {
      await savePassRegion(null, null);
      await loadContext();
      toast({ title: 'Région PASS réinitialisée' });
    } catch (err) {
      toast({ title: `Réinitialisation impossible: ${String(err)}`, variant: 'error' });
    } finally {
      saving = false;
    }
  }

  $: windowBox =
    context && !loading
      ? {
          left: context.window.bounds.x / pixelRatio(),
          top: context.window.bounds.y / pixelRatio(),
          width: context.window.bounds.width / pixelRatio(),
          height: context.window.bounds.height / pixelRatio(),
        }
      : null;

  $: selectionBox =
    context && region
      ? {
          left: (context.window.bounds.x + region.x) / pixelRatio(),
          top: (context.window.bounds.y + region.y) / pixelRatio(),
          width: region.width / pixelRatio(),
          height: region.height / pixelRatio(),
        }
      : null;
</script>

<div class="relative fixed inset-0 h-screen w-screen overflow-hidden bg-transparent text-foreground">
  {#if windowBox}
    <div
      class="absolute rounded-xl border border-primary/30 bg-primary/5 shadow-[0_0_0_1px_rgba(255,189,104,0.15)]"
      style={`left:${windowBox.left}px;top:${windowBox.top}px;width:${windowBox.width}px;height:${windowBox.height}px;`}
    />
  {/if}

  {#if selectionBox}
    <div
      class="absolute cursor-move"
      style={`left:${selectionBox.left}px;top:${selectionBox.top}px;width:${selectionBox.width}px;height:${selectionBox.height}px;`}
      on:pointerdown={(event) => startDrag(event, 'move')}
    >
      <div class="absolute inset-0 rounded-lg border-2 border-primary/80 bg-primary/15 shadow-[0_0_0_1px_rgba(0,0,0,0.45)]" />
      {#each handles as handle}
        <span
          class="absolute h-3 w-3 rounded-sm bg-primary"
          style={`left:${handle.x};top:${handle.y};transform:translate(-50%,-50%);cursor:${handle.cursor};`}
          on:pointerdown={(event) => startDrag(event, handle.mode)}
        />
      {/each}
    </div>
  {/if}

  <div class="absolute right-4 top-4 w-[360px] rounded-2xl border border-border/60 bg-[rgba(10,12,20,0.92)] p-4 shadow-[0_20px_80px_rgba(0,0,0,0.55)] backdrop-blur-sm">
    <div class="flex items-start justify-between gap-3">
      <div>
        <p class="text-sm font-semibold">Calibrer la zone PASS</p>
        <p class="text-xs text-muted-foreground">Glissez le cadre sur l'icône PASS puis sauvegardez.</p>
        {#if context}
          <p class="mt-1 text-[11px] text-muted-foreground">Fenêtre: {context.window.title}</p>
        {/if}
      </div>
      <Button size="sm" variant="ghost" on:click={() => appWindow.close()}>Fermer</Button>
    </div>

    {#if errorMessage}
      <p class="mt-3 rounded-md border border-destructive/40 bg-destructive/10 p-2 text-xs text-destructive">{errorMessage}</p>
    {/if}

    <div class="mt-3 space-y-2">
      <p class="text-xs uppercase tracking-wide text-muted-foreground">Coordonnées</p>
      <div class="grid grid-cols-2 gap-2">
        <label class="space-y-1 text-[11px] uppercase text-muted-foreground">
          <span>X</span>
          <input
            class="w-full rounded-lg border border-border/50 bg-black/30 px-3 py-2 text-sm"
            type="number"
            value={region ? region.x : ''}
            on:input={(event) => {
              if (!region) return;
              updateRegion({ ...region, x: inputNumber(event) });
            }}
          />
        </label>
        <label class="space-y-1 text-[11px] uppercase text-muted-foreground">
          <span>Y</span>
          <input
            class="w-full rounded-lg border border-border/50 bg-black/30 px-3 py-2 text-sm"
            type="number"
            value={region ? region.y : ''}
            on:input={(event) => {
              if (!region) return;
              updateRegion({ ...region, y: inputNumber(event) });
            }}
          />
        </label>
        <label class="space-y-1 text-[11px] uppercase text-muted-foreground">
          <span>Largeur</span>
          <input
            class="w-full rounded-lg border border-border/50 bg-black/30 px-3 py-2 text-sm"
            type="number"
            min="1"
            value={region ? region.width : ''}
            on:input={(event) => {
              if (!region) return;
              updateRegion({ ...region, width: inputNumber(event) });
            }}
          />
        </label>
        <label class="space-y-1 text-[11px] uppercase text-muted-foreground">
          <span>Hauteur</span>
          <input
            class="w-full rounded-lg border border-border/50 bg-black/30 px-3 py-2 text-sm"
            type="number"
            min="1"
            value={region ? region.height : ''}
            on:input={(event) => {
              if (!region) return;
              updateRegion({ ...region, height: inputNumber(event) });
            }}
          />
        </label>
      </div>
      <p class="text-[11px] text-muted-foreground">{formatRegion(region)}</p>
    </div>

    <div class="mt-4 space-y-2">
      <div class="flex items-center justify-between">
        <p class="text-xs uppercase tracking-wide text-muted-foreground">Aperçu</p>
        {#if capturePending}
          <span class="text-[11px] text-muted-foreground">Capture…</span>
        {/if}
      </div>
      <div class="flex h-32 items-center justify-center overflow-hidden rounded-xl border border-border/40 bg-black/40">
        {#if previewUrl}
          <img src={previewUrl} alt="Aperçu capture" class="h-full w-full object-contain" />
        {:else if loading}
          <p class="text-xs text-muted-foreground">Chargement…</p>
        {:else}
          <p class="text-xs text-muted-foreground">Déplacez le cadre pour générer un aperçu.</p>
        {/if}
      </div>
    </div>

    <div class="mt-4 flex flex-wrap gap-2">
      <Button size="sm" on:click={handleSave} disabled={saving || !region}>Sauvegarder</Button>
      <Button size="sm" variant="secondary" on:click={handleReset} disabled={saving}>Réinitialiser</Button>
      <Button size="sm" variant="ghost" on:click={copyValues} disabled={!region}>Copier</Button>
    </div>
  </div>
</div>

<Toaster />
