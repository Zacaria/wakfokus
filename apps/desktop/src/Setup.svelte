<script lang="ts">
  import { onMount, createEventDispatcher } from 'svelte';
  import { open as openDialog } from '@tauri-apps/api/dialog';
  import Button from '$lib/components/ui/button/Button.svelte';
  import { toast } from '$lib/components/ui/toast';
  import { config, runtime, turnFollow } from '$lib/stores/app';
  import { getTurnFollow, setGameDir, finishSetup, setFollowTurn, openPermissionSettings } from '$lib/api';
  import { setupSteps, currentStep, type SetupStepId } from '$lib/setup';
  import { turnFollowText } from '$lib/turn-follow';
  import { enter } from '$lib/motion';

  export let initialStep: SetupStepId | null = null;
  const dispatch = createEventDispatcher<{ close: undefined }>();
  let dialog: HTMLElement;
  let expanded: SetupStepId | null = initialStep;
  let previousCurrent: SetupStepId | null | undefined = undefined;
  let error = '';
  let copied = false;
  let copyTimer: ReturnType<typeof setTimeout>;
  let closing = false;
  $: steps = $turnFollow ? setupSteps($turnFollow, $runtime?.permission ?? 'unknown') : [];
  $: current = currentStep(steps);
  $: if ($turnFollow && current !== previousCurrent) {
    if (previousCurrent !== undefined || !initialStep) expanded = current;
    previousCurrent = current;
  }
  function entrance(node: HTMLElement) { const animation = enter([node], { y: 6, duration: .25 }); return { destroy: () => animation.stop() }; }
  onMount(() => {
    dialog.focus();
    let alive = true;
    async function refresh() { try { const result = await getTurnFollow(); if (alive) turnFollow.set(result); } catch { /* retain last real state */ } }
    void refresh();
    const timer = setInterval(refresh, 2000);
    return () => { alive = false; clearInterval(timer); clearTimeout(copyTimer); };
  });
  async function close(later: boolean) {
    if (closing) return;
    closing = true;
    try {
      if ($config && !$config.setup_done) config.set(await finishSetup());
      if (later) toast({ title: 'La mise en route reste disponible dans Diagnostic.' });
      dispatch('close');
    } catch (e) { error = String(e); closing = false; }
  }
  function keys(event: KeyboardEvent) {
    if (event.key === 'Escape') { event.preventDefault(); void close(true); return; }
    if (event.key !== 'Tab') return;
    const items = [...dialog.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), [href], [tabindex]:not([tabindex="-1"])')];
    if (!items.length) { event.preventDefault(); return; }
    if (event.shiftKey && (document.activeElement === items[0] || document.activeElement === dialog)) { event.preventDefault(); items[items.length - 1].focus(); }
    else if (!event.shiftKey && document.activeElement === items[items.length - 1]) { event.preventDefault(); items[0].focus(); }
  }
  async function choose() {
    error = '';
    try { const path = await openDialog({ directory: true }); if (typeof path === 'string') turnFollow.set(await setGameDir(path)); }
    catch (e) { error = String(e); }
  }
  async function enable() {
    try { const result = await setFollowTurn(true); turnFollow.set(result); config.update(c => c ? {...c, follow_turn: result.enabled} : c); }
    catch (e) { error = String(e); }
  }
  async function copy() {
    try { await navigator.clipboard.writeText($turnFollow?.java_option ?? ''); copied = true; clearTimeout(copyTimer); copyTimer = setTimeout(() => copied = false, 2000); }
    catch (e) { error = String(e); }
  }
</script>

