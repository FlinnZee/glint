<script lang="ts">
  import { onMount } from "svelte";
  import logo from "../../assets/glint.svg";
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { change, dock } from "../lib/state.svelte";
  import type { About } from "../lib/types";
  import Row from "./Row.svelte";
  import Switch from "./Switch.svelte";

  type Section = "look" | "behaviour" | "apps" | "about";

  const sections: { id: Section; label: string; icon: IconName }[] = [
    { id: "look", label: "Look", icon: "sun" },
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

  onMount(async () => {
    about = await backend.about();
  });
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
          {entry.label}
        </button>
      {/each}
    </nav>
    <p class="hotkey" data-tauri-drag-region>
      <kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>T</kbd>
      <span>brings the Windows taskbar back, whatever happens.</span>
    </p>
  </aside>

  <main>
    <header data-tauri-drag-region>
      <h1 data-tauri-drag-region>{sections.find((entry) => entry.id === section)?.label}</h1>
      <button class="close" aria-label="Close" onclick={() => backend.closeSettings()}>
        <Icon name="close" size={16} />
      </button>
    </header>

    <div class="page">
      {#if section === "look"}
        <Row title="Layout" hint="A floating pill in the middle, or a bar from edge to edge.">
          <div class="segments">
            <button class:on={settings.layout === "pill"} onclick={() => change({ layout: "pill" })}>
              <Icon name="pill" size={18} /> Pill
            </button>
            <button class:on={settings.layout === "bar"} onclick={() => change({ layout: "bar" })}>
              <Icon name="bar" size={18} /> Bar
            </button>
          </div>
        </Row>

        <Row title="Icon size" hint="{settings.iconSize} px">
          <input
            type="range"
            min="32"
            max="64"
            step="2"
            value={settings.iconSize}
            oninput={(event) => change({ iconSize: Number(event.currentTarget.value) })}
          />
        </Row>

        <Row title="Magnify on hover" hint="Icons swell under the cursor.">
          <Switch on={settings.magnify} label="Magnify on hover" onchange={(magnify) => change({ magnify })} />
        </Row>

        <Row
          title="Glass"
          hint={dock.blur
            ? "Blur shows what is behind the dock. Solid is easier on old graphics cards."
            : "Blur needs Windows 11. On this system the glass is solid."}
        >
          <div class="segments">
            <button class:on={dock.blur && settings.glass === "blur"} disabled={!dock.blur} onclick={() => change({ glass: "blur" })}>
              Blur
            </button>
            <button class:on={!dock.blur || settings.glass === "solid"} onclick={() => change({ glass: "solid" })}>Solid</button>
          </div>
        </Row>

        <Row title="Darkness" hint="How much the glass is smoked.">
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={settings.tint}
            oninput={(event) => change({ tint: Number(event.currentTarget.value) })}
          />
        </Row>

        <Row title="Accent" hint="The running indicator and the things that are switched on.">
          <div class="swatches">
            {#each accents as accent (accent.value)}
              <button
                class:on={settings.accent.toLowerCase() === accent.value}
                style:--swatch={accent.value}
                title={accent.name}
                aria-label={accent.name}
                onclick={() => change({ accent: accent.value })}
              ></button>
            {/each}
          </div>
        </Row>
      {:else if section === "behaviour"}
        <Row title="Replace the Windows taskbar" hint="The taskbar is hidden while Glint runs and comes back when it quits.">
          <Switch on={settings.replaceTaskbar} label="Replace the Windows taskbar" onchange={(replaceTaskbar) => change({ replaceTaskbar })} />
        </Row>

        <Row title="Keep windows off the dock" hint="Maximised windows stop above the dock instead of going under it.">
          <Switch
            on={settings.reserveSpace && !settings.autoHide}
            disabled={settings.autoHide}
            label="Keep windows off the dock"
            onchange={(reserveSpace) => change({ reserveSpace })}
          />
        </Row>

        <Row title="Hide automatically" hint="The dock slides away and returns when the cursor touches the bottom edge.">
          <Switch on={settings.autoHide} label="Hide automatically" onchange={(autoHide) => change({ autoHide })} />
        </Row>

        <Row title="Step aside for fullscreen" hint="Games, videos and presentations get the whole screen.">
          <Switch on={settings.hideOnFullscreen} label="Step aside for fullscreen" onchange={(hideOnFullscreen) => change({ hideOnFullscreen })} />
        </Row>

        <Row title="Start with Windows">
          <Switch on={settings.autostart} label="Start with Windows" onchange={(autostart) => change({ autostart })} />
        </Row>

        <Row title="24-hour clock">
          <Switch on={settings.clock24h} label="24-hour clock" onchange={(clock24h) => change({ clock24h })} />
        </Row>

        <Row title="Show seconds">
          <Switch on={settings.showSeconds} label="Show seconds" onchange={(showSeconds) => change({ showSeconds })} />
        </Row>

        <Row title="Now playing on the dock" hint="A small chip with the current track while something plays.">
          <Switch on={settings.showMedia} label="Now playing on the dock" onchange={(showMedia) => change({ showMedia })} />
        </Row>
      {:else if section === "apps"}
        {#if settings.pins.length === 0}
          <p class="empty">Nothing pinned yet. Right-click an app on the dock or in the launcher to pin it.</p>
        {/if}
        <ul class="pins">
          {#each settings.pins as pin, i (pin.key)}
            <li>
              <span class="art"><AppIcon source={pin.icon} name={pin.name} /></span>
              <span class="name clip">{pin.name}</span>
              <button aria-label="Move {pin.name} left" disabled={i === 0} onclick={() => backend.movePin(pin.key, i - 1)}>
                <Icon name="up" size={15} />
              </button>
              <button
                aria-label="Move {pin.name} right"
                disabled={i === settings.pins.length - 1}
                onclick={() => backend.movePin(pin.key, i + 1)}
              >
                <Icon name="down" size={15} />
              </button>
              <button class="remove" aria-label="Unpin {pin.name}" onclick={() => backend.unpin(pin.key)}>
                <Icon name="close" size={15} />
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <div class="about">
          <img src={logo} alt="" draggable="false" />
          <h2>Glint</h2>
          <p class="version">Version {about?.version ?? ""}</p>
          <p>A glass dock that stands in for the Windows taskbar.</p>
          <p class="by">Made by <strong>{about?.author ?? "DRV0iD (NiMAA)"}</strong></p>

          <div class="links">
            <button onclick={() => backend.openPage("project")}><Icon name="external" size={15} /> Project page</button>
            <button onclick={() => backend.openPage("data")}><Icon name="folder" size={15} /> Settings folder</button>
            <button class="quit" onclick={() => backend.quit()}><Icon name="power" size={15} /> Restore taskbar and quit</button>
          </div>

          <p class="thanks">
            With thanks to Glass Dock by nixouuu and Lucent by Ayoub-Yone, the two projects that
            showed what a dock on Windows can be. Glint shares no code with either.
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
    border-right: 1px solid var(--rim-soft);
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
    text-align: left;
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
    margin-right: 3px;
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
    margin-right: 8px;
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

  .about .thanks {
    max-width: 430px;
    margin-top: 28px;
    font-size: 12px;
    line-height: 1.55;
    color: var(--ink-faint);
  }
</style>
