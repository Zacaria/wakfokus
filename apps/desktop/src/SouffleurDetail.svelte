<script lang="ts">
  import { onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { getSouffleur, setSouffleurDetail } from '$lib/api';
  import UiIcon from '$lib/components/UiIcon.svelte';
  import { classAsset, KIKIMETER_CLASSES } from '$lib/kikimeter';
  import { demoSession, emptySession } from '$lib/souffleur';
  import type { SouffleurPayload } from '$lib/types';

  const demo = new URLSearchParams(window.location.search).has('demo');
  let open = demo;
  let session = demo ? demoSession : emptySession;
  let error = '';
  let saving = false;

  async function toggle() {
    if (saving) return;
    const next = !open;
    if (demo) { open = next; return; }
    saving = true;
    try { await setSouffleurDetail(next); open = next; error = ''; }
    catch (reason) { error = `Impossible de modifier le panneau : ${String(reason)}`; }
    finally { saving = false; }
  }

  onMount(() => {
    if (demo) return;
    let stopped = false;
    let stop: UnlistenFn | undefined;
    let pending: SouffleurPayload | undefined;
    let loading = true;
    void (async () => {
      try {
        const unlisten = await listen<SouffleurPayload>('souffleur', event => {
          if (loading) pending = event.payload;
          else session = event.payload.session;
        });
        if (stopped) { unlisten(); return; }
        stop = unlisten;
        const initial = await getSouffleur();
        if (stopped) return;
        session = (pending ?? initial).session;
        loading = false;
      } catch (reason) { error = `Session indisponible : ${String(reason)}`; loading = false; }
    })();
    return () => { stopped = true; stop?.(); };
  });
</script>

<section class="panel" aria-label="Butin et XP">
  <button type="button" aria-expanded={open} aria-controls="session-detail" disabled={saving} on:click={toggle}>
    <span>Butin et XP</span><span aria-hidden="true">{open ? '⌃' : '⌄'}</span>
  </button>
  {#if open}
    <div id="session-detail" class="content">
      <div class="row"><span class="icon"><UiIcon name="coin" className="w-4 h-4" /></span><span class="name">Kamas</span><span>{session.kamas.toLocaleString('fr-FR')}</span></div>
      <h2>Butin</h2>
      {#each session.loot as item}
        <div class="row"><span class="icon"><UiIcon name="bag" className="w-4 h-4" /></span><span class="name" title={item.name}>{item.name}</span><span>×{item.amount.toLocaleString('fr-FR')}</span></div>
      {:else}
        <div class="row muted">Rien ramassé</div>
      {/each}
      <h2><span class="icon"><UiIcon name="person" className="w-4 h-4" /></span>XP par personnage</h2>
      {#each session.xp as player}
        <div class="row">
          {#if classAsset(player.breed)}
            <img src={classAsset(player.breed) ?? ''} alt={KIKIMETER_CLASSES.find(entry => entry.id === player.breed)?.label ?? player.name} />
          {:else}
            <span class="icon"><UiIcon name="person" className="w-4 h-4" /></span>
          {/if}
          <span class="name" title={player.name}>{player.name}</span><span>{player.amount.toLocaleString('fr-FR')}</span>
        </div>
      {:else}
        <div class="row muted">Pas encore d’XP</div>
      {/each}
    </div>
  {/if}
  {#if error}<span class="sr-only" role="alert">{error}</span>{/if}
</section>

<style>
  :global(body) { margin: 0; overflow: hidden; background: transparent; }
  .panel { width: 240px; height: 100vh; display: flex; flex-direction: column; overflow: hidden; border-radius: 10px; background: var(--panel); color: #eef3fd; }
  button { height: 32px; min-height: 32px; width: 240px; display: flex; align-items: center; justify-content: space-between; padding: 0 10px; color: inherit; background: var(--panel-2); border: 0; font-size: 12px; font-weight: 700; cursor: pointer; }
  button:focus-visible { outline: 2px solid #8cc4ff; outline-offset: -3px; }
  .content { overflow-y: auto; flex: 1; padding: 0 8px; }
  .row, h2 { height: 24px; display: flex; align-items: center; gap: 6px; margin: 0; font-size: 12px; }
  h2 { color: #a3afc4; font-weight: 700; }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .icon, img { width: 16px; height: 16px; flex: none; }
  .muted { color: #a3afc4; }
</style>
