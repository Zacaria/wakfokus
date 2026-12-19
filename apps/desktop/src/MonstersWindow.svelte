<script lang="ts">
  import { onMount } from 'svelte';
  import './stratfu.css';
  import { subscribe, loadCatalog, loadMonsters } from './lib/stratfu-client';
  import { emptyState, dateFr, findDungeon, imagePath, hpAtLevel, scaleLevel, resistancePercent, damageAtLevel, stripMarkup, elementKeys, type Monster, type Catalog, type StratfuState, type Curve } from './lib/stratfu';

  let state: StratfuState = emptyState;
  let catalog: Catalog = {generatedAt:'', dungeons:[]};
  let monsters: Record<string, Monster> = {};
  let stasis = 3;
  let curve: Curve = 'salles';
  let error = '';
  const labels = [['fire','Feu'],['water','Eau'],['earth','Terre'],['air','Air']];
  const format = (n: number) => n.toLocaleString('fr-FR');
  $: grouped = Object.values(state.monsters.reduce<Record<string, {breed:number; name:string; level:number|null; count:number}>>((all, mob) => {
    const existing = all[mob.breed];
    if (existing) { existing.count++; if (existing.level === null) existing.level = mob.level; }
    else all[mob.breed] = {...mob, count:1};
    return all;
  }, {}));
  $: dungeon = findDungeon(catalog.dungeons, state.dungeonSlug);
  function portrait(dungeon: Catalog['dungeons'][number] | undefined, name: string) { return imagePath(dungeon?.monsters.find(m => m.name.toLocaleLowerCase('fr') === name.toLocaleLowerCase('fr'))?.portrait); }
  function hideImage(event: Event) { (event.currentTarget as HTMLImageElement).style.display = 'none'; }
  onMount(() => {
    let unlisten: (() => void) | undefined; let disposed = false;
    let fetchedAt: string | null | undefined;
    let request = 0;
    const reload = () => { const id = ++request; void loadMonsters().then(data => { if (!disposed && id === request) monsters = data.monsters; }).catch(() => { if (!disposed && id === request) error = 'Données des monstres indisponibles'; }); };
    reload();
    void subscribe(value => { state = value; const next = value.monsterData?.fetchedAt; if (next !== fetchedAt) { fetchedAt = next; reload(); } }).then(fn => { if (disposed) fn(); else unlisten = fn; }).catch(() => error = 'État du combat indisponible');
    void loadCatalog().then(value => catalog = value).catch(() => {});
    return () => { disposed = true; unlisten?.(); };
  });
</script>

<main class="stratfu" aria-label="Monstres en combat">
  <header data-tauri-drag-region><div><h1>Monstres</h1><span class="muted">Combat en cours</span></div><div class="spacer"></div><label>Stasis <select bind:value={stasis} aria-label="Stasis">{#each Array.from({length:10}, (_, i) => i + 1) as level}<option value={level}>{level}</option>{/each}</select></label></header>
  <div class="row muted" style="margin-bottom:8px"><label>Type <select bind:value={curve} aria-label="Type de donjon"><option value="salles">3 ou 4 salles</option><option value="duo">2 salles ou 3 joueurs</option><option value="ub">Boss ultime</option></select></label></div>
  {#if error}<p class="warning">{error}</p>{/if}
  {#if !grouped.length}<div class="card muted">Aucun monstre en combat</div>{/if}
  {#each grouped as mob (mob.breed)}
    {@const info = monsters[mob.breed]}
    {@const level = mob.level ?? info?.level[0] ?? 0}
    <article class="card">
      <div class="row">
        {#if portrait(dungeon, info?.name || mob.name)}<img class="portrait" src={portrait(dungeon, info?.name || mob.name)} alt="" on:error={hideImage} />{/if}
        <div><h2>{info?.name || mob.name} {#if mob.count > 1}×{mob.count}{/if}</h2><div class="muted">Niveau {mob.level ?? (info ? `${info.level[0]}–${info.level[1]}` : 'inconnu')}</div></div>
        {#if info}<div class="spacer"></div><strong>{format(hpAtLevel(info.hp, level, info.level[0], Number(stasis), curve))} PV</strong>{/if}
      </div>
      {#if info}
        <div class="stat-grid">{#each labels as [key, label]}{@const score = scaleLevel(info.resistances[key] || [0,0], level, info.level[0])}<span class={key}>{label}<br />{format(score)} · {resistancePercent(score)} %</span>{/each}</div>
        <p class="muted">{info.pa + (stasis >= 10 ? 3 : stasis >= 9 ? 2 : stasis >= 5 ? 1 : 0)} PA · {info.pm + (stasis >= 10 ? 3 : stasis >= 9 ? 2 : stasis >= 5 ? 1 : 0)} PM{#if info.armor > 0} · {format(info.armor)} armure{/if}</p>
        {#each info.spells.filter(spell => spell.damage.length) as spell}
          <div class="spell"><strong>{spell.name}</strong> <span class="muted">· {spell.pa} PA · {spell.range[0]}–{spell.range[1]} PO</span><div class="chips">{#each spell.damage as damage}{@const key = elementKeys[damage.element] || ''}{@const mastery = key ? info.mastery[key] || 0 : Math.max(0, ...Object.values(info.mastery))}<span class="chip {key}">{damage.element} {format(damageAtLevel(damage, level, mastery, Number(stasis), curve))}</span>{/each}</div>{#if spell.effects.length}<p class="muted">{stripMarkup(spell.effects.join(' · '))}</p>{/if}</div>
        {/each}
      {:else}<p class="muted">Statistiques indisponibles</p>{/if}
    </article>
  {/each}
  <footer>Données Stratf'Overlay (stratfu.fr) · {dateFr(state.monsterData?.fetchedAt || state.monsterData?.generatedAt || '')}</footer>
</main>
