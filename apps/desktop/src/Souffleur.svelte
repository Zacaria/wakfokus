<script lang="ts">
  import { onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { getSouffleur } from '$lib/api';
  import { ALERTS, frenchVoice, spokenText, unspoken } from '$lib/souffleur';
  import type { SouffleurPayload } from '$lib/types';

  const demo = new URLSearchParams(window.location.search).has('demo');
  let state: SouffleurPayload = { voice: false, alerts: demo ? [
    { id: 3, kind: 'pointe_affutee', actor: 'Nim-Aster' },
    { id: 2, kind: 'resistance_champetre', actor: 'Fae-Lin' },
    { id: 1, kind: 'balise_affutee', actor: 'Nim-Aster' },
  ] : [] };
  let error = '';
  const spoken = new Set<number>();

  function receive(payload: SouffleurPayload) {
    const fresh = unspoken(spoken, payload.alerts);
    if (!payload.voice) window.speechSynthesis?.cancel();
    else if (window.speechSynthesis) {
      for (const alert of fresh) {
        const speech = new SpeechSynthesisUtterance(spokenText(alert.kind));
        speech.lang = 'fr-FR';
        speech.voice = frenchVoice(window.speechSynthesis.getVoices());
        window.speechSynthesis.speak(speech);
      }
    }
    for (const alert of payload.alerts) spoken.add(alert.id);
    state = payload;
  }

  onMount(() => {
    if (demo) return;
    let stopped = false;
    let stop: UnlistenFn | undefined;
    let loading = true;
    const pending: SouffleurPayload[] = [];
    void (async () => {
      try {
        const unlisten = await listen<SouffleurPayload>('souffleur', event => {
          if (loading) pending.push(event.payload);
          else receive(event.payload);
        });
        if (stopped) { unlisten(); return; }
        stop = unlisten;
        const initial = await getSouffleur();
        if (stopped) return;
        state = initial;
        for (const alert of initial.alerts) spoken.add(alert.id);
        if (!initial.voice) window.speechSynthesis?.cancel();
        // An alert that arrived during the first load is shown and spoken; older payloads are dropped.
        for (const payload of pending) {
          if (payload.alerts.some(alert => !spoken.has(alert.id))) receive(payload);
        }
        loading = false;
      } catch (reason) { error = String(reason); loading = false; }
    })();
    return () => { stopped = true; stop?.(); window.speechSynthesis?.cancel(); };
  });
</script>

<section class="rail" data-tauri-drag-region aria-label="Souffleur">
  <h1 data-tauri-drag-region>Souffleur</h1>
  {#each state.alerts as alert, index (alert.id)}
    {@const info = ALERTS.find(entry => entry.kind === alert.kind)}
    {#if info}
      <div class="row" class:newest={index === 0} style={`--colour:${info.colour}`} data-tauri-drag-region>
        <div class="identity" data-tauri-drag-region><strong data-tauri-drag-region>{info.name}</strong><small data-tauri-drag-region>{alert.actor}</small></div>
        <span class="state" data-tauri-drag-region>{info.state}</span>
      </div>
    {/if}
  {:else}
    <div class="empty" data-tauri-drag-region title={error}>{error ? 'Alertes indisponibles' : "En attente d’alertes"}</div>
  {/each}
</section>

<style>
  :global(body) { margin: 0; overflow: hidden; background: transparent; }
  .rail { box-sizing: border-box; height: 100vh; padding: 6px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); color: #eef3fd; overflow: hidden; cursor: grab; }
  h1 { height: 28px; margin: 0; padding: 4px 3px; color: #a3afc4; font-size: 12px; font-weight: 700; }
  .row { height: 44px; margin-bottom: 4px; display: flex; align-items: center; gap: 6px; padding: 4px 7px; border-left: 3px solid var(--line); border-radius: 8px; background: var(--panel-2); }
  .row.newest { border-left-color: var(--colour); }
  .identity { flex: 1; min-width: 0; }
  strong, small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  strong { font-size: 12px; line-height: 16px; }
  small { font-size: 10px; line-height: 14px; color: #a3afc4; }
  .state { flex: none; color: var(--colour); font-size: 12px; }
  .empty { height: 44px; display: flex; align-items: center; padding: 0 8px; color: #a3afc4; font-size: 12px; }
</style>
