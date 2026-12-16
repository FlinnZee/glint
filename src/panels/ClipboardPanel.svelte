<script lang="ts">
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { closeAll, dock } from "../lib/state.svelte";
  import type { ClipItem } from "../lib/types";
  import Panel from "./Panel.svelte";

  function paste(item: ClipItem): void {
    // close first: the paste goes to the window that gets the keyboard back
    closeAll();
    void backend.clipboardPaste(item.id);
  }

  async function forget(event: MouseEvent, item: ClipItem): Promise<void> {
    event.stopPropagation();
    dock.clips = await backend.clipboardRemove(item.id);
  }

  async function clear(): Promise<void> {
    await backend.clipboardClear();
    dock.clips = [];
  }
</script>

<Panel width={356} anchor={dock.anchor} label={t("Clipboard")}>
  <header>
    <span class="label">{t("Clipboard")}</span>
    {#if dock.clips.length > 0}
      <button class="clear" onclick={clear}>{t("Clear")}</button>
    {/if}
  </header>

  {#if dock.clips.length === 0}
    <p class="empty">{t("Nothing copied yet. What you copy from now on is listed here until Glint quits.")}</p>
  {:else}
    <ul>
      {#each dock.clips as item (item.id)}
        <li>
          <button class="entry tile" onclick={() => paste(item)} title={t("Paste")}>
            {#if item.kind === "picture" && item.thumb}
              <img src={item.thumb} alt="" draggable="false" />
              <span class="meta numeric">{item.width} × {item.height}</span>
            {:else}
              <span class="text">{item.text}</span>
            {/if}
          </button>
          <button class="forget" aria-label={t("Remove")} onclick={(event) => forget(event, item)}>
            <Icon name="close" size={13} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</Panel>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 26px;
    padding: 0 4px 10px;
  }

  .clear {
    padding: 4px 10px;
    border-radius: 8px;
    font-size: 12px;
    color: var(--ink-soft);
  }

  .clear:hover {
    background: var(--tile-hover);
    color: var(--ink);
  }

  .empty {
    margin: 0;
    padding: 18px 12px 22px;
    text-align: center;
    color: var(--ink-soft);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 460px;
    margin: 0;
    padding: 0 2px 0 0;
    overflow-y: auto;
    list-style: none;
  }

  li {
    position: relative;
  }

  .entry {
    display: block;
    width: 100%;
    padding: 10px 34px 10px 12px;
    border-radius: 14px;
    text-align: start;
  }

  .text {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    white-space: pre-wrap;
    word-break: break-word;
    user-select: none;
  }

  img {
    display: block;
    max-width: 100%;
    max-height: 120px;
    border-radius: 8px;
  }

  .meta {
    display: block;
    margin-top: 6px;
    font-size: 11px;
    color: var(--ink-faint);
  }

  .forget {
    position: absolute;
    top: 7px;
    inset-inline-end: 7px;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 8px;
    opacity: 0;
    color: var(--ink-soft);
  }

  li:hover .forget,
  .forget:focus-visible {
    opacity: 1;
  }

  .forget:hover {
    background: color-mix(in srgb, var(--danger) 80%, transparent);
    color: #fff;
  }
</style>
