<script lang="ts">
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { change, closeAll, dock } from "../lib/state.svelte";
  import type { MenuTarget } from "../lib/types";
  import Panel from "./Panel.svelte";

  let { target }: { target: MenuTarget } = $props();

  // looked up fresh every time, so the list of windows stays current while the menu is open
  const app = $derived(target.kind === "app" ? dock.apps.find((entry) => entry.key === target.key) : undefined);

  $effect(() => {
    // the app quit and was not pinned: nothing left to show a menu for
    if (target.kind === "app" && !app) closeAll();
  });

  function run(action: () => unknown): void {
    closeAll();
    void action();
  }
</script>

<Panel width={248} anchor={target.x} label="Menu" snug>
  {#if app}
    <div class="heading clip">{app.name}</div>

    {#each app.windows as window (window.id)}
      <div class="item window" class:current={window.active}>
        <button class="grow" onclick={() => run(() => backend.windowAction(window.id, "focus"))}>
          <Icon name="window" size={15} />
          <span class="clip">{window.title}</span>
        </button>
        <button class="x" aria-label="Close {window.title}" onclick={() => backend.windowAction(window.id, "close")}>
          <Icon name="close" size={13} />
        </button>
      </div>
    {/each}

    {#if app.windows.length > 0}
      <hr />
    {/if}

    <button class="item" onclick={() => run(() => backend.appClicked(app.key, true))}>
      <Icon name="plus" size={15} />
      <span>{app.windows.length > 0 ? "New window" : "Open"}</span>
    </button>

    {#if app.pinned}
      <button class="item" onclick={() => run(() => backend.unpin(app.key))}>
        <Icon name="unpin" size={15} />
        <span>Unpin from dock</span>
      </button>
    {:else}
      <button class="item" onclick={() => run(() => backend.pin({ key: app.key, name: app.name, icon: app.icon, launch: app.launch }))}>
        <Icon name="pin" size={15} />
        <span>Pin to dock</span>
      </button>
    {/if}

    {#if app.windows.length > 0}
      <button
        class="item danger"
        onclick={() => run(() => Promise.all(app.windows.map((window) => backend.windowAction(window.id, "close"))))}
      >
        <Icon name="close" size={15} />
        <span>{app.windows.length > 1 ? `Close all ${app.windows.length} windows` : "Close window"}</span>
      </button>
    {/if}
  {:else if target.kind === "dock"}
    <button class="item" onclick={() => run(() => backend.openSettings())}>
      <Icon name="sliders" size={15} />
      <span>Settings</span>
    </button>
    <button
      class="item"
      onclick={() => run(() => change({ layout: dock.settings.layout === "pill" ? "bar" : "pill" }))}
    >
      <Icon name={dock.settings.layout === "pill" ? "bar" : "pill"} size={15} />
      <span>Switch to {dock.settings.layout === "pill" ? "full-width bar" : "floating pill"}</span>
    </button>
    <button class="item" onclick={() => run(() => backend.openPage("taskmanager"))}>
      <Icon name="pulse" size={15} />
      <span>Task Manager</span>
    </button>
    <hr />
    <button class="item danger" onclick={() => run(() => backend.quit())}>
      <Icon name="power" size={15} />
      <span>Restore taskbar and quit</span>
    </button>
  {:else if target.kind === "start"}
    <button class="item" onclick={() => run(() => backend.chooseStartImage())}>
      <Icon name="image" size={15} />
      <span>{t("Choose a picture…")}</span>
    </button>
    {#if dock.settings.startImage}
      <button class="item" onclick={() => run(() => backend.clearStartImage())}>
        <Icon name="grid" size={15} />
        <span>{t("Back to the default")}</span>
      </button>
    {/if}
    <hr />
    <button class="item" onclick={() => run(() => backend.openSettings())}>
      <Icon name="sliders" size={15} />
      <span>{t("Settings")}</span>
    </button>
  {/if}
</Panel>

<style>
  .heading {
    padding: 6px 10px 8px;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-faint);
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 34px;
    padding: 0 10px;
    border-radius: 10px;
    text-align: left;
    color: var(--ink);
    transition: background 0.1s;
  }

  button.item:hover,
  .window:hover {
    background: var(--tile-hover);
  }

  .item :global(svg) {
    color: var(--ink-soft);
  }

  .window {
    padding: 0 4px 0 0;
    gap: 2px;
  }

  .window.current .grow {
    font-weight: 600;
  }

  .window.current :global(svg) {
    color: var(--accent);
  }

  .grow {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
    min-width: 0;
    height: 34px;
    padding-left: 10px;
    text-align: left;
  }

  .x {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    opacity: 0;
  }

  .window:hover .x,
  .x:focus-visible {
    opacity: 1;
  }

  .x:hover {
    background: color-mix(in srgb, var(--danger) 80%, transparent);
  }

  .x:hover :global(svg) {
    color: #fff;
  }

  .danger:hover {
    background: color-mix(in srgb, var(--danger) 26%, transparent);
  }

  hr {
    height: 1px;
    margin: 6px 8px;
    border: 0;
    background: var(--rim-soft);
  }
</style>
