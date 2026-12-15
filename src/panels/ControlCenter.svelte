<script lang="ts">
  import { backend } from "../lib/backend";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { closeAll, dock } from "../lib/state.svelte";
  import Panel from "./Panel.svelte";
  import PowerRow from "./PowerRow.svelte";
  import Slider from "./Slider.svelte";

  const pulse = $derived(dock.pulse);
  const net = $derived(pulse.network);

  const netIcon = $derived.by((): IconName => {
    if (net.kind === "none" || !net.online) return "offline";
    return net.kind === "wifi" ? "wifi" : "wired";
  });

  const netDetail = $derived.by(() => {
    if (net.kind === "none") return "Not connected";
    if (!net.online) return "No internet";
    return net.kind === "wifi" ? `Wi-Fi · ${net.bars} of 5` : "Wired";
  });

  const soundIcon = $derived.by((): IconName => {
    if (pulse.muted || pulse.volume === 0) return "mute";
    return (pulse.volume ?? 0) < 40 ? "volume-low" : "volume";
  });

  const shortcuts: { page: string; label: string; icon: IconName }[] = [
    { page: "snip", label: "Screenshot", icon: "snip" },
    { page: "nightlight", label: "Night light", icon: "moon" },
    { page: "taskmanager", label: "Tasks", icon: "pulse" },
  ];

  function page(name: string): void {
    closeAll();
    void backend.openPage(name);
  }

  function settings(): void {
    closeAll();
    void backend.openSettings();
  }
</script>

<Panel width={372} anchor={dock.anchor} label="Control center">
  <div class="stack">
    <div class="pair">
      <button class="tile card" onclick={() => page(net.kind === "wifi" ? "wifi" : "network")}>
        <span class="badge" class:on={net.online}><Icon name={netIcon} size={19} /></span>
        <span class="title clip">{net.name || "Network"}</span>
        <span class="detail clip">{netDetail}</span>
      </button>

      {#if pulse.bluetooth !== null}
        <button
          class="tile card"
          title="Right-click for Bluetooth settings"
          onclick={() => backend.setBluetooth(!pulse.bluetooth)}
          oncontextmenu={() => page("bluetooth")}
        >
          <span class="badge" class:on={pulse.bluetooth}><Icon name="bluetooth" size={19} /></span>
          <span class="title">Bluetooth</span>
          <span class="detail">{pulse.bluetooth ? "On" : "Off"}</span>
        </button>
      {:else}
        <button class="tile card" onclick={() => page("sound")}>
          <span class="badge"><Icon name="volume" size={19} /></span>
          <span class="title">Sound</span>
          <span class="detail">Devices and output</span>
        </button>
      {/if}
    </div>

    {#if pulse.media}
      <div class="tile media">
        <span class="cover">
          {#if dock.cover}
            <img src={dock.cover} alt="" draggable="false" />
          {:else}
            <Icon name="note" size={20} />
          {/if}
        </span>
        <span class="track">
          <span class="title clip">{pulse.media.title}</span>
          <span class="detail clip">{pulse.media.artist || "Now playing"}</span>
        </span>
        <span class="transport">
          <button aria-label="Previous" onclick={() => backend.mediaControl("previous")}><Icon name="previous" size={16} filled /></button>
          <button class="main" aria-label={pulse.media.playing ? "Pause" : "Play"} onclick={() => backend.mediaControl("toggle")}>
            <Icon name={pulse.media.playing ? "pause" : "play"} size={17} filled={!pulse.media.playing} />
          </button>
          <button aria-label="Next" onclick={() => backend.mediaControl("next")}><Icon name="next" size={16} filled /></button>
        </span>
      </div>
    {/if}

    {#if pulse.volume !== null}
      <Slider
        label="Volume"
        icon={soundIcon}
        value={pulse.muted ? 0 : pulse.volume}
        onchange={(value) => {
          if (pulse.muted && value > 0) void backend.setMuted(false);
          void backend.setVolume(value);
        }}
        onicon={() => backend.setMuted(!pulse.muted)}
      />
    {/if}

    {#if pulse.brightness !== null}
      <Slider label="Brightness" icon="sun" value={pulse.brightness} onchange={(value) => backend.setBrightness(value)} />
    {/if}

    <div class="shortcuts">
      {#each shortcuts as shortcut (shortcut.page)}
        <button class="tile" onclick={() => page(shortcut.page)}>
          <Icon name={shortcut.icon} size={17} />
          <span>{shortcut.label}</span>
        </button>
      {/each}
      <button class="tile" onclick={settings}>
        <Icon name="sliders" size={17} />
        <span>Glint</span>
      </button>
    </div>

    <PowerRow />
  </div>
</Panel>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
    padding: 12px 14px 13px;
    border-radius: 18px;
    text-align: left;
  }

  .badge {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    margin-bottom: 12px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink-soft);
    transition:
      background 0.16s,
      color 0.16s;
  }

  .badge.on {
    background: var(--accent);
    color: #1a1508;
  }

  .title {
    max-width: 100%;
    font-weight: 600;
    font-size: 13.5px;
  }

  .detail {
    max-width: 100%;
    font-size: 12px;
    color: var(--ink-soft);
  }

  .media {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 10px;
    border-radius: 18px;
  }

  .cover {
    display: grid;
    place-items: center;
    flex: none;
    width: 46px;
    height: 46px;
    border-radius: 11px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.1);
    color: var(--ink-soft);
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .track {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 2px;
    flex: none;
  }

  .transport button {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 99px;
    transition: background 0.14s;
  }

  .transport button:hover {
    background: var(--tile-press);
  }

  .transport .main {
    width: 36px;
    height: 36px;
    background: var(--lit);
    color: var(--lit-ink);
  }

  .transport .main:hover {
    background: #fff;
  }

  .shortcuts {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  .shortcuts button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 10px 4px 8px;
    border-radius: 14px;
    font-size: 11.5px;
    color: var(--ink-soft);
  }

  .shortcuts :global(svg) {
    color: var(--ink);
  }
</style>
