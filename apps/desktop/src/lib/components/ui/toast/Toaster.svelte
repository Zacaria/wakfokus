<script lang="ts">
  import { toasts } from './store';
  import Toast from './Toast.svelte';
  import { fly } from 'svelte/transition';
</script>

<div aria-live="polite" class="pointer-events-none fixed inset-0 flex items-end justify-end p-6">
  <div class="flex flex-col gap-3">
    {#each $toasts as entry (entry.id)}
      <div in:fly={{ x: 24, duration: 150 }} out:fly={{ x: 24, duration: 150 }}>
        <Toast toast={entry} />
      </div>
    {/each}
  </div>
</div>
