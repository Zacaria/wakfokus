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
</script>

{#if current === value}
  <div role="tabpanel" id={`panel-${value}`} aria-labelledby={`tab-${value}`} tabindex="0" class={cn('rounded-md border border-border p-4', className)}>
    <slot />
  </div>
{/if}