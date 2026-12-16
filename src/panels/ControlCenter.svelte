<script lang="ts">
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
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
    if (net.kind === "none") return t("Not connected");
    if (!net.online) return t("No internet");
    return net.kind === "wifi" ? t("Wi-Fi · {bars} of 5", { bars: net.bars }) : t("Wired");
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

<Panel width={372} anchor={dock.anchor} label={t("Control center")}>
  <div class="stack">
    <div class="pair">
      <button class="tile card" onclick={() => page(net.kind === "wifi" ? "wifi" : "network")}>
        <span class="badge" class:on={net.online}><Icon name={netIcon} size={19} /></span>
        <span class="title clip">{net.name || t("Network")}</span>
        <span class="detail clip">{netDetail}</span>
      </button>

      {#if pulse.bluetooth !== null}
        <button
          class="tile card"
          title={t("Right-click for Bluetooth settings")}
          onclick={() => backend.setBluetooth(!pulse.bluetooth)}
          oncontextmenu={() => page("bluetooth")}
        >
          <span class="badge" class:on={pulse.bluetooth}><Icon name="bluetooth" size={19} /></span>
          <span class="title">{t("Bluetooth")}</span>
          <span class="detail">{pulse.bluetooth ? t("On") : t("Off")}</span>
        </button>
      {:else}
        <button class="tile card" onclick={() => page("sound")}>
          <span class="badge"><Icon name="volume" size={19} /></span>
          <span class="title">{t("Sound")}</span>
          <span class="detail">{t("Devices and output")}</span>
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
          <span class="detail clip">{pulse.media.artist || t("Now playing")}</span>
        </span>
        <span class="transport">
          <button aria-label={t("Previous")} onclick={() => backend.mediaControl("previous")}><Icon name="previous" size={16} filled /></button>
          <button class="main" aria-label={pulse.media.playing ? t("Pause") : t("Play")} onclick={() => backend.mediaControl("toggle")}>
            <Icon name={pulse.media.playing ? "pause" : "play"} size={17} filled={!pulse.media.playing} />
          </button>
          <button aria-label={t("Next")} onclick={() => backend.mediaControl("next")}><Icon name="next" size={16} filled /></button>
        </span>
      </div>
    {/if}

    {#if pulse.volume !== null}
      <Slider
        label={t("Volume")}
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
      <Slider label={t("Brightness")} icon="sun" value={pulse.brightness} onchange={(value) => backend.setBrightness(value)} />
    {/if}

    <div class="shortcuts">
      {#each shortcuts as shortcut (shortcut.page)}
        <button class="tile" onclick={() => page(shortcut.page)}>
          <Icon name={shortcut.icon} size={17} />
          <span>{t(shortcut.label)}</span>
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
    text-align: start;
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
    /* previous, play, next: the same order everywhere */
    direction: ltr;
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
