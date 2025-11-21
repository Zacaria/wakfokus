<script lang="ts">
  import { cn } from '$lib/utils';
  import type { ToastMessage } from './store';
  import { dismiss } from './store';

  export let toast: ToastMessage;

  const variantClasses: Record<string, string> = {
    default: 'bg-card text-card-foreground',
    success: 'bg-emerald-500/90 text-white',
    warning: 'bg-amber-500/90 text-white',
    error: 'bg-destructive text-destructive-foreground',
  };
</script>

<div class={cn('flex min-w-[280px] items-start gap-3 rounded-md p-4 shadow-lg', variantClasses[toast.variant ?? 'default'])}>
  <div class="flex-1">
    <p class="text-sm font-semibold">{toast.title}</p>
    {#if toast.description}
      <p class="mt-1 text-sm opacity-90">{toast.description}</p>
    {/if}
  </div>
  <button class="text-sm opacity-80 transition hover:opacity-100" on:click={() => dismiss(toast.id)}>
    ×
  </button>
</div>
