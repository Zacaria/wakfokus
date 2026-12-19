<script lang="ts">
  import { cn } from '$lib/utils';

  export let variant: 'default' | 'secondary' | 'outline' | 'ghost' | 'destructive' = 'default';
  export let size: 'default' | 'sm' | 'lg' | 'icon' = 'default';
  export let type: 'button' | 'submit' = 'button';
  export let disabled = false;
  export let className = '';

  const variantClasses: Record<typeof variant, string> = {
    default: 'bg-primary text-primary-foreground hover:bg-primary/80',
    secondary: 'bg-secondary text-secondary-foreground hover:bg-secondary/80',
    outline: 'border border-input bg-transparent hover:bg-accent hover:text-accent-foreground',
    ghost: 'hover:bg-accent hover:text-accent-foreground',
    destructive: 'border border-danger bg-transparent text-danger hover:bg-danger/10',
  };

  const sizeClasses: Record<typeof size, string> = {
    default: 'min-h-11 px-4 py-2',
    sm: 'min-h-11 rounded-md px-3',
    lg: 'min-h-11 rounded-md px-8',
    icon: 'h-11 w-11',
  };
</script>

<button
  type={type}
  class={cn(
    'inline-flex items-center justify-center whitespace-nowrap rounded-md text-sm font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50',
    variantClasses[variant],
    sizeClasses[size],
    className
  )}
  {disabled}
  on:click
>
  <slot />
</button>