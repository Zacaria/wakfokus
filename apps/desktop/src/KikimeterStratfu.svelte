<script lang="ts">
  import { onMount } from 'svelte';
  import { demo, subscribe, loadCatalog, loadMonsters, selectDungeon, refreshCatalog } from './lib/stratfu-client';
  import { emptyState, dateFr, timeFr, findDungeon, imagePath, hpAtLevel, scaleLevel, resistancePercent, damageAtLevel, stripMarkup, elementKeys, type Monster, type Catalog, type StratfuState, type Curve } from './lib/stratfu';

  let state: StratfuState = emptyState;
  let catalog: Catalog = {generatedAt:'', dungeons:[]};
  let monsters: Record<string, Monster> = {};
  let tab: 'monsters' | 'dungeon' = 'dungeon';
  let initialTab = false;
  let stasis = 3;
  let curve: Curve = 'salles';
  let picker = false, search = '', error = '', busy = false;
  const labels = [['fire','F','#f0754f'],['water','E','#4fb3f0'],['earth','T','#c59a5b'],['air','A','#5fd39a']];
  const format = (n: number) => n.toLocaleString('fr-FR');
  $: grouped = Object.values(state.monsters.reduce<Record<string, {breed:number; name:string; level:number|null; count:number}>>((all, mob) => {
    const existing = all[mob.breed];
    if (existing) { existing.count++; if (existing.level === null) existing.level = mob.level; }
    else all[mob.breed] = {...mob, count:1};
    return all;
  }, {}));
  $: dungeon = findDungeon(catalog.dungeons, state.dungeonSlug);
  $: filtered = catalog.dungeons.filter(d => d.name.toLocaleLowerCase('fr').normalize('NFD').replace(/[\u0300-\u036f]/g, '').includes(search.toLocaleLowerCase('fr').normalize('NFD').replace(/[\u0300-\u036f]/g, '')));
  $: generated = state.catalog.generatedAt || catalog.generatedAt;
  $: status = state.catalog.status === 'updated' ? 'Nouvelles stratégies reçues' : state.catalog.status === 'unchanged' ? 'À jour' : state.catalog.status === 'kept' ? `Stratfu injoignable : stratégies du ${dateFr(generated)} gardées` : `Copie intégrée du ${dateFr(generated)}`;
  function portrait(name: string) { return imagePath(dungeon?.monsters.find(m => m.name.toLocaleLowerCase('fr') === name.toLocaleLowerCase('fr'))?.portrait); }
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
    let unlisten: (() => void) | undefined; let disposed = false; let catalogVersion = ''; let fetchedAt: string | null | undefined; let request = 0;
    const reload = () => { const id = ++request; void loadMonsters().then(data => { if (!disposed && id === request) monsters = data.monsters; }).catch(() => { if (!disposed && id === request) error = 'Données des monstres indisponibles'; }); };
    reload();
    void loadCatalog().then(value => { if (!disposed) catalog = value; }).catch(() => { if (!disposed) error = 'Catalogue indisponible'; });
    void subscribe(value => {
      state = value;
      if (!initialTab) { tab = value.monsters.length ? 'monsters' : 'dungeon'; initialTab = true; }
      const version = `${value.catalog.version}:${value.catalog.generatedAt}:${value.catalog.checkedAt}`;
      if (catalogVersion && version !== catalogVersion) void loadCatalog().then(value => { if (!disposed) catalog = value; }).catch(() => {});
      catalogVersion = version;
      const next = value.monsterData?.fetchedAt; if (next !== fetchedAt) { fetchedAt = next; reload(); }
    }).then(fn => { if (disposed) fn(); else unlisten = fn; }).catch(() => { if (!disposed) error = 'État du combat indisponible'; });
    return () => { disposed = true; unlisten?.(); };
  });
</script>

