<script context="module" lang="ts">
  let nextId = 0;
</script>

<script lang="ts">
  import { createEventDispatcher, onMount, tick } from 'svelte';
  import { fade } from 'svelte/transition';
  import { cn } from '$lib/utils';
  import { nextIndex } from './listbox';

  type Option = { value: string; label: string };
  export let value: string;
  export let options: Option[] = [];
  export let placeholder = 'Sélectionner';
  export let disabled = false;
  export let className = '';

  const dispatch = createEventDispatcher<{ change: string }>();
  const listId = `select-listbox-${++nextId}`;
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let list: HTMLDivElement;
  let open = false;
  let active = -1;
  $: selected = options.find((option) => option.value === value);
  $: if (disabled && open) open = false;
  $: if (open && active >= options.length) active = options.length - 1;

  onMount(() => {
    const outside = (event: PointerEvent) => {
      if (open && event.target instanceof Node && !root.contains(event.target)) open = false;
    };
    window.addEventListener('pointerdown', outside);
    return () => window.removeEventListener('pointerdown', outside);
  });

  async function show() {
    if (disabled) return;
    const selectedIndex = options.findIndex((option) => option.value === value);
    active = selectedIndex >= 0 ? selectedIndex : options.length ? 0 : -1;
    open = true;
    await tick();
    list?.focus();
    scrollActive();
  }

  function close(restoreFocus = true) {
    open = false;
    if (restoreFocus) trigger?.focus();
  }

  function scrollActive() {
    if (active >= 0) document.getElementById(`${listId}-option-${active}`)?.scrollIntoView({ block: 'nearest' });
  }

  function choose(index: number) {
    const option = options[index];
    if (!option) return;
    if (value !== option.value) {
      value = option.value;
      dispatch('change', value);
    }
    close();
  }

  function triggerKey(event: KeyboardEvent) {
    if (['Enter', ' ', 'ArrowDown', 'ArrowUp'].includes(event.key)) {
      event.preventDefault();
      if (!open) void show();
      else close();
    }
  }

  async function listKey(event: KeyboardEvent) {
    const index = nextIndex(event.key, active, options.length);
    if (index !== null) {
      event.preventDefault();
      active = index;
      await tick();
      scrollActive();
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      choose(active);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      close();
    } else if (event.key === 'Tab') {
      // Let the browser move focus before removing the focused listbox.
      setTimeout(() => close(false), 0);
    }
  }
</script>

<div class={cn('relative', className)} bind:this={root}>
  <button
    type="button"
    bind:this={trigger}
    {disabled}
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={listId}
    on:click={() => open ? close() : show()}
    on:keydown={triggerKey}
    class="flex min-h-9 w-full items-center justify-between gap-2 rounded-md border border-input bg-background px-3 py-2 text-left text-sm shadow-sm focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50"
  >
    <span class={cn('truncate', !selected && 'text-muted-foreground')}>{selected?.label ?? placeholder}</span>
    <svg aria-hidden="true" class={cn('h-4 w-4 shrink-0 text-muted-foreground transition-transform', open && 'rotate-180')} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6" /></svg>
  </button>
  {#if open}
    <div
      id={listId}
      bind:this={list}
      role="listbox"
      tabindex="-1"
      aria-label={selected?.label ?? placeholder}
      aria-activedescendant={active >= 0 ? `${listId}-option-${active}` : undefined}
      on:keydown={listKey}
      transition:fade={{ duration: 100 }}
      class="absolute left-0 top-full z-50 mt-1 max-h-64 w-full overflow-auto rounded-md border border-input bg-popover p-1 text-sm text-popover-foreground shadow-md focus:outline-none"
    >
      {#each options as option, index}
        <!-- svelte-ignore a11y-click-events-have-key-events -->
        <div
          id={`${listId}-option-${index}`}
          role="option"
          tabindex="-1"
          aria-selected={option.value === value}
          on:mouseenter={() => active = index}
          on:click={() => choose(index)}
          class={cn('flex min-h-8 cursor-pointer items-center justify-between gap-2 rounded-sm px-2 py-1.5', active === index && 'bg-accent text-accent-foreground')}
        >
          <span>{option.label}</span>
          {#if option.value === value}
            <svg aria-hidden="true" class="h-4 w-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 4 4L19 6" /></svg>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>
