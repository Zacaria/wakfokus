<script lang="ts">
  import { onDestroy } from 'svelte';
  import { cn } from '$lib/utils';
  import { useTabsContext } from './context';
  export let value: string;
  export let className = '';
  export let badge = 0;
  const ctx = useTabsContext();
  let current = value;
  const unsubscribe = ctx.value.subscribe((val) => (current = val));
  onDestroy(unsubscribe);
</script>

<button type="button" role="tab" id={`tab-${value}`} data-value={value}
  aria-selected={current === value} aria-controls={`panel-${value}`}
  tabindex={current === value ? 0 : -1}
  class={cn('inline-flex min-h-11 items-center justify-center gap-2 whitespace-nowrap px-4 text-sm font-medium transition-colors', current === value ? 'text-foreground' : 'text-muted-foreground hover:text-foreground', className)}
  on:click={() => ctx.setValue(value)}>
  <slot />
  {#if badge > 0}<span role="img" class="badge" aria-label={`${badge} en attente`}>{badge}</span>{/if}
</button>
<style>
.badge { border-radius: 999px; padding: 1px 7px; color: hsl(var(--primary-foreground)); background: hsl(var(--primary)); font-size: 0.75rem; }
</style>
