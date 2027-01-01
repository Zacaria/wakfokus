<script lang="ts">
  import { onMount } from 'svelte';
  import { demo, subscribe, loadCatalog, loadMonsters, loadState, selectDungeon, refreshCatalog } from './lib/stratfu-client';
  import { panelMaxHeight, PANEL_MIN_HEIGHT } from './lib/panel-height';
  import { emptyState, dateFr, timeFr, findDungeon, imagePath, hpAtLevel, scaleLevel, resistancePercent, stripMarkup, elementKeys, monsterImages, stasisBonus, isInert, spellsByDanger, rangeLabel, type Monster, type Catalog, type StratfuState, type Curve } from './lib/stratfu';

  export let scale = 100;
  let panel: HTMLElement;
  let autoMax = 600;
  /** Hauteur maximale choisie par le joueur ; le panneau reste à la taille du contenu en dessous. */
  let savedHeight: number | null = null;
  let drag: { y: number; height: number } | null = null;
  const heightKey = 'wakfocus.kikimeter.panelHeight';
  function measure() {
    if (!panel) return;
    const overlay = panel.closest('.meter-overlay');
    const factor = Math.max(.01, scale / 100);
    const top = overlay ? (panel.getBoundingClientRect().top - overlay.getBoundingClientRect().top) / factor : 0;
    autoMax = Math.max(PANEL_MIN_HEIGHT, window.screen.availHeight / factor - top - 24);
  }
  $: if (scale) measure();
  function bound(height: number) { return Math.min(autoMax, Math.max(PANEL_MIN_HEIGHT, height)); }
  $: maxHeight = panelMaxHeight(autoMax, savedHeight);
  function save() { try { if (savedHeight !== null) localStorage.setItem(heightKey, String(savedHeight)); } catch {} }
  function startResize(event: PointerEvent) {
    if (event.button !== 0) return;
    event.stopPropagation(); event.preventDefault();
    drag = {y: event.clientY, height: panel.getBoundingClientRect().height / Math.max(.01, scale / 100)};
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }
  function moveResize(event: PointerEvent) {
    event.stopPropagation();
    if (drag) savedHeight = bound(drag.height + (event.clientY - drag.y) / Math.max(.01, scale / 100));
  }
  function endResize(event: PointerEvent) { event.stopPropagation(); if (drag) { drag = null; save(); } }
  function keyboardResize(event: KeyboardEvent) {
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    event.preventDefault(); event.stopPropagation();
    savedHeight = bound(panel.getBoundingClientRect().height / Math.max(.01, scale / 100) + (event.key === 'ArrowUp' ? -20 : 20)); save();
  }
  function resetHeight(event: MouseEvent) { event.stopPropagation(); savedHeight = null; try { localStorage.removeItem(heightKey); } catch {} }
  let state: StratfuState = emptyState;
  let catalog: Catalog = {generatedAt:'', dungeons:[]};
  let monsters: Record<string, Monster> = {};
  let tab: 'monsters' | 'dungeon' = 'dungeon';
  function tabKeys(event: KeyboardEvent) {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
    event.preventDefault();
    tab = event.key === 'Home' ? 'monsters' : event.key === 'End' ? 'dungeon' : tab === 'monsters' ? 'dungeon' : 'monsters';
    requestAnimationFrame(() => (panel.querySelector('[role=tab][aria-selected=true]') as HTMLElement)?.focus());
  }
  let initialTab = false;
  let failedIcon = '';
  let stasis = 3;
  let curve: Curve = 'salles';
  let settingsOpen = false;
  let settingsTrigger: HTMLButtonElement;
  const difficultyKey = 'wakfocus.kikimeter.difficulty';
  const stasisLevels = Array.from({length:10}, (_, i) => i + 1);
  const curves: {value: Curve; label: string; short: string}[] = [{value:'salles', label:'3 ou 4 salles', short:'3–4 salles'}, {value:'duo', label:'2 salles ou 3 joueurs', short:'2 salles'}, {value:'ub', label:'Boss ultime', short:'Boss ultime'}];
  function setDifficulty(nextStasis: number, nextCurve: Curve) {
    stasis = nextStasis; curve = nextCurve;
    try { localStorage.setItem(difficultyKey, JSON.stringify({stasis, curve})); } catch {}
  }
  /** Radio group keys (W3C APG): arrows move and select, Home/End jump, Escape closes the settings. */
  function radioKeys(event: KeyboardEvent, count: number, current: number, choose: (index: number) => void) {
    const step = event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1 : event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1 : 0;
    const next = step ? (current + step + count) % count : event.key === 'Home' ? 0 : event.key === 'End' ? count - 1 : -1;
    if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); settingsOpen = false; settingsTrigger?.focus(); return; }
    if (next < 0) return;
    event.preventDefault(); event.stopPropagation();
    choose(next);
    const group = (event.currentTarget as HTMLElement).closest('[role="radiogroup"]');
    requestAnimationFrame(() => (group?.querySelectorAll<HTMLElement>('[role="radio"]')[next])?.focus());
  }
  let picker = false, search = '', error = '', busy = false;
  let loading = true;
  let offline = !navigator.onLine;
  async function retryData() {
    if (busy) return;
    busy = true;
    try {
      const [nextCatalog, nextMonsters, nextState] = await Promise.all([loadCatalog(), loadMonsters(), loadState()]);
      catalog = nextCatalog; monsters = nextMonsters.monsters; state = nextState;
      error = ''; offline = false;
    } catch { offline = true; }
    finally { busy = false; loading = false; }
  }
  const labels = [['fire','Feu'],['water','Eau'],['earth','Terre'],['air','Air']];
  const iconKeys: Record<string,string> = {...elementKeys, Stasis:'stasis', Neutre:'physical'};
  const format = (n: number) => n.toLocaleString('fr-FR');
  $: grouped = Object.values(state.monsters.reduce<Record<string, {breed:number; name:string; level:number|null; count:number}>>((all, mob) => {
    const existing = all[mob.breed];
    if (existing) { existing.count++; if (existing.level === null) existing.level = mob.level; }
    else all[mob.breed] = {...mob, count:1};
    return all;
  }, {}));
  $: sheets = grouped.map(mob => ({mob, info: monsters[mob.breed] as Monster | undefined}));
  $: fighters = sheets.filter(({info}) => !info || !isInert(info));
  $: inert = sheets.filter(({info}) => info && isInert(info));
  $: curveLabel = curves.find(c => c.value === curve)?.short || '';
  $: dungeon = findDungeon(catalog.dungeons, state.dungeonSlug);
  $: filtered = catalog.dungeons.filter(d => d.name.toLocaleLowerCase('fr').normalize('NFD').replace(/[\u0300-\u036f]/g, '').includes(search.toLocaleLowerCase('fr').normalize('NFD').replace(/[\u0300-\u036f]/g, '')));
  $: generated = state.catalog.generatedAt || catalog.generatedAt;
  $: status = state.catalog.status === 'updated' ? 'Nouvelles stratégies reçues' : state.catalog.status === 'unchanged' ? 'À jour' : state.catalog.status === 'kept' ? `Stratfu injoignable : stratégies du ${dateFr(generated)} gardées` : `Copie intégrée du ${dateFr(generated)}`;
  function portrait(name: string) { return imagePath(dungeon?.monsters.find(m => m.name.toLocaleLowerCase('fr') === name.toLocaleLowerCase('fr'))?.portrait); }
  let imageStep: Record<string, number> = {};
  function nextImage(key: string) { imageStep = {...imageStep, [key]: (imageStep[key] || 0) + 1}; }
  let portraitFailed = false;
  $: if (dungeon?.slug) portraitFailed = false;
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
    try { const value = Number(localStorage.getItem(heightKey)); if (Number.isFinite(value) && value >= PANEL_MIN_HEIGHT) savedHeight = value; } catch {}
    try { const saved = JSON.parse(localStorage.getItem(difficultyKey) || 'null'); if (saved && stasisLevels.includes(saved.stasis) && curves.some(c => c.value === saved.curve)) { stasis = saved.stasis; curve = saved.curve; } } catch {}
    measure();
    window.addEventListener('resize', measure);
    const observer = new ResizeObserver(measure);
    const overlay = panel.closest('.meter-overlay'); if (overlay) observer.observe(overlay);
    let unlisten: (() => void) | undefined; let disposed = false; let catalogVersion = ''; let fetchedAt: string | null | undefined; let request = 0;
    const markOffline = () => { offline = true; };
    window.addEventListener('offline', markOffline);
    const reload = () => { const id = ++request; void loadMonsters().then(data => { if (!disposed && id === request) monsters = data.monsters; }).catch(() => { if (!disposed && id === request) offline = true; }); };
    reload();
    void loadCatalog().then(value => { if (!disposed) catalog = value; }).catch(() => { if (!disposed) offline = true; }).finally(() => { if (!disposed) loading = false; });
    void subscribe(value => {
      state = value;
      if (!initialTab) { tab = value.monsters.length ? 'monsters' : 'dungeon'; initialTab = true; }
      const version = `${value.catalog.version}:${value.catalog.generatedAt}:${value.catalog.checkedAt}`;
      if (catalogVersion && version !== catalogVersion) void loadCatalog().then(value => { if (!disposed) catalog = value; }).catch(() => {});
      catalogVersion = version;
      const next = value.monsterData?.fetchedAt; if (next !== fetchedAt) { fetchedAt = next; reload(); }
    }).then(fn => { if (disposed) fn(); else unlisten = fn; }).catch(() => { if (!disposed) offline = true; });
    return () => { disposed = true; unlisten?.(); observer.disconnect(); window.removeEventListener('resize', measure); window.removeEventListener('offline', markOffline); };
  });