<section class="panel" aria-label="Monstres et donjon">
  <div class="tabs">
    <button class:active={tab === 'monsters'} on:click={() => tab = 'monsters'}>Monstres</button>
    <button class:active={tab === 'dungeon'} on:click={() => tab = 'dungeon'}>Donjon</button>
    {#if tab === 'monsters'}<div class="spacer"></div><label>Stasis <select bind:value={stasis} aria-label="Stasis">{#each Array.from({length:10}, (_, i) => i + 1) as level}<option value={level}>{level}</option>{/each}</select></label><select bind:value={curve} aria-label="Type de donjon"><option value="salles">3 ou 4 salles</option><option value="duo">2 salles ou 3 joueurs</option><option value="ub">Boss ultime</option></select>{/if}
  </div>
  {#if error}<p class="warning">{error}</p>{/if}
  {#if tab === 'monsters'}
    {#if !grouped.length}<p class="muted">Aucun monstre en combat</p>{/if}
    {#each grouped as mob (mob.breed)}
      {@const info = monsters[mob.breed]}
      {@const level = mob.level ?? info?.level[0] ?? 0}
      <article class="entry">
        <div class="row">{#if portrait(info?.name || mob.name)}<img class="portrait" src={portrait(info?.name || mob.name)} alt="" on:error={hideImage} />{/if}<div><strong class="name">{info?.name || mob.name} {#if mob.count > 1}×{mob.count}{/if}</strong><div class="muted">Niv. {mob.level ?? (info ? `${info.level[0]}–${info.level[1]}` : 'inconnu')}</div></div><div class="spacer"></div>{#if info}<strong class="hp">{format(hpAtLevel(info.hp, level, info.level[0], Number(stasis), curve))} PV</strong>{/if}</div>
        {#if info}
          <div class="resistances">{#each labels as [key, label, color]}{@const score = scaleLevel(info.resistances[key] || [0,0], level, info.level[0])}{@const pct = resistancePercent(score)}<div class="resistance" style={`--color:${color}`}><span class="fill" style={`width:${Math.max(0, Math.min(100,pct))}%`}></span><span class="res-value">{label} {format(score)} · {pct} %</span></div>{/each}</div>
          <p class="muted">{info.pa + (stasis >= 10 ? 3 : stasis >= 9 ? 2 : stasis >= 5 ? 1 : 0)} PA · {info.pm + (stasis >= 10 ? 3 : stasis >= 9 ? 2 : stasis >= 5 ? 1 : 0)} PM{#if info.armor > 0} · {format(info.armor)} armure{/if}</p>
          {#each info.spells as spell}<div class="spell"><span>{spell.name}</span> <span class="muted">· {spell.pa} PA · {spell.range[0]}–{spell.range[1]} PO</span> {#each spell.damage as damage}{@const key = elementKeys[damage.element] || ''}{@const mastery = key ? info.mastery[key] || 0 : Math.max(0, ...Object.values(info.mastery))}<span class="pill {key}">{damage.element} {format(damageAtLevel(damage, level, mastery, Number(stasis), curve))}</span>{/each}{#if spell.effects.length}<p class="muted">{stripMarkup(spell.effects.join(' · '))}</p>{/if}</div>{/each}
        {:else}<p class="muted">Fiche absente de Stratfu</p>{/if}
      </article>
    {/each}
  {:else}
    <div class="row entry">{#if dungeon && imagePath(dungeon.icon)}<img class="portrait" src={imagePath(dungeon.icon)} alt="" on:error={hideImage} />{/if}<div><strong class="name">{dungeon?.name || 'Donjon'}</strong><div class="muted">{dungeon ? `Boss · ${dungeon.bossName}` : 'Choisir un donjon'}</div></div><div class="spacer"></div>{#if dungeon}<button class="text-button" on:click={() => picker = !picker}>Changer</button>{/if}{#if state.manual}<button class="text-button" on:click={() => pick(null)}>Auto</button>{/if}</div>
    {#if picker || !dungeon}<input type="search" placeholder="Rechercher un donjon" aria-label="Rechercher un donjon" bind:value={search} /><div class="choices">{#each filtered as option}<button class="text-button" on:click={() => pick(option.slug)}>{option.name}</button>{:else}<span class="muted">Aucun résultat</span>{/each}</div>
    {:else}
      {#if dungeon.mechanic && (dungeon.mechanic.title || dungeon.mechanic.text)}<section class="entry"><strong>{stripMarkup(dungeon.mechanic.title)}</strong><p>{stripMarkup(dungeon.mechanic.text)}</p>{#if dungeon.mechanic.warning}<p class="warning">{stripMarkup(dungeon.mechanic.warning)}</p>{/if}{#each dungeon.mechanic.items || [] as item}<p><strong>{stripMarkup(item.title)}</strong> {stripMarkup(item.text)}</p>{/each}</section>{/if}
      {#each dungeon.monsters as monster (monster.id)}<article class="entry"><strong>{stripMarkup(monster.name)}</strong><p>{stripMarkup(monster.text)}</p>{#if monster.warning}<p class="warning">{stripMarkup(monster.warning)}</p>{/if}{#each monster.phases || [] as phase}<details><summary>{stripMarkup(phase.title || phase.label)}</summary><p>{stripMarkup(phase.text)}</p>{#if phase.warning}<p class="warning">{stripMarkup(phase.warning)}</p>{/if}</details>{/each}{#each monster.customSections || [] as section}{#each section.choices || [] as choice}<details><summary>{stripMarkup(choice.label || choice.title)}</summary><p>{stripMarkup(choice.text)}</p>{#if choice.warning}<p class="warning">{stripMarkup(choice.warning)}</p>{/if}</details>{/each}{/each}{#each monster.items || [] as item}<p><strong>{stripMarkup(item.title)}</strong> {stripMarkup(item.text)}</p>{/each}</article>{/each}
    {/if}
  {/if}
  <footer><div class="row"><span>Stratégies Stratfu du {dateFr(generated)} · vérifiées à {timeFr(state.catalog.checkedAt)}</span><div class="spacer"></div><button class="text-button" on:click={refresh} disabled={busy}>Actualiser</button></div><div>{status}</div><div>Données Stratf'Overlay (stratfu.fr) · {dateFr(state.monsterData?.fetchedAt || state.monsterData?.generatedAt || '')}</div></footer>
</section>

<style>
  .panel { border-top: 1px solid rgba(255,255,255,.08); max-height: 380px; overflow-y: auto; scrollbar-width: thin; scrollbar-color: rgba(255,255,255,.18) transparent; color: rgba(245,247,249,.85); font-size: 11px; line-height: 1.4; }
  .tabs,.row { display:flex; align-items:center; gap:5px; }
  button,select,input { font:inherit; color:inherit; } button { cursor:pointer; }
  .tabs button { background:transparent; border:0; border-bottom:2px solid transparent; color:rgba(245,247,249,.62); font-size:9px; letter-spacing:.08em; text-transform:uppercase; padding:9px 5px 7px; }
  .tabs button.active { color:white; border-bottom-color:#52c9ef; } .tabs label { font-size:10px; white-space:nowrap; } select,input { background:rgba(255,255,255,.075); border:0; border-radius:4px; padding:4px; font-size:10px; } select option { background:#25262a; } input { width:100%; margin-top:5px; }
  .spacer { flex:1; } .entry { padding:7px 2px; border-bottom:1px solid rgba(255,255,255,.05); } .portrait { width:30px; height:30px; border-radius:50%; object-fit:cover; } .name { color:white; font-size:12px; } .hp { color:white; font-size:12px; font-variant-numeric:tabular-nums; } .muted,footer { color:rgba(245,247,249,.62); font-size:10px; }
  p { margin:4px 0; } .resistances { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); gap:4px; margin-top:5px; } .resistance { height:14px; position:relative; overflow:hidden; border-radius:4px; background:color-mix(in srgb,var(--color) 17%,rgba(255,255,255,.075)); } .fill { position:absolute; inset:0 auto 0 0; background:var(--color); } .res-value { position:absolute; right:3px; white-space:nowrap; color:white; font-size:10px; text-shadow:0 1px 2px black; font-variant-numeric:tabular-nums; }
  .spell { margin-top:3px; } .pill { font-size:10px; border-radius:4px; padding:1px 3px; background:rgba(255,255,255,.1); } .pill.fire { background:#f0754f44; } .pill.water { background:#4fb3f044; } .pill.earth { background:#c59a5b44; } .pill.air { background:#5fd39a44; }
  .text-button { border:0; border-radius:6px; background:transparent; color:rgba(245,247,249,.72); font-size:10px; padding:4px 6px; } .text-button:hover { background:rgba(255,255,255,.09); } .choices { max-height:150px; overflow:auto; display:flex; flex-direction:column; align-items:stretch; } .choices button { text-align:left; } .warning { border-left:2px solid #d6a441; padding-left:6px; } summary { color:#8ee3fa; cursor:pointer; } footer { padding:8px 2px; font-size:9px; }
</style>
