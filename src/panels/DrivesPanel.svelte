<script lang="ts">
  import { onMount } from "svelte";
  import { backend } from "../lib/backend";
  import { bytes } from "../lib/format";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock } from "../lib/state.svelte";
  import type { Drive } from "../lib/types";
  import Panel from "./Panel.svelte";

  let busy = $state("");
  let refused = $state("");

  onMount(() => {
    void backend.drives().then((drives) => (dock.drives = drives));
  });

  async function eject(drive: Drive): Promise<void> {
    busy = drive.letter;
    refused = "";
    try {
      dock.drives = await backend.ejectDrive(drive.letter);
    } catch {
      refused = drive.letter;
    }
    busy = "";
  }

  function used(drive: Drive): number {
    return drive.total > 0 ? ((drive.total - drive.free) / drive.total) * 100 : 0;
  }
</script>

<Panel width={332} anchor={dock.anchor} label={t("USB drives")}>
  <div class="label heading">{t("USB drives")}</div>
  <ul>
    {#each dock.drives as drive (drive.letter)}
      <li class="tile">
        <Icon name="usb" size={22} />
        <div class="about">
          <strong class="clip">{drive.label || t("USB drive")} ({drive.letter}:)</strong>
          <span class="meter"><span style:width="{used(drive)}%"></span></span>
          <span class="room numeric">{t("{free} free of {total}", { free: bytes(drive.free), total: bytes(drive.total) })}</span>
          {#if refused === drive.letter}
            <span class="refused">{t("Still in use. Close what is open on it and try again.")}</span>
          {/if}
        </div>
        <button
          class="eject"
          aria-label={t("Eject {name}", { name: `${drive.letter}:` })}
          title={t("Safely remove")}
          disabled={busy === drive.letter}
          onclick={() => eject(drive)}
        >
          <Icon name="eject" size={18} />
        </button>
      </li>
    {/each}
  </ul>
</Panel>

<style>
  .heading {
    padding: 2px 4px 10px;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 5px;
    flex: 1;
    min-width: 0;
  }

  .meter {
    height: 4px;
    border-radius: 99px;
    background: var(--tile-press);
    overflow: hidden;
  }

  .meter span {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: var(--accent);
  }

  .room {
    font-size: 11px;
    color: var(--ink-soft);
  }

  .refused {
    font-size: 12px;
    color: var(--danger);
  }

  .eject {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 12px;
    background: var(--tile);
    transition: background 0.14s;
  }

  .eject:hover:not(:disabled) {
    background: var(--lit);
    color: var(--lit-ink);
  }

  .eject:disabled {
    opacity: 0.4;
  }
</style>
