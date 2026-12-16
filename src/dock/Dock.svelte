<script lang="ts">
  import { onMount, type Component } from "svelte";
  import { backend, on } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { growth, magnify } from "../lib/magnify";
  import { openRequestedPanel } from "../lib/preview";
  import { watchShape } from "../lib/shape";
  import { centreOf, closeAll, dismiss, dock, openMenu, shownWidgets, toggle } from "../lib/state.svelte";
  import type { PanelName, WidgetId } from "../lib/types";
  import AppMenu from "../panels/AppMenu.svelte";
  import CalendarPanel from "../panels/CalendarPanel.svelte";
  import ClipboardPanel from "../panels/ClipboardPanel.svelte";
  import ControlCenter from "../panels/ControlCenter.svelte";
  import DrivesPanel from "../panels/DrivesPanel.svelte";
  import TrayPanel from "../panels/TrayPanel.svelte";
  import Launcher from "../panels/Launcher.svelte";
  import ScreenTimePanel from "../panels/ScreenTimePanel.svelte";
  import WeatherPanel from "../panels/WeatherPanel.svelte";
  import ClipboardWidget from "../widgets/ClipboardWidget.svelte";
  import DrivesWidget from "../widgets/DrivesWidget.svelte";
  import TrayWidget from "../widgets/TrayWidget.svelte";
  import MediaWidget from "../widgets/MediaWidget.svelte";
  import ScreenTimeWidget from "../widgets/ScreenTimeWidget.svelte";
  import SearchWidget from "../widgets/SearchWidget.svelte";
  import StatsWidget from "../widgets/StatsWidget.svelte";
  import WeatherWidget from "../widgets/WeatherWidget.svelte";
  import AppButton from "./AppButton.svelte";
  import ClockTile from "./ClockTile.svelte";
  import PreviewPopup from "./PreviewPopup.svelte";
  import StatusCluster from "./StatusCluster.svelte";

  const GAP = 8;

  const parts: Record<WidgetId, Component> = {
    search: SearchWidget,
    media: MediaWidget,
    stats: StatsWidget,
    weather: WeatherWidget,
    clipboard: ClipboardWidget,
    drives: DrivesWidget,
    tray: TrayWidget,
    screentime: ScreenTimeWidget,
    status: StatusCluster,
    clock: ClockTile,
  };

  const panels: Record<PanelName, Component> = {
    launcher: Launcher,
    control: ControlCenter,
    calendar: CalendarPanel,
    weather: WeatherPanel,
    clipboard: ClipboardPanel,
    drives: DrivesPanel,
    tray: TrayPanel,
    screentime: ScreenTimePanel,
  };

  const settings = $derived(dock.settings);
  const bar = $derived(settings.layout === "bar");
  const margin = $derived(bar ? 8 : 10);
  const height = $derived(settings.iconSize + 20);
  const busy = $derived(dock.panel !== null || dock.menu !== null);
  const shown = $derived(shownWidgets());
  // In the bar everything up to the search field stays with the apps on the left and
  // the rest goes to the far end.
  const split = $derived(bar ? shown.indexOf("search") : -2);

  // In the pill the row of icons may swell equally to both sides and the pill grows
  // around it. In the bar it is pinned to the left and has the whole bar to spill into.
  const spill = $derived.by((): [number, number] => {
    const room = growth(settings.iconSize + GAP) / 2;
    return bar ? [0, room * 2] : [room, room];
  });

  let hovering = $state(false);
  let startButton: HTMLButtonElement;
  let startArt = $state<string | null>(null);

  // the file name changes whenever the picture does
  $effect(() => {
    if (!settings.startImage) {
      startArt = null;
      return;
    }
    void backend.startImage().then((picture) => (startArt = picture));
  });

  onMount(() => {
    watchShape();
    window.addEventListener("blur", closeAll);
    window.addEventListener("keydown", (event) => {
      if (event.key === "Escape") dismiss();
    });
    // the Windows key
    on("launcher", () => {
      if (dock.panel === "launcher") dismiss();
      else toggle("launcher", startButton);
    });
    // The window stops receiving the mouse the moment the cursor leaves the hot
    // areas, and a leave event is not guaranteed to arrive first.
    on<boolean>("pointer", (inside) => {
      if (!inside) {
        hovering = false;
        window.dispatchEvent(new Event("dockleave"));
      }
    });
    openRequestedPanel(t);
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
    if (hovering || busy || dock.preview) {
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
  style:--headroom="{settings.magnify ? Math.round(settings.iconSize * 0.45) : 0}px"
>
  {#if dock.panel}
    {#key dock.panel}
      {@const Open = panels[dock.panel]}
      <Open />
    {/key}
  {/if}
  {#if dock.menu}
    <AppMenu target={dock.menu} />
  {/if}
  {#if dock.preview}
    <PreviewPopup target={dock.preview} />
  {/if}

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="zone" onpointerenter={() => (hovering = true)} onpointerleave={() => (hovering = false)}>
    {#if hovering && settings.magnify && !busy}
      <!-- magnified icons stick out above the dock and still have to be clickable -->
      <div class="headroom" data-hot></div>
    {/if}

    <div class="dock glass" data-glass data-hot oncontextmenu={dockMenu} role="toolbar" tabindex="-1" aria-label={t("Dock")}>
      <button
        class="start"
        bind:this={startButton}
        class:open={dock.panel === "launcher"}
        aria-label={t("Apps")}
        onclick={(event) => toggle("launcher", event.currentTarget)}
        oncontextmenu={(event) => openMenu({ kind: "start", x: centreOf(event.currentTarget) })}
      >
        {#if startArt}
          <img class="art" src={startArt} alt="" draggable="false" />
        {:else}
          <Icon name="grid" size={22} />
        {/if}
      </button>

      <span class="rule"></span>

      <div class="apps" use:magnify={{ enabled: settings.magnify && !busy, spill }}>
        {#each dock.apps as app (app.key)}
          <AppButton {app} />
        {/each}
      </div>

      {#if !bar}
        <span class="rule"></span>
      {:else if split < 0}
        <span class="spacer"></span>
      {/if}

      {#each shown as id, i (id)}
        {@const Part = parts[id]}
        <Part />
        {#if i === split}
          <span class="spacer"></span>
        {/if}
      {/each}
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

  /* a picture fills the button and takes its shape */
  .start:has(.art) {
    overflow: hidden;
    border-color: transparent;
    background: none;
  }

  .art {
    width: 100%;
    height: 100%;
    object-fit: cover;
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

</style>
