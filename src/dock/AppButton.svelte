<script lang="ts">
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import { onMount } from "svelte";
  import { centreOf, closeAll, dock, holdPreview, leavePreview, openMenu, showPreview } from "../lib/state.svelte";
  import type { DockApp } from "../lib/types";

  let { app }: { app: DockApp } = $props();

  let starting = $state(false);
  const running = $derived(app.windows.length > 0);

  $effect(() => {
    // the window showed up, stop bouncing
    if (running) starting = false;
  });

  function open(fresh: boolean): void {
    closeAll();
    if (!running || fresh) {
      starting = true;
      // some programs never open a window of their own
      setTimeout(() => (starting = false), 4000);
    }
    void backend.appClicked(app.key, fresh);
  }

  function middle(event: MouseEvent): void {
    if (event.button === 1) open(true);
  }

  let slot: HTMLElement;
  let resting: ReturnType<typeof setTimeout> | undefined;

  function enter(): void {
    if (!dock.settings.previews || !running) return;
    holdPreview();
    // moving along the dock with a preview already up switches at once
    resting = setTimeout(() => showPreview(app.key, centreOf(slot)), dock.preview ? 90 : 430);
  }

  function leave(): void {
    clearTimeout(resting);
    leavePreview();
  }

  onMount(() => {
    // the window can stop getting the mouse without a leave event arriving first
    window.addEventListener("dockleave", leave);
    return () => {
      clearTimeout(resting);
      window.removeEventListener("dockleave", leave);
    };
  });
</script>

<div
  class="slot"
  class:quiet={dock.preview !== null}
  data-slot
  data-spot={app.key}
  bind:this={slot}
  onpointerenter={enter}
  onpointerleave={leave}
  role="presentation"
>
  <button
    class="app"
    class:running
    class:active={app.active}
    class:starting
    aria-label={app.name}
    onclick={(event) => open(event.shiftKey)}
    onauxclick={middle}
    oncontextmenu={(event) => openMenu({ kind: "app", key: app.key, x: centreOf(event.currentTarget) })}
  >
    <span class="art"><AppIcon source={app.icon} name={app.name} /></span>
    <span class="dot"></span>
  </button>
  <span class="tip">{app.name}</span>
</div>

<style>
  .slot {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: calc(var(--icon) + 8px);
    height: var(--icon);
  }

  .app {
    position: relative;
    width: var(--icon);
    height: var(--icon);
    transform-origin: 50% 100%;
    transform: translateX(var(--shift, 0px)) scale(var(--scale, 1));
  }

  .art {
    display: block;
    width: 100%;
    height: 100%;
    padding: 2px;
    transition: transform 0.16s var(--ease);
  }

  .app:active .art {
    transform: scale(0.88);
  }

  .starting .art {
    animation: hop 0.62s var(--ease) infinite;
  }

  @keyframes hop {
    0%,
    100% {
      transform: translateY(0);
    }
    45% {
      transform: translateY(-11px);
    }
  }

  .dot {
    position: absolute;
    left: 50%;
    bottom: -7px;
    width: 4px;
    height: 4px;
    border-radius: 99px;
    translate: -50% 0;
    background: var(--ink-soft);
    opacity: 0;
    transition:
      width 0.22s var(--ease),
      opacity 0.2s,
      background 0.2s;
  }

  .running .dot {
    opacity: 1;
  }

  .active .dot {
    width: 14px;
    background: var(--accent);
    box-shadow: 0 0 8px color-mix(in srgb, var(--accent) 60%, transparent);
  }

  .tip {
    position: absolute;
    left: 50%;
    bottom: calc(var(--icon) * var(--scale, 1) + 20px);
    transform: translateX(calc(-50% + var(--shift, 0px)));
    padding: 5px 10px;
    border-radius: 9px;
    background: rgba(20, 21, 26, 0.95);
    border: 1px solid var(--rim-soft);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
    font-size: 12px;
    white-space: nowrap;
    pointer-events: none;
    opacity: 0;
    transition: opacity 0.12s;
  }

  .slot:hover .tip {
    opacity: 1;
    transition-delay: 0.22s;
  }

  /* the preview already says what this is, and sits where the name would go */
  .slot.quiet .tip {
    opacity: 0;
    transition-delay: 0s;
  }
</style>
