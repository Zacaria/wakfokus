<script lang="ts">
  import { nudgeKikimeter, setKikimeterClickThrough } from "$lib/api";
  import { keyboardNudge } from "$lib/kikimeter";

  let recovering = false;
  let errorMessage = "";

  async function recover() {
    if (recovering) return;
    recovering = true;
    try {
      await setKikimeterClickThrough(false);
      errorMessage = "";
    } catch (error) {
      errorMessage = String(error);
    } finally {
      recovering = false;
    }
  }

  function moveWithKeyboard(event: KeyboardEvent) {
    const movement = keyboardNudge(event.key, event.shiftKey);
    if (!movement) return;
    event.preventDefault();
    void nudgeKikimeter(movement.x, movement.y).catch((error) => {
      errorMessage = String(error);
    });
  }
</script>

<button
  class="overlay-drag-handle"
  class:error={Boolean(errorMessage)}
  type="button"
  aria-label={errorMessage ? "Recovery failed; click to retry disabling click-through" : "Move Kikimeter overlay; click to disable click-through"}
  title={errorMessage || "Drag to move the overlay; click to disable click-through"}
  data-tauri-drag-region
  disabled={recovering}
  on:click={() => void recover()}
  on:keydown={moveWithKeyboard}
>
  <svg viewBox="0 0 24 8" aria-hidden="true"><circle cx="7" cy="2" r="1.2"/><circle cx="12" cy="2" r="1.2"/><circle cx="17" cy="2" r="1.2"/><circle cx="7" cy="6" r="1.2"/><circle cx="12" cy="6" r="1.2"/><circle cx="17" cy="6" r="1.2"/></svg>
</button>

<style>
  :global(*) { box-sizing: border-box; }
  :global(html), :global(body), :global(#app) { width: 100%; height: 100%; margin: 0; overflow: hidden; background: transparent; }
  .overlay-drag-handle { width: 30px; min-width: 30px; height: 30px; min-height: 30px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: rgba(29,30,34,.42); color: rgba(245,247,249,.82); box-shadow: 0 2px 8px rgba(0,0,0,.18); cursor: grab; }
  .overlay-drag-handle:hover { color: white; background: rgba(50,51,55,.72); }
  .overlay-drag-handle:focus-visible { outline: 2px solid rgba(255,255,255,.72); outline-offset: -2px; }
  .overlay-drag-handle.error { color: #ff8f8f; box-shadow: inset 0 0 0 1px rgba(255,90,90,.72), 0 2px 8px rgba(0,0,0,.18); }
  .overlay-drag-handle:disabled { opacity: .7; }
  svg { width: 17px; height: 8px; fill: currentColor; pointer-events: none; }
</style>
