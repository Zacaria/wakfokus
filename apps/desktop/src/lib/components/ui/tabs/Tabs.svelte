<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { createTabsContext } from './context';
  import { cn } from '$lib/utils';

  export let value: string;
  export let className = '';

  const dispatch = createEventDispatcher<{ change: string }>();
  const ctx = createTabsContext(value, (next) => dispatch('change', next));

  $: ctx.value.set(value);
</script>

<div class={cn('flex flex-col gap-4', className)}>
  <slot />
</div>
