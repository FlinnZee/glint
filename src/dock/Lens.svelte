<script lang="ts">
  import { onMount } from "svelte";
  import { startLens } from "../lib/lens";

  let canvas: HTMLCanvasElement;

  onMount(() => startLens(canvas));
</script>

<canvas bind:this={canvas} aria-hidden="true"></canvas>

<style>
  /* Under everything else in the window. The glass surfaces draw their sheen and
     their rim on top of it, exactly as they do over the blur. */
  canvas {
    position: fixed;
    inset: 0;
    z-index: -1;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
