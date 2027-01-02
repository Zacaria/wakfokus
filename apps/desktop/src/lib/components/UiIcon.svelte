<script lang="ts">
  type IconName =
    | "bag"
    | "coin"
    | "person"
    | "activity"
    | "crosshair"
    | "folder"
    | "pause"
    | "play"
    | "reset"
    | "skull"
    | "spark"
    | "swords"
    | "trash";

  export let name: IconName;
  export let className = "h-5 w-5";
</script>

<svg
  class={className}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#if name === "bag"}
    <path d="M8 8V6a4 4 0 0 1 8 0v2m-11 0h14l1 13H4z" />
  {:else if name === "coin"}
    <circle cx="12" cy="12" r="9" /><path d="M12 6v12m3-9c0-2-6-2-6 0s6 2 6 5-6 3-6 0" />
  {:else if name === "person"}
    <circle cx="12" cy="8" r="4" /><path d="M4 21a8 8 0 0 1 16 0" />
  {:else if name === "activity"}
    <path d="M3 12h4l2-6 4 12 2-6h6" />
  {:else if name === "crosshair"}
    <circle cx="12" cy="12" r="6" />
    <path d="M12 2v4m0 12v4M2 12h4m12 0h4" />
  {:else if name === "folder"}
    <path d="M3 7.5h7l2-2h9v13H3z" />
  {:else if name === "pause"}
    <path d="M9 7v10M15 7v10" />
  {:else if name === "play"}
    <path d="m9 7 8 5-8 5z" />
  {:else if name === "reset"}
    <path d="M4 8v5h5" />
    <path d="M5.5 13a7 7 0 1 0 1.8-6.7L4 9" />
  {:else if name === "skull"}
    <path d="M6.5 17v-2.1a7 7 0 1 1 11 0V17l-2 2H8.5z" />
    <circle cx="9.5" cy="12" r="1" />
    <circle cx="14.5" cy="12" r="1" />
    <path d="M10 19v2m4-2v2" />
  {:else if name === "spark"}
    <path d="m12 3 1.4 4.6L18 9l-4.6 1.4L12 15l-1.4-4.6L6 9l4.6-1.4z" />
    <path d="m18.5 15 .7 2.3 2.3.7-2.3.7-.7 2.3-.7-2.3-2.3-.7 2.3-.7z" />
  {:else if name === "swords"}
    <path d="m5 4 7 7-3 3-7-7V4zM12 11l7-7 2 1-1 2-7 7" />
    <path d="m7 14-3 3m13-3 3 3m-5-1 3 3" />
  {:else if name === "trash"}
    <path d="M4 7h16M9 7V4h6v3m3 0-1 13H7L6 7m4 4v5m4-5v5" />
  {/if}
</svg>