<svelte:window on:keydown={keys} />
<div class="backdrop">
  <section class="dialog" role="dialog" aria-modal="true" aria-labelledby="setup-title" aria-describedby="setup-subtitle" tabindex="-1" bind:this={dialog}>
    <header><h2 id="setup-title">Mise en route</h2><p id="setup-subtitle">De l'installation à la première bascule de fenêtre.</p></header>
    <div class="scroll">
      {#if $turnFollow && !$turnFollow.enabled}<div class="notice"><p>Suivre le tour est désactivé : aucune fenêtre ne changera.</p><Button on:click={enable}>Activer</Button></div>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if !$turnFollow}<p>Chargement de l'état…</p>{:else}
        <ol class="steps">
          {#each steps as step, index (step.id)}
            <li class:current={step.id === current}>
              <button type="button" class="step-header" aria-expanded={expanded === step.id} aria-controls={`setup-${step.id}`} on:click={() => expanded = expanded === step.id ? null : step.id}>
                <span class:done={step.done} class="marker" aria-hidden="true">{step.done ? '✓' : index + 1}</span>
                <span class="step-title">{step.title}</span>{#if step.done}<span class="done-label">Fait</span>{/if}<span aria-hidden="true">{expanded === step.id ? '−' : '+'}</span>
              </button>
              {#if expanded === step.id}
                <div class="step-body" id={`setup-${step.id}`} use:entrance>
                  {#if step.id === 'game'}
                    {#if $turnFollow.game_dir}<p class="path">Wakfu trouvé : {$turnFollow.game_dir}</p><Button variant="secondary" on:click={choose}>Choisir un autre dossier</Button>
                    {:else}<p>Wakfu n'est pas à son emplacement habituel. Installez-le avec l'Ankama Launcher ou indiquez son dossier.</p><Button on:click={choose}>Choisir le dossier de Wakfu</Button>{/if}
                  {:else if step.id === 'accessibility'}
                    <p>WakFocus en a besoin pour lire le nom des fenêtres et les mettre au premier plan.</p><Button on:click={async () => { try { await openPermissionSettings('accessibility_required'); } catch (e) { error = String(e); } }}>Ouvrir les Préférences Système</Button><p>Activez WakFocus dans la liste, puis revenez ici.</p>
                  {:else if step.id === 'java'}
                    {#if !$turnFollow.game_dir}<p>Trouvez d'abord Wakfu.</p>{:else}
                      <ol class="directions"><li>Dans l'Ankama Launcher, ouvrez les paramètres de Wakfu et cochez « Afficher les paramètres utilisateurs avancés ».</li><li>Dans « Options Java », allez à la fin du texte, tapez une espace, puis collez :<div class="option"><input aria-label="Option Java" readonly value={$turnFollow.java_option} /><Button on:click={copy} disabled={!!$turnFollow.error}>{copied ? 'Copié' : 'Copier'}</Button></div></li><li>Fermez toutes les fenêtres du jeu, puis relancez-le. L'étape se coche quand vos personnages s'affichent.</li></ol>
                      {#if $turnFollow.error}<p class="error" role="alert">{$turnFollow.error}</p>{/if}
                      <p>Aucun fichier du jeu n'est modifié. Pour annuler, retirez ce texte du champ « Options Java » et relancez le jeu.</p>
                    {/if}
                  {:else}
                    <p>{step.done ? turnFollowText($turnFollow).text : "Lancez un combat. Dès qu'un de vos personnages doit jouer, sa fenêtre passe au premier plan."}</p>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ol>
      {/if}
    </div>
    <footer>{#if $turnFollow && current === null}<p>Tout est prêt : à chaque tour, la fenêtre du personnage passe au premier plan.</p>{/if}<Button variant={current === null && $turnFollow ? 'default' : 'outline'} disabled={closing} on:click={() => close(!$turnFollow || current !== null)}>{current === null && $turnFollow ? 'Terminer' : 'Plus tard'}</Button></footer>
  </section>
</div>

<style>
.backdrop { position:fixed; z-index:100; inset:0; display:grid; place-items:center; background:rgba(0,0,0,.72); padding:16px; }
.dialog { width:min(660px,100%); max-height:calc(100vh - 32px); display:flex; flex-direction:column; overflow:hidden; background:hsl(var(--card)); color:hsl(var(--foreground)); border:1px solid hsl(var(--border)); border-radius:14px; box-shadow:0 20px 60px #0008; }
.dialog:focus-visible { outline:none; }
header { padding:20px 24px 12px; flex:none; } h2 { font-size:22px; font-weight:700; } header p { color:hsl(var(--muted-foreground)); font-size:14px; }
.scroll { overflow-y:auto; min-height:0; padding:0 24px 12px; } .notice { display:flex; align-items:center; justify-content:space-between; gap:12px; padding:10px; margin-bottom:12px; border:1px solid hsl(var(--border)); border-radius:8px; font-size:14px; }
.steps { position:relative; } .steps::before { content:''; position:absolute; top:22px; bottom:22px; left:22px; width:2px; background:hsl(var(--border)); } .steps > li { position:relative; border:1px solid hsl(var(--border)); background:hsl(var(--card)); border-radius:9px; margin-bottom:8px; overflow:hidden; } .steps > li.current::before { content:''; position:absolute; inset:0 auto 0 0; width:7px; background:var(--dz-accent-2) 0 0 / 8px 8px; }
.step-header { width:100%; min-height:50px; display:flex; align-items:center; text-align:left; gap:12px; padding:4px 14px; } .step-header:hover { background:hsl(var(--muted)); } .step-header:focus-visible { outline:2px solid var(--focus); outline-offset:-3px; } .marker { width:28px; height:28px; flex:none; display:grid; place-items:center; border-radius:50%; background:hsl(var(--muted)); font-size:13px; font-weight:700; } .marker.done { background:hsl(var(--primary)); color:hsl(var(--primary-foreground)); } .step-title { flex:1; font-weight:700; font-size:14px; } .done-label { font-size:12px; color:hsl(var(--muted-foreground)); }
.step-body { padding:0 16px 14px 54px; font-size:14px; line-height:1.45; display:grid; gap:10px; } .step-body :global(button) { justify-self:start; } .path { overflow-wrap:anywhere; } .directions { list-style:decimal; padding-left:20px; } .directions li + li { margin-top:10px; } .option { display:flex; gap:8px; margin-top:8px; } .option input { min-width:0; min-height:44px; flex:1; padding:8px; border:1px solid hsl(var(--border)); border-radius:6px; background:hsl(var(--background)); color:hsl(var(--foreground)); font-family:monospace; } .error { color:var(--danger); overflow-wrap:anywhere; }
footer { display:flex; gap:12px; justify-content:flex-end; align-items:center; padding:12px 24px 18px; border-top:1px solid hsl(var(--border)); font-size:13px; } footer p { flex:1; }
@media (max-width:500px) { header { padding:16px 16px 10px; } .scroll { padding:0 12px 8px; } .step-body { padding-left:16px; } .notice { flex-wrap:wrap; } footer { padding:10px 16px; } .option { flex-wrap:wrap; } .option input { flex-basis:100%; } }
</style>
