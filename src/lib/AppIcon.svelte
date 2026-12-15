<script lang="ts">
  import { iconFor } from "./icons";

  let {
    source,
    name,
    lazy = false,
  }: {
    source: string;
    name: string;
    /** Wait until the icon scrolls into view. For long lists like the launcher. */
    lazy?: boolean;
  } = $props();

  let holder: HTMLElement;
  let url = $state<string | null>(null);
  let failed = $state(false);
  let visible = $state(false);

  $effect(() => {
    if (!lazy) {
      visible = true;
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          visible = true;
          observer.disconnect();
        }
      },
      { rootMargin: "120px" },
    );
    observer.observe(holder);
    return () => observer.disconnect();
  });

  $effect(() => {
    const wanted = source;
    url = null;
    failed = false;
    if (!visible) return;
    void iconFor(wanted).then((found) => {
      // the prop may have changed while this was loading
      if (wanted !== source) return;
      url = found;
      failed = found === null;
    });
  });
</script>

<span class="icon" bind:this={holder}>
  {#if url}
    <img src={url} alt="" draggable="false" />
  {:else}
    <span class="blank" class:failed>{failed ? name.slice(0, 1).toUpperCase() : ""}</span>
  {/if}
</span>

<style>
  .icon,
  img,
  .blank {
    display: block;
    width: 100%;
    height: 100%;
  }

  img {
    object-fit: contain;
    filter: drop-shadow(0 2px 4px rgba(0, 0, 0, 0.35));
  }

  .blank {
    border-radius: 24%;
    background: var(--tile);
  }

  .blank.failed {
    display: grid;
    place-items: center;
    background: linear-gradient(160deg, rgba(255, 255, 255, 0.22), rgba(255, 255, 255, 0.08));
    font: 600 1.1em var(--display);
    color: var(--ink);
  }
</style>
