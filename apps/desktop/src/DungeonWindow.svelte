<script lang="ts">
  import { onMount } from 'svelte';
  import './stratfu.css';
  import { demo, subscribe, loadCatalog, selectDungeon, refreshCatalog } from './lib/stratfu-client';
  import { emptyState, findDungeon, imagePath, stripMarkup, dateFr, timeFr, elements, elementKeys, type Catalog, type StratfuState } from './lib/stratfu';
  let state: StratfuState = emptyState;
  let catalog: Catalog = {generatedAt:'', dungeons:[]};
  let picker = false;
  let search = '';
  let error = '';
  let busy = false;
  $: dungeon = findDungeon(catalog.dungeons, state.dungeonSlug);
  $: filtered = catalog.dungeons.filter(d => d.name.toLocaleLowerCase('fr').normalize('NFD').replace(/[\u0300-\u036f]/g, '').includes(search.toLocaleLowerCase('fr').normalize('NFD').replace(/[\u0300-\u036f]/g, '')));
  $: generated = state.catalog.generatedAt || catalog.generatedAt;
  $: status = state.catalog.status === 'updated' ? 'Nouvelles stratégies reçues' : state.catalog.status === 'unchanged' ? 'À jour' : state.catalog.status === 'kept' ? `Stratfu injoignable : stratégies du ${dateFr(generated)} gardées` : `Copie intégrée du ${dateFr(generated)}`;
  function hideImage(event: Event) { (event.currentTarget as HTMLImageElement).style.display = 'none'; }
  async function pick(slug: string | null) {
    try {
      if (demo) state = {...state, dungeonSlug: slug, manual: slug !== null};
      else { const result = await selectDungeon(slug); if (result) state = result; }
      picker = false; search = ''; error = '';
    } catch { error = 'Sélection impossible'; }
  }
  async function refresh() {
    if (demo || busy) return;
    busy = true;
    try { const result = await refreshCatalog(); if (result) state = result; catalog = await loadCatalog(); error = ''; }
    catch { error = 'Actualisation impossible'; }
    finally { busy = false; }
  }
  onMount(() => {
    let unlisten: (() => void) | undefined; let disposed = false; let catalogVersion = '';
    void subscribe(value => {
      state = value;
      const version = `${value.catalog.version}:${value.catalog.generatedAt}:${value.catalog.checkedAt}`;
      if (catalogVersion && version !== catalogVersion) void loadCatalog().then(value => catalog = value).catch(() => {});
      catalogVersion = version;
    }).then(fn => { if (disposed) fn(); else unlisten = fn; }).catch(() => error = 'État du donjon indisponible');
    void loadCatalog().then(value => catalog = value).catch(() => error = 'Catalogue indisponible');
    return () => { disposed = true; unlisten?.(); };
  });
</script>

<main class="stratfu" aria-label="Stratégies de donjon">
  <header data-tauri-drag-region>
    {#if dungeon && imagePath(dungeon.icon)}<img class="portrait" src={imagePath(dungeon.icon)} alt="" on:error={hideImage} />{/if}
    <div><h1>{dungeon?.name || 'Donjon'}</h1><span class="muted">{dungeon ? `Boss · ${dungeon.bossName}` : 'Choisir un donjon'}</span></div>
    <div class="spacer"></div>
    {#if dungeon}<button on:click={() => picker = !picker}>Changer</button>{/if}
    {#if state.manual}<button on:click={() => pick(null)}>Auto</button>{/if}
  </header>
  {#if error}<p class="warning">{error}</p>{/if}
  {#if picker || !dungeon}
    <section class="card"><h2>Choisir un donjon</h2><input class="search" type="search" placeholder="Rechercher un donjon" aria-label="Rechercher un donjon" bind:value={search} /><div class="choices">{#each filtered as option}<button on:click={() => pick(option.slug)}>{option.name}</button>{:else}<span class="muted">Aucun résultat</span>{/each}</div></section>
  {:else}
    {#if dungeon.mechanic && (dungeon.mechanic.title || dungeon.mechanic.text)}
      <section class="card"><h3>MÉCANIQUE · {stripMarkup(dungeon.mechanic.title)}</h3><p>{stripMarkup(dungeon.mechanic.text)}</p>{#if dungeon.mechanic.warning}<p class="warning">{stripMarkup(dungeon.mechanic.warning)}</p>{/if}{#each dungeon.mechanic.items || [] as item}<p><strong>{stripMarkup(item.title)}</strong> {stripMarkup(item.text)}</p>{/each}</section>
    {/if}
    {#each dungeon.monsters as monster (monster.id)}
      <article class="card"><div class="row">{#if imagePath(monster.portrait)}<img class="portrait" src={imagePath(monster.portrait)} alt="" on:error={hideImage} />{/if}<div><h2>{stripMarkup(monster.name)}</h2><div class="chips">{#each monster.elements || [] as element}{#if elements[element]}<span class="chip {elementKeys[elements[element]]}">{elements[element]}</span>{/if}{/each}</div></div></div>
        <p>{stripMarkup(monster.text)}</p>{#if monster.warning}<p class="warning">{stripMarkup(monster.warning)}</p>{/if}
        {#each monster.phases || [] as phase}<details><summary>{stripMarkup(phase.title || phase.label)}</summary><p>{stripMarkup(phase.text)}</p>{#if phase.warning}<p class="warning">{stripMarkup(phase.warning)}</p>{/if}</details>{/each}
        {#each monster.customSections || [] as section}<div>{#each section.choices || [] as choice}<details><summary>{stripMarkup(choice.label || choice.title)}</summary><p>{stripMarkup(choice.text)}</p>{#if choice.warning}<p class="warning">{stripMarkup(choice.warning)}</p>{/if}</details>{/each}</div>{/each}
        {#each monster.items || [] as item}<p><strong>{stripMarkup(item.title)}</strong> {stripMarkup(item.text)}</p>{/each}
      </article>
    {/each}
  {/if}
  <footer><div class="row"><span>Stratégies Stratfu du {dateFr(generated)} · vérifiées à {timeFr(state.catalog.checkedAt)}</span><div class="spacer"></div><button on:click={refresh} disabled={busy}>Actualiser</button></div><p>{status}</p><p>Données Stratf'Overlay (stratfu.fr)</p></footer>
</main>
