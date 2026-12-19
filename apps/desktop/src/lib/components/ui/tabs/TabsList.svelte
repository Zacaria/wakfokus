<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { animate } from 'motion';
  import { motionScale } from '$lib/motion';
  import { cn } from '$lib/utils';
  import { useTabsContext } from './context';
  import { tabIndexForKey } from './navigation';
  export let className = '';
  export let ariaLabel = '';
  const ctx = useTabsContext();
  const selected = ctx.value;
  let list: HTMLDivElement;
  let ink: HTMLSpanElement;
  let mounted = false;
  let animation: ReturnType<typeof animate> | undefined;
  let positioned = false;

  async function position(value: string) {
    await tick();
    if (!mounted) return;
    const tab = Array.from(list.querySelectorAll<HTMLButtonElement>('[role="tab"]')).find((item) => item.dataset.value === value);
    if (!tab) return;
    animation?.stop();
    const x = tab.offsetLeft;
    const width = tab.offsetWidth;
    if (!positioned) {
      ink.style.transform = `translateX(${x}px)`;
      ink.style.width = `${width}px`;
      positioned = true;
    } else {
      animation = animate(ink, { transform: `translateX(${x}px)`, width: `${width}px` }, { duration: 0.35 * motionScale() });
    }
  }
  $: if (mounted) void position($selected);

  function keydown(event: KeyboardEvent) {
    if (!['ArrowRight', 'ArrowLeft', 'Home', 'End'].includes(event.key)) return;
    const tabs = Array.from(list.querySelectorAll<HTMLButtonElement>('[role="tab"]:not(:disabled)'));
    if (!tabs.length) return;
    event.preventDefault();
    const index = tabs.findIndex((tab) => tab === document.activeElement);
    const next = tabIndexForKey(event.key, index, tabs.length);
    if (next === null) return;
    const tab = tabs[next];
    if (tab.dataset.value) ctx.setValue(tab.dataset.value);
    tab.focus();
  }
  onMount(() => {
    mounted = true;
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => void position($selected));
    observer?.observe(list);
    for (const tab of list.querySelectorAll('[role="tab"]')) observer?.observe(tab);
    void position($selected);
    return () => { mounted = false; observer?.disconnect(); animation?.stop(); };
  });
</script>

<!-- svelte-ignore a11y-no-noninteractive-element-interactions -->
<div role="tablist" tabindex="-1" aria-label={ariaLabel || undefined} on:keydown={keydown} class={cn('tabs-scroll', className)}>
  <div bind:this={list} class="tabs-inner">
    <slot />
    <span bind:this={ink} class="ink" aria-hidden="true"></span>
  </div>
</div>

<style>
.tabs-scroll { overflow-x: auto; scrollbar-width: none; }
.tabs-scroll::-webkit-scrollbar { display: none; }
.tabs-inner { position: relative; display: flex; width: max-content; min-width: 100%; border-bottom: 1px solid var(--line); }
.ink { position: absolute; bottom: 0; left: 0; height: 3px; width: 0; background: linear-gradient(90deg, hsl(var(--primary)), var(--stasis)); pointer-events: none; }
</style>
