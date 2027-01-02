<script lang="ts">
  import { onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { getSouffleur } from '$lib/api';
  import { ALERTS, demoSession, emptySession, frenchVoice, huntValue, spokenText, unspoken } from '$lib/souffleur';
  import UiIcon from '$lib/components/UiIcon.svelte';
  import type { SouffleurPayload } from '$lib/types';

  const demo = new URLSearchParams(window.location.search).has('demo');
  let state: SouffleurPayload = { voice: false, alerts: demo ? [
    { id: 3, kind: 'pointe_affutee', actor: 'Nim-Aster' },
    { id: 2, kind: 'resistance_champetre', actor: 'Fae-Lin' },
    { id: 1, kind: 'balise_affutee', actor: 'Nim-Aster' },
  ] : [], session: demo ? demoSession : emptySession };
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
        // What arrived during the first load wins: the last payload holds every current alert.
        const latest = pending.at(-1);
        if (latest) receive(latest);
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
  <h2 data-tauri-drag-region>Session</h2>
  <div class="session-row" data-tauri-drag-region><span class="icon" data-tauri-drag-region><UiIcon name="spark" className="w-4 h-4" /></span><span class="label" data-tauri-drag-region>XP / heure</span><span data-tauri-drag-region>{state.session.xp_per_hour === null ? (state.session.xp.length ? 'après 5 min' : 'pas encore') : state.session.xp_per_hour.toLocaleString('fr-FR')}</span></div>
  <div class="session-row" data-tauri-drag-region><img src="/assets/kikimeter/counts/fights.png" alt="Combats" data-tauri-drag-region /><span class="label" data-tauri-drag-region>Combats</span><span data-tauri-drag-region>{state.session.fights.toLocaleString('fr-FR')}</span></div>
  {#each state.session.hunts as hunt}
    {@const description = hunt.ago === null ? `${hunt.name}, pas encore vu` : hunt.ago === 0 ? `${hunt.name}, vu ce combat` : `${hunt.name}, vu ${huntValue(hunt.ago)} ${hunt.ago === 1 ? 'combat' : 'combats'}`}
    <div class="session-row" role="img" title={description} aria-label={description} data-tauri-drag-region><span class="icon" data-tauri-drag-region><UiIcon name="bag" className="w-4 h-4" /></span><span class="label" data-tauri-drag-region>{hunt.name}</span><span data-tauri-drag-region>{huntValue(hunt.ago)}</span></div>
  {/each}
</section>

<style>
  :global(body) { margin: 0; overflow: hidden; background: transparent; }
  .rail { box-sizing: border-box; width: 240px; height: 100vh; padding: 5px 6px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); color: #eef3fd; overflow: hidden; cursor: grab; }
  h1 { height: 28px; margin: 0; padding: 4px 3px; color: #a3afc4; font-size: 12px; font-weight: 700; }
  .row { height: 44px; margin-bottom: 4px; display: flex; align-items: center; gap: 6px; padding: 4px 7px; border-left: 3px solid var(--line); border-radius: 8px; background: var(--panel-2); }
  .row.newest { border-left-color: var(--colour); }
  .identity { flex: 1; min-width: 0; }
  strong, small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  strong { font-size: 12px; line-height: 16px; }
  small { font-size: 10px; line-height: 14px; color: #a3afc4; }
  .state { flex: none; color: var(--colour); font-size: 12px; }
  h2 { height: 24px; margin: 0; padding: 4px 3px; color: #a3afc4; font-size: 12px; font-weight: 700; }
  .session-row { height: 28px; display: flex; align-items: center; gap: 6px; padding: 0 3px; font-size: 12px; }
  .session-row img, .icon { width: 16px; height: 16px; flex: none; }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .empty { height: 44px; margin-bottom: 4px; display: flex; align-items: center; padding: 0 8px; color: #a3afc4; font-size: 12px; }
</style>
