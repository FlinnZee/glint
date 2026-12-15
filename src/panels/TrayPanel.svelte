<script lang="ts">
  import { onMount } from "svelte";
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock } from "../lib/state.svelte";
  import type { TrayIcon } from "../lib/types";
  import Panel from "./Panel.svelte";

  let icons = $state<TrayIcon[]>([]);
  let active = $state(true);
  let loaded = $state(false);
  let pointed = $state<TrayIcon | null>(null);

  async function refresh(): Promise<void> {
    const tray = await backend.trayIcons();
    icons = tray.icons;
    active = tray.active;
    loaded = true;
    if (pointed && !icons.some((icon) => icon.id === pointed?.id)) pointed = null;
  }

  onMount(() => {
    void refresh();
    // programs change their icon whenever they like and nothing announces it here
    const timer = setInterval(refresh, 1000);
    return () => clearInterval(timer);
  });

  // tooltips often carry a second line of detail
  function name(icon: TrayIcon): string {
    return icon.tip.split("\n")[0].trim() || t("Unnamed program");
  }

  function press(event: MouseEvent, icon: TrayIcon, button: "left" | "right" | "double"): void {
    event.preventDefault();
    void backend.trayPress(icon.id, button);
  }

  const columns = $derived(Math.min(Math.max(icons.length, 4), 7));
</script>

<Panel width={columns * 44 + 28} anchor={dock.anchor} label={t("Background apps")}>
  <div class="label heading">{t("Background apps")}</div>
  {#if icons.length > 0}
    <div class="icons" style:--columns={columns}>
      {#each icons as icon (icon.id)}
        <button
          aria-label={name(icon)}
          onclick={(event) => press(event, icon, "left")}
          ondblclick={(event) => press(event, icon, "double")}
          oncontextmenu={(event) => press(event, icon, "right")}
          onpointerenter={() => (pointed = icon)}
          onpointerleave={() => (pointed = null)}
          onfocus={() => (pointed = icon)}
          onblur={() => (pointed = null)}
        >
          {#if icon.icon}
            <img src={icon.icon} alt="" draggable="false" />
          {:else}
            <Icon name="grid" size={18} />
          {/if}
        </button>
      {/each}
    </div>
    <div class="about clip">{pointed ? pointed.tip.replace(/\s*\n\s*/g, " · ") : t("Click, double click or right click, like on the taskbar.")}</div>
  {:else if loaded}
    <p class="empty">
      {active
        ? t("Nothing here yet. Programs show up as they announce themselves.")
        : t("Windows is showing these on its own taskbar.")}
    </p>
  {/if}
</Panel>

<style>
  .heading {
    padding: 2px 4px 10px;
  }

  .icons {
    display: grid;
    grid-template-columns: repeat(var(--columns), 40px);
    gap: 4px;
    justify-content: center;
  }

  .icons button {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 11px;
    transition: background 0.12s;
  }

  .icons button:hover,
  .icons button:focus-visible {
    background: var(--tile-hover);
  }

  .icons button:active {
    background: var(--tile-press);
  }

  .icons img {
    width: 20px;
    height: 20px;
  }

  .about {
    margin-top: 10px;
    padding: 0 4px;
    font-size: 12px;
    color: var(--ink-soft);
    text-align: center;
  }

  .empty {
    margin: 4px 4px 2px;
    font-size: 13px;
    color: var(--ink-soft);
  }
</style>
