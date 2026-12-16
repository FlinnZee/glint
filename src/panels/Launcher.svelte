<script lang="ts">
  import { onMount, tick } from "svelte";
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import { match, uptime } from "../lib/format";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { closeAll, dock } from "../lib/state.svelte";
  import type { Installed } from "../lib/types";
  import Panel from "./Panel.svelte";
  import PowerRow from "./PowerRow.svelte";

  const COLUMNS = 6;

  let apps = $state<Installed[]>([]);
  let query = $state("");
  let selected = $state(0);
  let input: HTMLInputElement;
  let grid: HTMLElement;

  const pinned = $derived(new Set(dock.settings.pins.map((pin) => pin.key)));

  const shown = $derived.by(() => {
    if (!query.trim()) return apps;
    return apps
      .map((app) => ({ app, score: match(app.name, query) }))
      .filter((entry) => entry.score > 0)
      .sort((a, b) => b.score - a.score || a.app.name.localeCompare(b.app.name))
      .map((entry) => entry.app);
  });

  onMount(async () => {
    apps = await backend.installedApps();
    await tick();
    input?.focus();
  });

  $effect(() => {
    // a new search starts again from the best match
    void query;
    selected = 0;
  });

  function open(app: Installed | undefined): void {
    if (!app) return;
    closeAll();
    void backend.launch(app.launch);
  }

  function togglePin(app: Installed): void {
    if (pinned.has(app.key)) void backend.unpin(app.key);
    else void backend.pin({ key: app.key, name: app.name, icon: app.icon, launch: app.launch });
  }

  async function select(next: number): Promise<void> {
    selected = Math.min(Math.max(next, 0), shown.length - 1);
    await tick();
    grid?.querySelector(".selected")?.scrollIntoView({ block: "nearest" });
  }

  function keys(event: KeyboardEvent): void {
    // in a right-to-left language the grid runs the other way, and so do the arrows
    const mirrored = document.documentElement.dir === "rtl";
    const key =
      mirrored && event.key === "ArrowRight" ? "ArrowLeft" : mirrored && event.key === "ArrowLeft" ? "ArrowRight" : event.key;
    switch (key) {
      case "Enter":
        open(shown[selected]);
        break;
      case "ArrowRight":
        // only steal the arrow from the text cursor when it is already at the end
        if (input.selectionStart !== query.length) return;
        void select(selected + 1);
        break;
      case "ArrowLeft":
        if (selected === 0 || input.selectionStart !== query.length) return;
        void select(selected - 1);
        break;
      case "ArrowDown":
        void select(selected + COLUMNS);
        break;
      case "ArrowUp":
        void select(selected - COLUMNS);
        break;
      case "Escape":
        if (!query) return;
        query = "";
        event.stopPropagation();
        break;
      default:
        return;
    }
    event.preventDefault();
  }
</script>

<Panel width={664} anchor={dock.anchor} label={t("Apps")}>
  <label class="search">
    <Icon name="search" size={18} />
    <input
      bind:this={input}
      bind:value={query}
      onkeydown={keys}
      placeholder={t("Search apps")}
      spellcheck="false"
      autocomplete="off"
      aria-label={t("Search apps")}
    />
    {#if query}
      <button class="clear" aria-label={t("Clear")} onclick={() => ((query = ""), input.focus())}>
        <Icon name="close" size={14} />
      </button>
    {/if}
  </label>

  <div class="grid" bind:this={grid}>
    {#each shown as app, i (app.id)}
      <button
        class="entry"
        class:selected={i === selected && query !== ""}
        title="{app.name}&#10;{pinned.has(app.key) ? t('Right-click to unpin from the dock') : t('Right-click to pin to the dock')}"
        onclick={() => open(app)}
        oncontextmenu={() => togglePin(app)}
      >
        <span class="art"><AppIcon source={app.icon} name={app.name} lazy /></span>
        <span class="name">{app.name}</span>
        {#if pinned.has(app.key)}
          <span class="mark"><Icon name="pin" size={11} /></span>
        {/if}
      </button>
    {:else}
      <p class="empty">
        {#if apps.length === 0}
          {t("Looking for your apps…")}
        {:else}
          {t("Nothing matches “{query}”.", { query })}
        {/if}
      </p>
    {/each}
  </div>

  <footer>
    <dl class="stats numeric">
      <div><dt>{t("CPU")}</dt><dd>{dock.pulse.cpu}%</dd></div>
      <div><dt>{t("Memory")}</dt><dd>{dock.pulse.memory}%</dd></div>
      <div><dt>{t("Up")}</dt><dd>{uptime(dock.pulse.uptime)}</dd></div>
    </dl>
    <div class="power"><PowerRow /></div>
  </footer>
</Panel>

<style>
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 8px 0 14px;
    border-radius: 15px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    color: var(--ink-soft);
    transition: border-color 0.14s;
  }

  .search:focus-within {
    border-color: var(--rim);
  }

  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    background: none;
    border: 0;
    font-size: 14px;
    color: var(--ink);
  }

  /* the field around it shows the focus */
  input:focus-visible {
    outline: none;
  }

  input::placeholder {
    color: var(--ink-faint);
  }

  .clear {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
  }

  .clear:hover {
    background: var(--tile-hover);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    grid-auto-rows: 92px;
    gap: 4px;
    height: 388px;
    margin: 12px -6px 0;
    padding: 0 6px 8px;
    overflow-y: auto;
    align-content: start;
  }

  .entry {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 12px 4px 0;
    border-radius: 14px;
    border: 1px solid transparent;
    transition: background 0.12s;
  }

  .entry:hover,
  .entry.selected {
    background: var(--tile-hover);
  }

  .entry.selected {
    border-color: var(--rim);
  }

  .entry:active .art {
    transform: scale(0.9);
  }

  .art {
    width: 40px;
    height: 40px;
    transition: transform 0.14s var(--ease);
  }

  .name {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    max-width: 100%;
    font-size: 11.5px;
    line-height: 1.2;
    text-align: center;
    color: var(--ink-soft);
    overflow-wrap: anywhere;
  }

  .entry:hover .name,
  .entry.selected .name {
    color: var(--ink);
  }

  .mark {
    position: absolute;
    top: 6px;
    inset-inline-end: 8px;
    color: var(--accent);
  }

  .empty {
    grid-column: 1 / -1;
    margin: 0;
    padding-top: 120px;
    text-align: center;
    color: var(--ink-faint);
  }

  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding-top: 12px;
    border-top: 1px solid var(--rim-soft);
  }

  .stats {
    display: flex;
    gap: 22px;
    margin: 0;
    padding-inline-start: 6px;
  }

  dt {
    font-size: 10.5px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-faint);
  }

  dd {
    margin: 1px 0 0;
    font: 600 15px var(--display);
  }

  .power {
    width: 300px;
  }
</style>
