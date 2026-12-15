<script lang="ts">
  import { onMount } from "svelte";
  import { backend, on } from "../lib/backend";
  import Icon from "../lib/Icon.svelte";
  import { growth, magnify } from "../lib/magnify";
  import { openRequestedPanel } from "../lib/preview";
  import { watchShape } from "../lib/shape";
  import { closeAll, dock, openMenu, toggle } from "../lib/state.svelte";
  import AppMenu from "../panels/AppMenu.svelte";
  import CalendarPanel from "../panels/CalendarPanel.svelte";
  import ControlCenter from "../panels/ControlCenter.svelte";
  import Launcher from "../panels/Launcher.svelte";
  import AppButton from "./AppButton.svelte";
  import ClockTile from "./ClockTile.svelte";
  import MediaChip from "./MediaChip.svelte";
  import StatusCluster from "./StatusCluster.svelte";

  const GAP = 8;

  const settings = $derived(dock.settings);
  const bar = $derived(settings.layout === "bar");
  const margin = $derived(bar ? 8 : 10);
  const height = $derived(settings.iconSize + 20);
  const busy = $derived(dock.panel !== null || dock.menu !== null);

  // In the pill the row of icons may swell equally to both sides and the pill grows
  // around it. In the bar it is pinned to the left and has the whole bar to spill into.
  const spill = $derived.by((): [number, number] => {
    const room = growth(settings.iconSize + GAP) / 2;
    return bar ? [0, room * 2] : [room, room];
  });

  let hovering = $state(false);

  onMount(() => {
    watchShape();
    window.addEventListener("blur", closeAll);
    window.addEventListener("keydown", (event) => {
      if (event.key === "Escape") closeAll();
    });
    // The window stops receiving the mouse the moment the cursor leaves the hot
    // areas, and a leave event is not guaranteed to arrive first.
    on<boolean>("pointer", (inside) => {
      if (!inside) {
        hovering = false;
        window.dispatchEvent(new Event("dockleave"));
      }
    });
    openRequestedPanel();
  });

  // keep maximised windows clear of the dock, plus a little air above it
  $effect(() => {
    const { reserveSpace, autoHide } = settings;
    void backend.reserve(reserveSpace && !autoHide ? margin + height + 6 : 0);
  });

  $effect(() => {
    if (!settings.autoHide) {
      dock.tucked = false;
      return;
    }
    if (hovering || busy) {
      dock.tucked = false;
      return;
    }
    const timer = setTimeout(() => (dock.tucked = true), 700);
    return () => clearTimeout(timer);
  });

  function dockMenu(event: MouseEvent): void {
    // only the dock's own surface, the buttons on it have their own menus
    if ((event.target as HTMLElement).closest("button")) return;
    openMenu({ kind: "dock", x: event.clientX });
  }
</script>

<div
  class="stage"
  class:bar
  class:tucked={dock.tucked}
  style:--dock-height="{height}px"
  style:--margin="{margin}px"
