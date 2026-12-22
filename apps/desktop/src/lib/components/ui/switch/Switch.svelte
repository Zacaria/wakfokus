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
    'switch inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border border-transparent transition-colors focus-visible:ring-2 focus-visible:ring-ring',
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
<style>
.switch { position: relative; border-color: var(--line); }
.switch::before { content: ''; position: absolute; inset: -11px 0; }
.switch[aria-checked="true"] { background-color: hsl(var(--primary)); background-image: var(--dz-accent-3); }
</style>
