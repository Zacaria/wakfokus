<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { cn } from '$lib/utils';

  type Option = {
    value: string;
    label: string;
  };

  export let value: string;
  export let options: Option[] = [];
  export let placeholder = 'Sélectionner';
  export let disabled = false;
  export let className = '';

  const dispatch = createEventDispatcher<{ change: string }>();

  function handleChange(event: Event) {
    const target = event.target as HTMLSelectElement;
    value = target.value;
    dispatch('change', value);
  }
</script>

<div class={cn('relative', className)}>
  <select
    class="w-full appearance-none rounded-md border border-input bg-background px-3 py-2 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
    bind:value
    on:change={handleChange}
    {disabled}
  >
    <option value="" disabled>
      {placeholder}
    </option>
    {#each options as option}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
  <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-muted-foreground">▾</span>
</div>
