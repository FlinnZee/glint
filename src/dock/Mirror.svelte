<script lang="ts">
  // The dock on a screen other than the main one: the apps and the clock, nothing that
  // opens. Its window is cut to the size of the bar, so the bar says how large that is.
  import { onMount } from "svelte";
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import { clock, shortDate } from "../lib/format";
  import { t } from "../lib/i18n";
  import { dock } from "../lib/state.svelte";
  import type { DockApp } from "../lib/types";

  /** Room for the shadow. The backend adds the same around the size it is told. */
  const MARGIN = 14;

  const settings = $derived(dock.settings);
  const fill = $derived(settings.layout === "bar");
  const time = $derived(clock(dock.now, settings.clock24h, settings.showSeconds));
  const date = $derived(shortDate(dock.now));

  let bar: HTMLElement;
  let screenWidth = $state(window.screen.width);
  let starting = $state<string | null>(null);

  function open(app: DockApp, fresh: boolean): void {
    if (app.windows.length === 0 || fresh) {
      starting = app.key;
      setTimeout(() => (starting = null), 4000);
    }
    void backend.appClicked(app.key, fresh);
  }

  $effect(() => {
    // the window showed up, stop bouncing
    if (dock.apps.some((app) => app.key === starting && app.windows.length > 0)) starting = null;
  });

  function report(): void {
    void backend.mirrorSize(bar.offsetWidth, bar.offsetHeight, fill);
  }

  $effect(() => {
    void fill;
    report();
  });

  onMount(() => {
    const watcher = new ResizeObserver(report);
    watcher.observe(bar);
    // the window is built before it is moved to its screen
    const moved = () => (screenWidth = window.screen.width);
    window.addEventListener("resize", moved);
    return () => {
      watcher.disconnect();
      window.removeEventListener("resize", moved);
    };
  });
</script>

<div
  class="bar glass"
  class:fill
  bind:this={bar}
  role="toolbar"
  aria-label={t("Dock")}
  style:--margin="{MARGIN}px"
  style:max-width="{screenWidth - MARGIN * 2}px"
>
  <div class="apps">
    {#each dock.apps as app (app.key)}
      <button
        class="app"
        class:running={app.windows.length > 0}
        class:active={app.active}
        class:starting={starting === app.key}
        title={app.name}
        aria-label={app.name}
        onclick={(event) => open(app, event.shiftKey)}
        onauxclick={(event) => event.button === 1 && open(app, true)}
      >
        <span class="art"><AppIcon source={app.icon} name={app.name} /></span>
        <span class="dot"></span>
      </button>
    {/each}
  </div>
  {#if fill}
    <span class="spacer"></span>
  {:else}
    <span class="rule"></span>
  {/if}
  <div class="clock">
    <span class="time numeric">{time}</span>
    <span class="date">{date}</span>
  </div>
</div>

<style>
  .bar {
    position: fixed;
    bottom: var(--margin);
    left: 50%;
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 6px;
    width: max-content;
    height: calc(var(--icon) + 20px);
    padding: 0 10px;
    border-radius: 22px;
    /* the shadow has to fit inside the window, which ends one margin out */
    box-shadow:
      inset 0 1px 0 rgba(255, 255, 255, 0.16),
      inset 0 -1px 0 rgba(0, 0, 0, 0.3),
      0 0 0 0.5px rgba(0, 0, 0, 0.45),
      0 4px 10px rgba(0, 0, 0, 0.3);
  }

  .bar.fill {
    left: var(--margin);
    right: var(--margin);
    translate: none;
    width: auto;
    border-radius: 18px;
  }

  .apps {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    height: 100%;
    overflow: hidden;
  }

  .app {
    position: relative;
    flex: none;
    width: var(--icon);
    height: var(--icon);
  }

  .art {
    display: block;
    width: 100%;
    height: 100%;
    padding: 2px;
    transition: transform 0.16s var(--ease);
  }

  .app:hover .art {
    transform: translateY(-2px);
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
      transform: translateY(-7px);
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

  .rule {
    flex: none;
    width: 1px;
    height: 46%;
    margin: 0 4px;
    background: var(--rim);
  }

  .spacer {
    flex: 1;
  }

  .clock {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: center;
    flex: none;
    padding: 0 12px;
    line-height: 1.15;
  }

  .time {
    font: 600 15px var(--display);
    letter-spacing: 0.01em;
  }

  .date {
    font-size: 11px;
    opacity: 0.66;
  }
</style>
