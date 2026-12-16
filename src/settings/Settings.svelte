<script lang="ts">
  import { onMount } from "svelte";
  import logo from "../../assets/glint.svg";
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import { languages, t } from "../lib/i18n";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { change, dock } from "../lib/state.svelte";
  import type { About, Place, WidgetId } from "../lib/types";
  import { findPlaces } from "../lib/weather";
  import { insertAt, widgets } from "../widgets/registry";
  import Row from "./Row.svelte";
  import Switch from "./Switch.svelte";

  type Section = "look" | "widgets" | "behaviour" | "apps" | "about";

  const sections: { id: Section; label: string; icon: IconName }[] = [
    { id: "look", label: "Look", icon: "sun" },
    { id: "widgets", label: "Widgets", icon: "widgets" },
    { id: "behaviour", label: "Behaviour", icon: "sliders" },
    { id: "apps", label: "Pinned apps", icon: "pin" },
    { id: "about", label: "About", icon: "bolt" },
  ];

  const accents = [
    { name: "Glint", value: "#ffc857" },
    { name: "Ice", value: "#8fd3ff" },
    { name: "Mint", value: "#7ee0b8" },
    { name: "Rose", value: "#ff8fa3" },
    { name: "Violet", value: "#b69cff" },
    { name: "Chalk", value: "#f3f5fa" },
  ];

  let section = $state<Section>("look");
  let about = $state<About | null>(null);

  const settings = $derived(dock.settings);

  // what the dock really shows, which is not always what was asked for
  const glass = $derived(
    settings.glass === "liquid" && dock.liquid ? "liquid" : settings.glass !== "solid" && dock.blur ? "blur" : "solid",
  );

  onMount(async () => {
    about = await backend.about();
  });

  const update = $derived(dock.update);
  const updateBusy = $derived(update.state === "checking" || update.state === "downloading");
  const updateLine = $derived.by(() => {
    switch (update.state) {
      case "checking":
        return t("Checking…");
      case "current":
        return t("Glint is up to date.");
      case "available":
        return t("Version {version} is available.", { version: update.version });
      case "downloading":
        return update.percent === null ? t("Downloading…") : `${t("Downloading…")} ${update.percent} %`;
      case "failed":
        return t("The update server did not answer.");
      default:
        return "";
    }
  });

  // each layout has its own list, and this page edits the one that is showing
  const listName = $derived(settings.layout === "bar" ? "barWidgets" : "pillWidgets");
  const active = $derived(settings[listName]);
  const listed = $derived([
    ...active.map((id) => widgets.find((widget) => widget.id === id)!).filter(Boolean),
    ...widgets.filter((widget) => !active.includes(widget.id)),
  ]);

  function setWidget(id: WidgetId, on: boolean): void {
    const next = active.filter((entry) => entry !== id);
    if (on) next.splice(insertAt(next, id), 0, id);
    void change({ [listName]: next });
  }

  function moveWidget(id: WidgetId, by: number): void {
    const from = active.indexOf(id);
    const to = from + by;
    if (from < 0 || to < 0 || to >= active.length) return;
    const next = [...active];
    next.splice(to, 0, ...next.splice(from, 1));
    void change({ [listName]: next });
  }

  let placeQuery = $state("");
  let places = $state<Place[]>([]);
  let searching = $state(false);
  let searchFailed = $state(false);

  $effect(() => {
    const query = placeQuery.trim();
    searchFailed = false;
    if (query.length < 2) {
      places = [];
      return;
    }
    // wait for a pause in the typing before asking the service
    const timer = setTimeout(() => {
      searching = true;
      findPlaces(query)
        .then((found) => (places = found))
        .catch(() => {
          places = [];
          searchFailed = true;
        })
        .finally(() => (searching = false));
    }, 350);
    return () => clearTimeout(timer);
  });

  let pictureRefused = $state(false);

  async function choosePicture(): Promise<void> {
    pictureRefused = false;
    try {
      await backend.chooseStartImage();
    } catch {
      pictureRefused = true;
    }
  }

  function pickPlace(place: Place | null): void {
    placeQuery = "";
    places = [];
    void change({ weatherPlace: place });
  }
</script>

