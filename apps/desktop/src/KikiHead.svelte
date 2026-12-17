<script lang="ts">
  import { onDestroy } from "svelte";
  import { headFrames, headSheet, resolveAppearance, type HeadExpression, type HeadSex } from "$lib/kikimeter";
  import { tintedSheet } from "$lib/kikiTint";
  export let breed: number | null | undefined;
  export let sex: HeadSex | null | undefined = null;
  export let hair: string | null | undefined = null;
  export let skin: string | null | undefined = null;
  export let expression: HeadExpression = "rest";
  export let playKey: string | number = 0;
  export let size = 30;
  export let className = "";

  let displayed: { url: string; frames: number } | null = null;
  let timer: ReturnType<typeof setTimeout>;
  let request = 0;
  $: appearance = resolveAppearance(breed, { sex, hair_color: hair, skin_color: skin });
  $: sheet = appearance && headSheet(breed, appearance.sex, expression);
  $: frames = appearance ? headFrames(breed, appearance.sex, expression) : 1;
  $: schedule(sheet, frames, appearance?.hair ?? null, appearance?.skin ?? "#ffffff");

  function schedule(url: string | null, count: number, hairColor: string | null, skinColor: string) {
    clearTimeout(timer);
    const current = ++request;
    if (!url) return;
    // Coalesce rapid colour-picker input while leaving the last complete sheet visible.
    timer = setTimeout(() => {
      void tintedSheet(url, count, hairColor, skinColor).then(result => {
        if (current === request) displayed = { url: result, frames: count };
      }).catch(error => console.error("Could not compose Kikimeter head", error));
    }, 30);
  }
  onDestroy(() => { clearTimeout(timer); request++; });
</script>

{#if appearance && sheet}
  <span class={`kiki-head ${className}`} style={`width:${size}px;height:${size}px`} aria-hidden="true">
    {#if displayed}
      {#key `${playKey}|${displayed.url}`}
        <span class="strip" class:animated={displayed.frames > 1} style={`width:${displayed.frames * 100}%;background-image:url('${displayed.url}');--duration:${displayed.frames * 80}ms;--frames:${displayed.frames}`}></span>
      {/key}
    {/if}
  </span>
{/if}

<style>
  .kiki-head { position: relative; display: inline-block; flex-shrink: 0; overflow: hidden; }
  .strip { display: block; height: 100%; background-size: 100% 100%; background-repeat: no-repeat; }
  .strip.animated { animation: kiki-strip var(--duration) steps(var(--frames)) infinite; }
  @keyframes kiki-strip { to { transform: translateX(-100%); } }
</style>
