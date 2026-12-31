<script lang="ts">
  import { cn } from '$lib/utils';
  import type { ToastMessage } from './store';
  import { dismiss } from './store';

  export let toast: ToastMessage;
</script>

<div role="status" class={cn('toast pointer-events-auto flex min-h-14 min-w-[280px] items-center gap-3 rounded-md py-2 pl-4 pr-2 shadow-lg', toast.variant === 'error' ? 'toast-error' : toast.variant === 'success' ? 'toast-success' : '')}>
  <div class="flex-1">
    <p class="text-sm font-semibold">{toast.title}</p>
    {#if toast.description}
      <p class="mt-1 text-sm opacity-90">{toast.description}</p>
    {/if}
  </div>
  {#if toast.action}
    <button type="button" class="min-h-[44px] rounded-md border border-current px-3 font-semibold" on:click={() => { toast.action?.run(); dismiss(toast.id); }}>{toast.action.label}</button>
  {/if}
  <button type="button" aria-label="Fermer" class="min-h-[44px] min-w-[44px] text-sm opacity-80 transition hover:opacity-100" on:click={() => dismiss(toast.id)}>
    ×
  </button>
</div>
<style>
.toast { background: var(--panel); color: hsl(var(--foreground)); border: 1px solid var(--line); border-left: 3px solid var(--wakfu-accent); }
.toast-success { border-left-color: var(--ok); }
.toast-error { border-left-color: var(--danger); }
</style>
