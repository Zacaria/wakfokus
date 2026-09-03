<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { cn } from '$lib/utils';

  export let checked = false;
  export let disabled = false;
  export let className = '';
  export let ariaLabel: string | undefined = undefined;
  const dispatch = createEventDispatcher<{ change: boolean }>();

  function toggle() {
    if (disabled) return;
    checked = !checked;
    dispatch('change', checked);
  }
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={ariaLabel}
  class={cn(
    'inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border border-transparent transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring',
    checked ? 'bg-primary' : 'bg-muted',
    disabled && 'cursor-not-allowed opacity-60',
    className
  )}
  {disabled}
  on:click={toggle}
>
  <span
    class={cn(
      'pointer-events-none inline-block h-5 w-5 transform rounded-full bg-background shadow-lg ring-0 transition',
      checked ? 'translate-x-5' : 'translate-x-0'
    )}
  />
</button>
