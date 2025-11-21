<script lang="ts">
  import { onDestroy } from 'svelte';
  import { cn } from '$lib/utils';
  import { useTabsContext } from './context';

  export let value: string;
  export let className = '';
  const ctx = useTabsContext();
  let current = value;
  const unsubscribe = ctx.value.subscribe((val) => (current = val));
  onDestroy(unsubscribe);

  function activate() {
    ctx.setValue(value);
  }
</script>

<button
  type="button"
  class={cn(
    'inline-flex items-center justify-center whitespace-nowrap rounded-sm px-3 py-1.5 text-sm font-medium transition focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring',
    current === value ? 'bg-background text-foreground shadow-sm' : 'text-muted-foreground hover:text-foreground',
    className
  )}
  on:click={activate}
>
  <slot />
</button>