>
  {#if dock.panel === "launcher"}
    <Launcher />
  {:else if dock.panel === "control"}
    <ControlCenter />
  {:else if dock.panel === "calendar"}
    <CalendarPanel />
  {/if}
  {#if dock.menu}
    <AppMenu target={dock.menu} />
  {/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="zone" onpointerenter={() => (hovering = true)} onpointerleave={() => (hovering = false)}>
    {#if hovering && settings.magnify && !busy}
      <!-- magnified icons stick out above the dock and still have to be clickable -->
      <div class="headroom" data-hot></div>
    {/if}

    <div class="dock glass" data-glass data-hot oncontextmenu={dockMenu} role="toolbar" tabindex="-1" aria-label="Dock">
      <button
        class="start"
        class:open={dock.panel === "launcher"}
        aria-label="Apps"
        onclick={(event) => toggle("launcher", event.currentTarget)}
      >
        <Icon name="grid" size={22} />
      </button>

      <span class="rule"></span>

      <div class="apps" use:magnify={{ enabled: settings.magnify && !busy, spill }}>
        {#each dock.apps as app (app.key)}
          <AppButton {app} />
        {/each}
      </div>

      {#if bar}
        <button class="search" onclick={(event) => toggle("launcher", event.currentTarget)}>
          <Icon name="search" size={16} />
          <span>Search apps</span>
        </button>
        <span class="spacer"></span>
      {:else}
        <span class="rule"></span>
      {/if}

      {#if settings.showMedia && dock.pulse.media}
        <MediaChip media={dock.pulse.media} wide={bar} />
      {/if}

      {#if bar}
        <button class="stats numeric" onclick={() => backend.openPage("taskmanager")} title="Open Task Manager">
          <Icon name="pulse" size={16} />
          <span>{dock.pulse.cpu}%</span>
          <span class="faint">CPU</span>
          <span>{dock.pulse.memory}%</span>
          <span class="faint">RAM</span>
        </button>
      {/if}

      <StatusCluster />
      <ClockTile />
    </div>

    {#if settings.autoHide}
      <!-- the strip between the dock and the screen edge, so the cursor can rest there -->
      <div class="footing" data-hot></div>
    {/if}
  </div>

  {#if dock.tucked}
    <div class="edge" data-hot onpointerenter={() => (hovering = true)} role="presentation"></div>
  {/if}
</div>

<style>
  .stage {
    position: fixed;
    inset: 0;
    --panel-bottom: calc(var(--margin) + var(--dock-height) + 10px);
  }

  .zone {
    position: absolute;
    bottom: 0;
    left: 50%;
    translate: -50% 0;
    /* shrink-to-fit would only offer half the window from here and squeeze the clock */
    width: max-content;
    max-width: calc(100% - var(--margin) * 2);
    padding-bottom: var(--margin);
    transition: transform 0.32s var(--ease);
  }

  .bar .zone {
    left: var(--margin);
    right: var(--margin);
    translate: none;
    width: auto;
    max-width: none;
  }

  .tucked .zone {
    transform: translateY(calc(100% + 6px));
  }

  .dock {
    display: flex;
    align-items: center;
    gap: 6px;
    height: var(--dock-height);
    padding: 0 10px;
    border-radius: 22px;
    outline: none;
  }

  .bar .dock {
    border-radius: 18px;
  }

  .headroom {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(var(--margin) + var(--dock-height));
    height: 46px;
  }

  .footing {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: var(--margin);
  }

  .edge {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 3px;
  }

  .start {
    display: grid;
    place-items: center;
    flex: none;
    width: var(--icon);
    height: var(--icon);
    border-radius: 30%;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    transition:
      background 0.14s,
      color 0.14s,
      transform 0.14s var(--ease);
  }

  .start:hover {
    background: var(--tile-hover);
  }

  .start:active {
    transform: scale(0.93);
  }

  .start.open {
    background: var(--lit);
    color: var(--lit-ink);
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

  .apps {
    display: flex;
    align-items: center;
    flex: none;
    margin-inline: var(--breathe, 0px);
  }

  /* pinned to the left here, so all of the swelling goes to the right */
  .bar .apps {
    margin-inline: 0 calc(var(--breathe, 0px) * 2);
  }

  .search,
  .stats {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
    height: calc(var(--icon) - 4px);
    padding: 0 14px;
    border-radius: 13px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    color: var(--ink-soft);
    transition: background 0.14s;
  }

  .search {
    width: 220px;
    margin-left: 10px;
  }

  .search:hover,
  .stats:hover {
    background: var(--tile-hover);
  }

  .stats {
    gap: 5px;
    color: var(--ink);
    font-weight: 600;
  }

  .stats .faint {
    margin-right: 6px;
    font-weight: 400;
    font-size: 11px;
    color: var(--ink-faint);
  }

  .stats .faint:last-child {
    margin-right: 0;
  }
</style>