<div class="window">
  <aside data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <img src={logo} alt="" draggable="false" />
      <span>Glint</span>
    </div>
    <nav>
      {#each sections as entry (entry.id)}
        <button class:current={section === entry.id} onclick={() => (section = entry.id)}>
          <Icon name={entry.icon} size={17} />
          {t(entry.label)}
          {#if entry.id === "about" && update.state === "available"}
            <span class="news"></span>
          {/if}
        </button>
      {/each}
    </nav>
    <p class="hotkey" data-tauri-drag-region>
      <bdi dir="ltr"><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>T</kbd></bdi>
      <span>{t("brings the Windows taskbar back, whatever happens.")}</span>
    </p>
  </aside>

  <main>
    <header data-tauri-drag-region>
      <h1 data-tauri-drag-region>{t(sections.find((entry) => entry.id === section)?.label ?? "")}</h1>
      <button class="close" aria-label={t("Close")} onclick={() => backend.closeSettings()}>
        <Icon name="close" size={16} />
      </button>
    </header>

    <div class="page">
      {#if section === "look"}
        <Row title={t("Language")}>
          <div class="language">
            <Icon name="globe" size={17} />
            <select value={settings.language} onchange={(event) => change({ language: event.currentTarget.value })}>
              <option value="system">{t("Same as Windows")}</option>
              {#each languages as entry (entry.id)}
                <option value={entry.id}>{entry.name}</option>
              {/each}
            </select>
          </div>
        </Row>

        <Row title={t("Layout")} hint={t("A floating pill in the middle, or a bar from edge to edge.")}>
          <div class="segments">
            <button class:on={settings.layout === "pill"} onclick={() => change({ layout: "pill" })}>
              <Icon name="pill" size={18} /> {t("Pill")}
            </button>
            <button class:on={settings.layout === "bar"} onclick={() => change({ layout: "bar" })}>
              <Icon name="bar" size={18} /> {t("Bar")}
            </button>
          </div>
        </Row>

        <!-- the mark in front keeps "44 px" in that order inside right-to-left text -->
        <Row title={t("Icon size")} hint="&lrm;{settings.iconSize} px">
          <input
            type="range"
            min="32"
            max="64"
            step="2"
            value={settings.iconSize}
            oninput={(event) => change({ iconSize: Number(event.currentTarget.value) })}
          />
        </Row>

        <Row
          title={t("Start button")}
          hint={pictureRefused
            ? t("That file is not a picture, or it is larger than 4 MB.")
            : t("Any picture, animated GIFs included. Right-clicking the button does the same.")}
        >
          <div class="segments">
            <button onclick={choosePicture}><Icon name="image" size={18} /> {t("Choose a picture…")}</button>
            {#if settings.startImage}
              <button onclick={() => backend.clearStartImage()}>{t("Default")}</button>
            {/if}
          </div>
        </Row>

        <Row title={t("Magnify on hover")} hint={t("Icons swell under the cursor.")}>
          <Switch on={settings.magnify} label={t("Magnify on hover")} onchange={(magnify) => change({ magnify })} />
        </Row>

        <Row
          title={t("Glass")}
          hint={glass === "liquid"
            ? t("Liquid reads the picture behind the dock to bend it. Nothing of it is kept or sent. The dock stays out of screenshots meanwhile.")
            : dock.blur
              ? t("Blur shows what is behind the dock. Liquid bends it like a lens and costs more. Solid is easiest on old graphics cards.")
              : t("Blur needs Windows 11. On this system the glass is solid.")}
        >
          <div class="segments">
            <button class:on={glass === "blur"} disabled={!dock.blur} onclick={() => change({ glass: "blur" })}>{t("Blur")}</button>
            <button class:on={glass === "liquid"} disabled={!dock.liquid} onclick={() => change({ glass: "liquid" })}>
              {t("Liquid")}
            </button>
            <button class:on={glass === "solid"} onclick={() => change({ glass: "solid" })}>{t("Solid")}</button>
          </div>
        </Row>

        <Row title={t("Darkness")} hint={t("How much the glass is smoked.")}>
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={settings.tint}
            oninput={(event) => change({ tint: Number(event.currentTarget.value) })}
          />
        </Row>

        <Row title={t("Accent")} hint={t("The running indicator and the things that are switched on.")}>
          <div class="swatches">
            {#each accents as accent (accent.value)}
              <button
                class:on={settings.accent.toLowerCase() === accent.value}
                style:--swatch={accent.value}
                title={t(accent.name)}
                aria-label={t(accent.name)}
                onclick={() => change({ accent: accent.value })}
              ></button>
            {/each}
          </div>
        </Row>
      {:else if section === "widgets"}
        <p class="note">
          {settings.layout === "bar"
            ? t("What sits on the bar, next to the apps. The pill keeps a list of its own.")
            : t("What sits on the pill, next to the apps. The bar keeps a list of its own.")}
        </p>
        <ul class="widgets">
          {#each listed as widget (widget.id)}
            {@const at = active.indexOf(widget.id)}
            <li class:off={at < 0}>
              <span class="glyph"><Icon name={widget.icon} size={18} /></span>
              <div class="text">
                <strong>{t(widget.name)}</strong>
                <span>{t(widget.hint)}</span>
              </div>
              {#if at >= 0}
                <button aria-label={t("Move {name} up", { name: t(widget.name) })} disabled={at === 0} onclick={() => moveWidget(widget.id, -1)}>
                  <Icon name="up" size={15} />
                </button>
                <button
                  aria-label={t("Move {name} down", { name: t(widget.name) })}
                  disabled={at === active.length - 1}
                  onclick={() => moveWidget(widget.id, 1)}
                >
                  <Icon name="down" size={15} />
                </button>
              {/if}
              <Switch on={at >= 0} label={t(widget.name)} onchange={(on) => setWidget(widget.id, on)} />
            </li>
          {/each}
        </ul>

        <h3>{t("Weather")}</h3>
        <Row
          title={t("Place")}
          hint={settings.weatherPlace
            ? [settings.weatherPlace.name, settings.weatherPlace.region].filter(Boolean).join(", ")
            : t("Type a town. Its coordinates are all that is sent to Open-Meteo.")}
        >
          <div class="place">
            <input
              type="text"
              placeholder={t("Search for a town")}
              spellcheck="false"
              bind:value={placeQuery}
            />
            {#if settings.weatherPlace && !placeQuery}
              <button class="plain" onclick={() => pickPlace(null)}>{t("Remove")}</button>
            {/if}
            {#if placeQuery.trim().length >= 2}
              <ul class="found">
                {#each places as place (`${place.latitude},${place.longitude}`)}
                  <li>
                    <button onclick={() => pickPlace(place)}>
                      <strong>{place.name}</strong>
                      <span class="clip">{place.region}</span>
                    </button>
                  </li>
                {:else}
                  <li class="none">
                    {searching ? t("Searching…") : searchFailed ? t("The search did not answer.") : t("Nothing found.")}
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        </Row>
        <Row title={t("Fahrenheit")}>
          <Switch on={settings.fahrenheit} label={t("Fahrenheit")} onchange={(fahrenheit) => change({ fahrenheit })} />
        </Row>
      {:else if section === "behaviour"}
        <Row title={t("Replace the Windows taskbar")} hint={t("The taskbar is hidden while Glint runs and comes back when it quits.")}>
          <Switch on={settings.replaceTaskbar} label={t("Replace the Windows taskbar")} onchange={(replaceTaskbar) => change({ replaceTaskbar })} />
        </Row>

        <Row title={t("Keep windows off the dock")} hint={t("Maximised windows stop above the dock instead of going under it.")}>
          <Switch
            on={settings.reserveSpace && !settings.autoHide}
            disabled={settings.autoHide}
            label={t("Keep windows off the dock")}
            onchange={(reserveSpace) => change({ reserveSpace })}
          />
        </Row>

        <Row title={t("Hide automatically")} hint={t("The dock slides away and returns when the cursor touches the bottom edge.")}>
          <Switch on={settings.autoHide} label={t("Hide automatically")} onchange={(autoHide) => change({ autoHide })} />
        </Row>

        <Row
          title={t("Windows key opens the launcher")}
          hint={settings.replaceTaskbar
            ? t("Tap it on its own. Shortcuts like Win+E keep working.")
            : t("Only while Glint replaces the taskbar.")}
        >
          <Switch on={settings.winKey} label={t("Windows key opens the launcher")} onchange={(winKey) => change({ winKey })} />
        </Row>

        <Row title={t("A dock on every screen")} hint={t("Experimental. The other screens get a copy of the dock.")}>
          <Switch on={settings.allMonitors} label={t("A dock on every screen")} onchange={(allMonitors) => change({ allMonitors })} />
        </Row>

        <Row title={t("Window previews")} hint={t("Rest the mouse on a running app to see its windows, live.")}>
          <Switch on={settings.previews} label={t("Window previews")} onchange={(previews) => change({ previews })} />
        </Row>

        <Row
          title={t("Fly into the dock when minimised")}
          hint={t("Windows shrink into their icon. Windows' own minimise and maximise animation is off while this is on.")}
        >
          <Switch
            on={settings.minimizeAnimation}
            label={t("Fly into the dock when minimised")}
            onchange={(minimizeAnimation) => change({ minimizeAnimation })}
          />
        </Row>

        <Row title={t("Step aside for fullscreen")} hint={t("Games, videos and presentations get the whole screen.")}>
          <Switch on={settings.hideOnFullscreen} label={t("Step aside for fullscreen")} onchange={(hideOnFullscreen) => change({ hideOnFullscreen })} />
        </Row>

        <Row title={t("Start with Windows")}>
          <Switch on={settings.autostart} label={t("Start with Windows")} onchange={(autostart) => change({ autostart })} />
        </Row>

        <Row title={t("24-hour clock")}>
          <Switch on={settings.clock24h} label={t("24-hour clock")} onchange={(clock24h) => change({ clock24h })} />
        </Row>

        <Row title={t("Show seconds")}>
          <Switch on={settings.showSeconds} label={t("Show seconds")} onchange={(showSeconds) => change({ showSeconds })} />
        </Row>

      {:else if section === "apps"}
        {#if settings.pins.length === 0}
          <p class="empty">{t("Nothing pinned yet. Right-click an app on the dock or in the launcher to pin it.")}</p>
        {/if}
        <ul class="pins">
          {#each settings.pins as pin, i (pin.key)}
            <li>
              <span class="art"><AppIcon source={pin.icon} name={pin.name} /></span>
              <span class="name clip">{pin.name}</span>
              <button aria-label={t("Move {name} towards the start", { name: pin.name })} disabled={i === 0} onclick={() => backend.movePin(pin.key, i - 1)}>
                <Icon name="up" size={15} />
              </button>
              <button
                aria-label={t("Move {name} towards the end", { name: pin.name })}
                disabled={i === settings.pins.length - 1}
                onclick={() => backend.movePin(pin.key, i + 1)}
              >
                <Icon name="down" size={15} />
              </button>
              <button class="remove" aria-label={t("Unpin {name}", { name: pin.name })} onclick={() => backend.unpin(pin.key)}>
                <Icon name="close" size={15} />
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <div class="about">
          <img src={logo} alt="" draggable="false" />
          <h2>Glint</h2>
          <p class="version">{t("Version {version}", { version: about?.version ?? "" })}</p>
          <p>{t("A glass dock that stands in for the Windows taskbar.")}</p>
          <p class="by">{t("Made by")} <strong>{about?.author ?? "DRV0iD (NiMAA)"}</strong></p>

          <div class="links">
            <button onclick={() => backend.openPage("project")}><Icon name="external" size={15} /> {t("Project page")}</button>
            <button onclick={() => backend.openPage("data")}><Icon name="folder" size={15} /> {t("Settings folder")}</button>
            <button class="quit" onclick={() => backend.quit()}><Icon name="power" size={15} /> {t("Restore taskbar and quit")}</button>
          </div>

          <div class="updates">
            <h3>{t("Updates")}</h3>
            <Row title={t("Look for updates")} hint={t("Asks GitHub once a day whether there is a newer version.")}>
              <Switch on={settings.checkUpdates} label={t("Look for updates")} onchange={(checkUpdates) => change({ checkUpdates })} />
            </Row>
            <div class="update">
              <span class:found={update.state === "available"} aria-live="polite">{updateLine}</span>
              {#if update.state === "available"}
                <button class="go" onclick={() => backend.installUpdate()}>
                  <Icon name="download" size={15} />
                  {t("Install and restart")}
                </button>
              {:else}
                <button disabled={updateBusy} onclick={() => backend.checkUpdate()}>{t("Check now")}</button>
              {/if}
            </div>
          </div>

          <p class="thanks">
            {t(
              "With thanks to Glass Dock by nixouuu and Lucent by Ayoub-Yone, the two projects that showed what a dock on Windows can be. Glint shares no code with either.",
            )}
          </p>
        </div>
      {/if}
    </div>
  </main>
</div>

<style>
  .window {
    display: grid;
    grid-template-columns: 210px 1fr;
    height: 100%;
    border: 1px solid var(--rim-soft);
  }

  aside {
    display: flex;
    flex-direction: column;
    padding: 18px 12px 16px;
    background: #0b0c0f;
    border-inline-end: 1px solid var(--rim-soft);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 18px;
    font: 600 17px var(--display);
  }

  .brand img {
    width: 30px;
    height: 30px;
    pointer-events: none;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  nav button {
    display: flex;
    align-items: center;
    gap: 11px;
    height: 36px;
    padding: 0 10px;
    border-radius: 10px;
    text-align: start;
    color: var(--ink-soft);
    transition:
      background 0.12s,
      color 0.12s;
  }

  nav button:hover {
    background: var(--tile);
    color: var(--ink);
  }

  nav button.current {
    background: var(--tile-hover);
    color: var(--ink);
  }

  nav button.current :global(svg) {
    color: var(--accent);
  }

  .hotkey {
    margin: auto 8px 0;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--ink-faint);
  }

  .hotkey span {
    display: block;
    margin-top: 6px;
    pointer-events: none;
  }

  kbd {
    display: inline-block;
    margin-inline-end: 3px;
    padding: 1px 6px;
    border-radius: 6px;
    border: 1px solid var(--rim);
    background: var(--tile);
    font: 600 10.5px var(--font);
    color: var(--ink-soft);
    pointer-events: none;
  }

  main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 14px 10px 30px;
  }

  h1 {
    margin: 0;
    font: 600 22px var(--display);
  }

  .close {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    color: var(--ink-soft);
  }

  .close:hover {
    background: var(--danger);
    color: #fff;
  }

  .page {
    flex: 1;
    min-height: 0;
    padding: 4px 30px 26px;
    overflow-y: auto;
  }

  .segments {
    display: inline-flex;
    padding: 3px;
    border-radius: 12px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
  }

  .segments button {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 14px;
    border-radius: 9px;
    color: var(--ink-soft);
    transition:
      background 0.14s,
      color 0.14s;
  }

  .segments button:disabled {
    opacity: 0.4;
  }

  .segments button.on {
    background: var(--lit);
    color: var(--lit-ink);
    font-weight: 600;
  }

  input[type="range"] {
    width: 200px;
    accent-color: var(--accent);
  }

  .language {
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--ink-soft);
  }

  .language select {
    height: 34px;
    padding: 0 10px;
    border-radius: 10px;
    border: 1px solid var(--rim-soft);
    background: var(--tile);
    color: var(--ink);
    font: inherit;
    color-scheme: dark;
  }

  .swatches {
    display: flex;
    gap: 8px;
  }

  .swatches button {
    width: 26px;
    height: 26px;
    border-radius: 99px;
    background: var(--swatch);
    box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.25);
    transition: transform 0.14s var(--ease);
  }

  .swatches button:hover {
    transform: scale(1.12);
  }

  .swatches button.on {
    outline: 2px solid var(--ink);
    outline-offset: 2px;
  }

  .note {
    margin: 0 0 12px;
    color: var(--ink-soft);
  }

  h3 {
    margin: 26px 0 2px;
    font: 600 13px var(--font);
    letter-spacing: 0.02em;
    color: var(--ink-soft);
  }

  .widgets {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .widgets li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 52px;
    padding: 6px 14px 6px 10px;
    border-radius: 14px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
  }

  .widgets li.off {
    background: none;
  }

  .widgets .glyph {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--tile);
  }

  .widgets .off .glyph {
    color: var(--ink-faint);
  }

  .widgets .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    margin-inline-start: 4px;
  }

  .widgets .text strong {
    font-weight: 600;
  }

  .widgets .text span {
    font-size: 12px;
    color: var(--ink-soft);
  }

  .widgets li > button {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: var(--ink-soft);
  }

  .widgets li > button:hover:not(:disabled) {
    background: var(--tile-hover);
    color: var(--ink);
  }

  .widgets li > button:disabled {
    opacity: 0.25;
  }

  .place {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .place input {
    width: 220px;
    height: 34px;
    padding: 0 12px;
    border-radius: 10px;
    border: 1px solid var(--rim-soft);
    background: var(--tile);
    user-select: text;
  }

  .place input::placeholder {
    color: var(--ink-faint);
  }

  .plain {
    padding: 6px 10px;
    border-radius: 8px;
    color: var(--ink-soft);
  }

  .plain:hover {
    background: var(--tile-hover);
    color: var(--ink);
  }

  .found {
    position: absolute;
    z-index: 2;
    top: 40px;
    inset-inline-start: 0;
    width: 300px;
    margin: 0;
    padding: 6px;
    list-style: none;
    border-radius: 12px;
    background: #1a1b21;
    border: 1px solid var(--rim);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.5);
  }

  .found button {
    display: flex;
    align-items: baseline;
    gap: 8px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    text-align: start;
  }

  .found button:hover {
    background: var(--tile-hover);
  }

  .found span {
    font-size: 12px;
    color: var(--ink-soft);
  }

  .found .none {
    padding: 8px 10px;
    color: var(--ink-soft);
  }

  .empty {
    margin: 24px 0;
    color: var(--ink-soft);
  }

  .pins {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
  }

  .pins li {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 48px;
    padding: 0 8px 0 10px;
    border-radius: 12px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
  }

  .pins .art {
    flex: none;
    width: 28px;
    height: 28px;
    margin-inline-end: 8px;
  }

  .pins .name {
    flex: 1;
    min-width: 0;
  }

  .pins button {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    color: var(--ink-soft);
  }

  .pins button:hover:not(:disabled) {
    background: var(--tile-press);
    color: var(--ink);
  }

  .pins button:disabled {
    opacity: 0.25;
  }

  .pins .remove:hover {
    background: var(--danger) !important;
    color: #fff !important;
  }

  .about {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 18px;
    text-align: center;
  }

  .about img {
    width: 84px;
    height: 84px;
  }

  .about h2 {
    margin: 10px 0 0;
    font: 600 26px var(--display);
  }

  .about p {
    margin: 4px 0 0;
    color: var(--ink-soft);
  }

  .about .version {
    margin-bottom: 12px;
    color: var(--ink-faint);
  }

  .about .by {
    margin-top: 14px;
    color: var(--ink);
  }

  .about strong {
    color: var(--accent);
    font-weight: 600;
  }

  .links {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 8px;
    margin-top: 24px;
  }

  .links button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 14px;
    border-radius: 11px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
  }

  .links button:hover {
    background: var(--tile-hover);
  }

  .links .quit:hover {
    background: color-mix(in srgb, var(--danger) 30%, transparent);
  }

  .updates {
    width: min(520px, 100%);
    margin-top: 6px;
    text-align: start;
  }

  .update {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 50px;
    color: var(--ink-soft);
  }

  .update .found {
    color: var(--ink);
  }

  .update button {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
    height: 34px;
    padding: 0 14px;
    border-radius: 10px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
  }

  .update button:hover:not(:disabled) {
    background: var(--tile-hover);
  }

  .update button:disabled {
    opacity: 0.5;
  }

  .update .go {
    background: var(--lit);
    border-color: transparent;
    color: var(--lit-ink);
  }

  .update .go:hover:not(:disabled) {
    background: #fff;
  }

  nav .news {
    width: 7px;
    height: 7px;
    margin-inline-start: auto;
    border-radius: 99px;
    background: var(--accent);
  }

  .about .thanks {
    max-width: 430px;
    margin-top: 28px;
    font-size: 12px;
    line-height: 1.55;
    color: var(--ink-faint);
  }
</style>
