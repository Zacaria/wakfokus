<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { cn } from '$lib/utils';

  export let checked = false;
  export let disabled = false;
  export let className = '';
  export let ariaLabel: string | undefined = undefined;
  const dispatch = createEventDispatcher<{ change: boolean }>();

  function onToggle() {
    if (disabled) return;
    checked = !checked;
    dispatch('change', checked);
  }
</script>

<button
  type="button"
  role="checkbox"
  aria-checked={checked}
  aria-label={ariaLabel}
  class={cn(
    'flex h-5 w-5 items-center justify-center rounded-sm border border-input bg-background text-sm transition focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring',
    checked ? 'bg-primary text-primary-foreground' : 'text-muted-foreground',
    disabled && 'cursor-not-allowed opacity-50',
    className
  )}
  {disabled}
  on:click={onToggle}
>
  {#if checked}
    ✓
  {/if}
</button>
