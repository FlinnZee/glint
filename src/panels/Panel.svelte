<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    width,
    anchor,
    label,
    snug = false,
    children,
  }: { width: number; anchor: number; label: string; snug?: boolean; children: Snippet } = $props();

  let viewport = $state(window.innerWidth);

  // centred on whatever opened it, but never hanging off the screen
  const left = $derived(Math.round(Math.min(Math.max(anchor - width / 2, 12), viewport - width - 12)));
</script>

<svelte:window bind:innerWidth={viewport} />

<section class="panel glass" class:snug data-glass data-hot style:width="{width}px" style:left="{left}px" aria-label={label}>
  <div class="content">
    {@render children()}
  </div>
</section>

<style>
  .panel {
    position: absolute;
    bottom: var(--panel-bottom);
    border-radius: 24px;
    padding: 16px;
    transform-origin: 50% 100%;
    animation: rise 0.2s var(--ease) both;
  }

  .panel.snug {
    padding: 8px;
    border-radius: 18px;
  }

  /* The glass itself only moves. Fading it would show the blur before the surface. */
  @keyframes rise {
    from {
      transform: translateY(12px) scale(0.965);
    }
  }

  .content {
    animation: appear 0.22s both;
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }
</style>
