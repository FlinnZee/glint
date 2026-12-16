<script lang="ts">
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";
  import type { Media } from "../lib/types";

  let { media, wide }: { media: Media; wide: boolean } = $props();

  let chip: HTMLElement;

  function playPause(event: MouseEvent): void {
    event.stopPropagation();
    void backend.mediaControl("toggle");
  }
</script>

<!-- a div, not a button: it has a real button inside it -->
<div
  class="chip"
  class:wide
  bind:this={chip}
  role="button"
  tabindex="0"
  title="{media.title}{media.artist ? ` · ${media.artist}` : ''}"
  onclick={() => toggle("control", chip)}
  onkeydown={(event) => event.key === "Enter" && toggle("control", chip)}
>
  <span class="cover">
    {#if dock.cover}
      <img src={dock.cover} alt="" draggable="false" />
    {:else}
      <Icon name="note" size={15} />
    {/if}
  </span>
  <span class="text">
    <span class="title clip">{media.title}</span>
    {#if wide && media.artist}
      <span class="artist clip">{media.artist}</span>
    {/if}
  </span>
  <button class="toggle" aria-label={media.playing ? t("Pause") : t("Play")} onclick={playPause}>
    <Icon name={media.playing ? "pause" : "play"} size={15} filled={!media.playing} />
  </button>
</div>

<style>
  .chip {
    display: flex;
    align-items: center;
    gap: 9px;
    flex: none;
    height: calc(var(--icon) - 4px);
    padding: 0 6px 0 5px;
    border-radius: 13px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    transition: background 0.14s;
  }

  .chip:hover {
    background: var(--tile-hover);
  }

  .cover {
    display: grid;
    place-items: center;
    flex: none;
    width: calc(var(--icon) - 14px);
    height: calc(var(--icon) - 14px);
    border-radius: 9px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink-soft);
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    max-width: 118px;
    line-height: 1.2;
  }

  .wide .text {
    max-width: 190px;
  }

  .title {
    font-size: 12px;
    font-weight: 600;
  }

  .artist {
    font-size: 11px;
    color: var(--ink-soft);
  }

  .toggle {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 99px;
    transition: background 0.14s;
  }

  .toggle:hover {
    background: var(--tile-press);
  }
</style>
