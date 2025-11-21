<script lang="ts">
  import { cn } from '$lib/utils';
  export let className = '';
</script>

<div class={cn('inline-flex h-10 items-center justify-center rounded-md bg-muted p-1 text-muted-foreground', className)}>
  <slot />
</div>