</script>

<div class="panel-shell">
<section class="panel" bind:this={panel} style:max-height={`${maxHeight}px`} aria-label="Monstres et donjon">
  <div class="tabs" role="tablist" aria-label="Aide de combat">
    <button type="button" role="tab" aria-selected={tab === 'monsters'} tabindex={tab === 'monsters' ? 0 : -1} class:active={tab === 'monsters'} on:keydown={tabKeys} on:click={() => tab = 'monsters'}>Monstres</button>
    <button type="button" role="tab" aria-selected={tab === 'dungeon'} tabindex={tab === 'dungeon' ? 0 : -1} class:active={tab === 'dungeon'} on:keydown={tabKeys} on:click={() => tab = 'dungeon'}>Donjon</button>
    {#if tab === 'monsters'}<div class="spacer"></div><button type="button" class="difficulty" data-testid="difficulty-trigger" bind:this={settingsTrigger} aria-expanded={settingsOpen} aria-controls="kiki-difficulty" title="Difficulté utilisée pour les PV et les dégâts" on:click={() => settingsOpen = !settingsOpen}><span>Stasis <b>{stasis}</b> · {curveLabel}</span><svg class:open={settingsOpen} width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 3.5 5 6.5 8 3.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg></button>{/if}
  </div>
  {#if tab === 'monsters' && settingsOpen}
    <div class="settings" id="kiki-difficulty">
      <span class="settings-label" id="kiki-stasis-label">Stasis</span>
      <!-- biome-ignore lint/a11y/useSemanticElements: Custom radio buttons implement roving focus and arrow-key selection. -->
      <div class="segmented stasis" role="radiogroup" aria-label="Stasis">{#each stasisLevels as level}<button type="button" role="radio" aria-checked={stasis === level} tabindex={stasis === level ? 0 : -1} on:click={() => setDifficulty(level, curve)} on:keydown={event => radioKeys(event, stasisLevels.length, stasisLevels.indexOf(stasis), index => setDifficulty(stasisLevels[index], curve))}>{level}</button>{/each}</div>
      <span class="settings-label">Donjon</span>
      <!-- biome-ignore lint/a11y/useSemanticElements: Custom radio buttons implement roving focus and arrow-key selection. -->
      <div class="segmented" role="radiogroup" aria-label="Type de donjon">{#each curves as option}<button type="button" role="radio" aria-checked={curve === option.value} tabindex={curve === option.value ? 0 : -1} title={option.label} on:click={() => setDifficulty(stasis, option.value)} on:keydown={event => radioKeys(event, curves.length, curves.findIndex(c => c.value === curve), index => setDifficulty(stasis, curves[index].value))}>{option.label}</button>{/each}</div>
    </div>
  {/if}
  {#if loading}<p class="muted" role="status">Chargement des données…</p>{/if}
  {#if offline}<p class="warning" role="alert">Fiches indisponibles hors ligne <button type="button" class="text-button" on:click={retryData} disabled={busy}>Réessayer</button></p>{/if}
  {#if error}<p class="warning" role="alert">{error} <button type="button" class="text-button" on:click={refresh}>Réessayer</button></p>{/if}
  {#if tab === 'monsters'}
    {#if !loading && !grouped.length}<p class="muted empty">Aucun monstre en combat</p>{/if}
    {#each fighters as {mob, info} (mob.breed)}
      {@const level = mob.level ?? info?.level[0] ?? 0}
      {@const source = monsterImages(info?.image, portrait(info?.name || mob.name))[imageStep[mob.breed] || 0]}
      {@const bonus = stasisBonus(Number(stasis))}
      <article class="sheet">
        {#if source}{#key source}<img class="mob-image" src={source} alt="" loading="lazy" referrerpolicy="no-referrer" on:error={() => nextImage(String(mob.breed))} />{/key}{:else}<span class="mob-image mob-fallback" aria-hidden="true">{(info?.name || mob.name).trim().charAt(0).toLocaleUpperCase('fr')}</span>{/if}
        <div class="identity"><strong class="name" title={info?.name || mob.name}>{info?.name || mob.name}</strong>{#if mob.count > 1}<span class="count">×{mob.count}</span>{/if}<span class="level">Niv. {mob.level ?? (info ? (info.level[0] === info.level[1] ? info.level[0] : `${info.level[0]}–${info.level[1]}`) : '?')}</span>{#if info}<strong class="hp">{format(hpAtLevel(info.hp, level, info.level[0], Number(stasis), curve))}<small> PV</small></strong>{/if}</div>
        {#if info}
          <div class="vitals">
            {#each labels as [key, label]}{@const score = scaleLevel(info.resistances[key] || [0,0], level, info.level[0])}{@const pct = resistancePercent(score)}<span class="res-chip" class:weak={pct <= 0} title={`Résistance ${label} : ${pct} % (${format(score)})`}><img src={`/assets/kikimeter/panel/res-${key}.png`} width="14" height="14" alt={`Résistance ${label}`} />{pct}<small>%</small></span>{/each}
            <span class="ap"><img src="/assets/kikimeter/panel/pa.png" width="14" height="14" alt="PA" title="PA" />{info.pa + bonus}<img src="/assets/kikimeter/panel/pm.png" width="14" height="14" alt="PM" title="PM" />{info.pm + bonus}</span>
            {#if info.armor > 0}<span class="armor" title="Armure">🛡 {format(info.armor)}</span>{/if}
          </div>
          {#if info.spells.length}
            <ul class="spells" aria-label={`Sorts de ${info.name}`}>
              {#each spellsByDanger(info, level, Number(stasis), curve) as {spell, hits, effects}}
                <li>
                  <span class="spell-name" title={spell.name}>{spell.name}</span>
                  <span class="spell-cost" title={`${spell.pa} PA`}><img class="picto" src="/assets/kikimeter/panel/pa.png" width="12" height="12" alt="PA" />{spell.pa}</span>
                  <span class="spell-range" title="Portée">{rangeLabel(spell.range)}<small> PO</small></span>
                  <span class="spell-hits">{#each hits.filter(hit => hit.value > 0) as hit}{@const icon = iconKeys[hit.element]}<span class="pill {hit.key}" title={`${hit.element} : ${format(hit.value)}`}>{#if icon}<img src={`/assets/kikimeter/panel/element-${icon}.png`} width="12" height="12" alt={hit.element} />{:else}{hit.element} {/if}{format(hit.value)}</span>{/each}</span>
                  {#if effects.length}<span class="spell-effects">{effects.join(' · ')}</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
        {:else}<p class="muted no-sheet">Fiche absente de Stratfu</p>{/if}
      </article>
    {/each}
    {#if inert.length}
      <!-- biome-ignore lint/a11y/useSemanticElements: Named display and action groups are not form fieldsets. -->
      <div role="group" class="inert" aria-label="Objets et invocations sans sorts">{#each inert as {mob, info} (mob.breed)}{@const source = monsterImages(info?.image, portrait(info?.name || mob.name))[imageStep[mob.breed] || 0]}<span class="inert-chip" title={`${info?.name || mob.name} : aucun sort`}>{#if source}{#key source}<img src={source} alt="" width="16" height="16" loading="lazy" referrerpolicy="no-referrer" on:error={() => nextImage(String(mob.breed))} />{/key}{/if}{info?.name || mob.name}{#if mob.count > 1} ×{mob.count}{/if}</span>{/each}</div>
    {/if}
  {:else}
    <div class="row entry">{#if dungeon && imagePath(dungeon.icon) && failedIcon !== dungeon.icon}<img class="portrait" src={imagePath(dungeon.icon)} alt="" on:error={() => failedIcon = dungeon?.icon ?? ''} />{:else if dungeon}<span class="portrait mob-fallback" aria-hidden="true"></span>{/if}<div><strong class="name">{dungeon?.name || 'Donjon'}</strong><div class="muted">{dungeon ? `Boss · ${dungeon.bossName}` : 'Choisir un donjon'}</div></div><div class="spacer"></div>{#if dungeon}<button type="button" class="text-button" on:click={() => picker = !picker}>Changer</button>{/if}{#if state.manual}<button type="button" class="text-button" on:click={() => pick(null)}>Auto</button>{/if}</div>
    {#if picker || !dungeon}<input type="search" placeholder="Rechercher un donjon" aria-label="Rechercher un donjon" bind:value={search} /><div class="choices">{#each filtered as option}<button type="button" class="text-button" on:click={() => pick(option.slug)}>{option.name}</button>{:else}<span class="muted">Aucun résultat</span>{/each}</div>
    {:else}
      {#if dungeon.mechanic && (dungeon.mechanic.title || dungeon.mechanic.text)}<section class="entry"><strong>{stripMarkup(dungeon.mechanic.title)}</strong><p>{stripMarkup(dungeon.mechanic.text)}</p>{#if dungeon.mechanic.warning}<p class="warning">{stripMarkup(dungeon.mechanic.warning)}</p>{/if}{#each dungeon.mechanic.items || [] as item}<p><strong>{stripMarkup(item.title)}</strong> {stripMarkup(item.text)}</p>{/each}</section>{/if}
      {#each dungeon.monsters as monster (monster.id)}<article class="entry"><strong>{stripMarkup(monster.name)}</strong><p>{stripMarkup(monster.text)}</p>{#if monster.warning}<p class="warning">{stripMarkup(monster.warning)}</p>{/if}{#each monster.phases || [] as phase}<details><summary>{stripMarkup(phase.title || phase.label)}</summary><p>{stripMarkup(phase.text)}</p>{#if phase.warning}<p class="warning">{stripMarkup(phase.warning)}</p>{/if}</details>{/each}{#each monster.customSections || [] as section}{#each section.choices || [] as choice}<details><summary>{stripMarkup(choice.label || choice.title)}</summary><p>{stripMarkup(choice.text)}</p>{#if choice.warning}<p class="warning">{stripMarkup(choice.warning)}</p>{/if}</details>{/each}{/each}{#each monster.items || [] as item}<p><strong>{stripMarkup(item.title)}</strong> {stripMarkup(item.text)}</p>{/each}</article>{/each}
    {/if}
  {/if}
  <footer><span title={`Stratégies Stratfu du ${dateFr(generated)} · vérifiées à ${timeFr(state.catalog.checkedAt)} · données Stratf'Overlay du ${dateFr(state.monsterData?.fetchedAt || state.monsterData?.generatedAt || '')}`}>{status}{state.catalog.checkedAt ? ` · vérifiées à ${timeFr(state.catalog.checkedAt)}` : ''} · source stratfu.fr</span><button type="button" class="text-button" on:click={refresh} disabled={busy}>Actualiser</button></footer>
</section>
<!-- svelte-ignore a11y-no-noninteractive-tabindex a11y-no-noninteractive-element-interactions -->
<!-- biome-ignore lint/a11y/useSemanticElements: This focusable separator supports pointer and keyboard resizing. -->
<div class="resize-grip" class:dragging={drag !== null} role="separator" aria-valuemin={PANEL_MIN_HEIGHT} aria-valuemax={autoMax} aria-valuenow={maxHeight} tabindex="0" aria-label="Régler la hauteur du panneau" title="Régler la hauteur du panneau" aria-orientation="horizontal" on:pointerdown={startResize} on:pointermove={moveResize} on:pointerup={endResize} on:pointercancel={endResize} on:keydown={keyboardResize} on:dblclick={resetHeight}><span></span></div>
</div>

<style>
  .panel { background: rgba(11,14,22,.96); border-radius: 8px; border-top: 1px solid rgba(255,255,255,.08); overflow-y: auto; scrollbar-width: thin; scrollbar-color: rgba(255,255,255,.18) transparent; color: rgba(245,247,249,.85); font-size: 11px; line-height: 1.35; font-variant-numeric: tabular-nums; }
  /* Trait fin de 2 px ; la zone de saisie (24 px) déborde, invisible, sur le bas du panneau. */
  .resize-grip { position:relative; z-index:1; height:8px; margin-top:-4px; width:100%; display:grid; place-items:center; cursor:ns-resize; touch-action:none; border-radius:4px; }
  footer span { flex:1; min-width:0; }
  .resize-grip::before { content:''; position:absolute; inset:-8px 0; }
  .resize-grip span { width:32px; height:2px; border-radius:1px; background:rgba(255,255,255,.22); transition:background .15s ease, width .15s ease; }
  .resize-grip:hover span, .resize-grip.dragging span, .resize-grip:focus-visible span { width:48px; background:rgba(82,201,239,.85); }
  .resize-grip:focus-visible { outline:1px solid #52c9ef; outline-offset:-1px; }
  .tabs,.row { display:flex; align-items:center; gap:5px; }
  button,input { font:inherit; color:inherit; } button { cursor:pointer; }
  button:focus-visible { outline:2px solid #52c9ef; outline-offset:1px; }
  .tabs button { min-height:44px; min-width:44px; background:transparent; border:0; border-bottom:2px solid transparent; color:rgba(245,247,249,.9); font-size:11px; letter-spacing:.08em; text-transform:uppercase; padding:9px 5px 7px; }
  .tabs button.active { color:#52c9ef; border-bottom-color:#52c9ef; font-weight:700; }
  /* Marge entre la ligne du personnage et le panneau Monstres. */
  .panel-shell { margin-top:8px; }
  /* Menu Stasis discret : texte + chevron, un fond léger seulement au survol ou ouvert. */
  .tabs .difficulty { display:inline-flex; align-items:center; gap:5px; min-height:26px; min-width:0; padding:0 6px; border:0; border-bottom:0; border-radius:6px; background:transparent; color:rgba(245,247,249,.78); font-size:11px; letter-spacing:0; text-transform:none; transition:background-color .15s ease, color .15s ease; }
  .tabs .difficulty:hover, .tabs .difficulty[aria-expanded="true"] { background:rgba(255,255,255,.08); color:white; }
  .difficulty b { color:white; } .difficulty svg { transition:transform .15s ease; } .difficulty svg.open { transform:rotate(180deg); }
  .settings { display:grid; grid-template-columns:auto 1fr; align-items:center; gap:6px 8px; padding:8px 2px; border-bottom:1px solid rgba(255,255,255,.05); }
  .settings-label { color:rgba(245,247,249,.9); font-size:11px; letter-spacing:.08em; text-transform:uppercase; }
  .segmented { display:flex; padding:2px; gap:2px; border-radius:8px; background:rgba(0,0,0,.25); }
  .choices button { text-align:left; }
  .segmented button { flex:1 1 0; min-width:0; min-height:44px; padding:0 4px; border:0; border-radius:6px; background:transparent; color:rgba(245,247,249,.7); font-size:11px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .segmented.stasis { display:grid; grid-template-columns: repeat(5, minmax(44px, 1fr)); }
  .segmented.stasis button { font-size:11px; }
  .segmented button:hover { background:rgba(255,255,255,.08); color:white; }
  .segmented button[aria-checked="true"] { background:#52c9ef; color:#0d1b22; font-weight:700; }
  .segmented button:focus-visible { outline-offset:-2px; outline-color:white; }
  input { min-height:44px; background:rgba(255,255,255,.075); border:0; border-radius:4px; padding:4px; font-size:11px; width:100%; margin-top:5px; }
  .spacer { flex:1; } .entry { padding:7px 2px; border-bottom:1px solid rgba(255,255,255,.05); } .portrait { width:30px; height:30px; border-radius:50%; object-fit:cover; }
  .name { color:white; font-size:12px; } .muted,footer { color:rgba(245,247,249,.9); font-size:11px; } .empty { padding:8px 2px; }
  p { margin:4px 0; }
  .sheet { display:grid; grid-template-columns:36px minmax(0,1fr); column-gap:8px; row-gap:4px; padding:7px 2px; border-bottom:1px solid rgba(255,255,255,.05); }
  .mob-image { grid-row:1 / span 2; width:36px; height:36px; border-radius:8px; background:rgba(255,255,255,.06); object-fit:contain; }
  .mob-fallback { display:grid; place-items:center; color:rgba(245,247,249,.7); font-weight:700; font-size:15px; }
  .identity { display:flex; align-items:baseline; gap:6px; min-width:0; }
  .identity .name { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; min-width:0; }
  .count { color:#8ee3fa; font-weight:700; font-size:11px; } .level { color:rgba(245,247,249,.9); font-size:11px; white-space:nowrap; }
  .hp { margin-left:auto; color:white; font-size:13px; white-space:nowrap; } .hp small { font-size:11px; color:rgba(245,247,249,.9); font-weight:600; }
  .vitals { display:flex; align-items:center; flex-wrap:wrap; gap:3px; }
  .res-chip { display:inline-flex; align-items:center; gap:2px; min-width:44px; padding:1px 4px 1px 2px; border-radius:4px; background:rgba(255,255,255,.07); font-weight:700; color:white; white-space:nowrap; }
  .res-chip small { font-size:11px; font-weight:600; color:rgba(245,247,249,.9); } .res-chip.weak { color:#f6b26b; }
  .res-chip img, .pill img, .picto, .ap img, .inert-chip img { display:inline-block; vertical-align:middle; flex:none; }
  .inert-chip img { border-radius:3px; object-fit:contain; }
  .ap { display:inline-flex; align-items:center; gap:2px; margin-left:auto; font-weight:700; color:white; } .ap img:nth-of-type(2) { margin-left:5px; }
  .armor { color:rgba(245,247,249,.7); font-size:11px; white-space:nowrap; }
  .spells { grid-column:1 / -1; list-style:none; margin:2px 0 0; padding:0; display:grid; grid-template-columns:minmax(0,1fr) auto auto auto; column-gap:8px; }
  .spells li { display:contents; }
  .spells li > span:not(.spell-effects) { padding:3px 0; border-top:1px solid rgba(255,255,255,.04); display:flex; align-items:center; }
  .spells li > .spell-name { display:block; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:rgba(245,247,249,.92); }
  .spell-cost { gap:2px; color:rgba(245,247,249,.75); justify-content:flex-end; }
  .spell-range { color:rgba(245,247,249,.75); justify-content:flex-end; white-space:nowrap; } .spell-range small { font-size:11px; color:rgba(245,247,249,.9); }
  .spell-hits { gap:3px; justify-content:flex-end; flex-wrap:wrap; }
  .spell-effects { grid-column:1 / -1; color:rgba(245,247,249,.9); font-size:11px; padding:0 0 3px 8px; margin-top:-2px; }
  .pill { display:inline-flex; align-items:center; gap:2px; font-size:11px; font-weight:700; border-radius:4px; padding:1px 4px 1px 2px; background:rgba(255,255,255,.1); color:white; white-space:nowrap; } .pill.fire { background:#f0754f44; } .pill.water { background:#4fb3f044; } .pill.earth { background:#c59a5b44; } .pill.air { background:#5fd39a44; }
  .no-sheet { margin:0; align-self:center; }
  .inert { display:flex; flex-wrap:wrap; gap:4px; padding:7px 2px; border-bottom:1px solid rgba(255,255,255,.05); }
  .inert-chip { display:inline-flex; align-items:center; gap:4px; padding:2px 6px 2px 3px; border-radius:10px; background:rgba(255,255,255,.05); color:rgba(245,247,249,.9); font-size:11px; }
  .text-button { min-height:44px; min-width:44px; border:0; border-radius:6px; background:transparent; color:rgba(245,247,249,.72); font-size:11px; padding:4px 6px; } .text-button:hover { background:rgba(255,255,255,.09); } .choices { max-height:150px; overflow:auto; display:flex; flex-direction:column; align-items:stretch; } .warning { border-left:2px solid #d6a441; padding-left:6px; } summary { min-height:44px; display:flex; align-items:center; color:#8ee3fa; cursor:pointer; }
  footer { display:flex; align-items:center; gap:6px; padding:6px 2px; font-size:11px; }
</style>
