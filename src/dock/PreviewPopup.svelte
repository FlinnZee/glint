<script lang="ts">
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock, hidePreview, holdPreview, leavePreview } from "../lib/state.svelte";

  // more than this and the row would not fit next to the dock on a small screen
  const MOST = 6;
  const CARD = 208;

  let { target }: { target: { key: string; x: number } } = $props();

  const app = $derived(dock.apps.find((entry) => entry.key === target.key));
  const windows = $derived((app?.windows ?? []).slice(0, MOST));
  const width = $derived(windows.length * CARD + (windows.length - 1) * 8 + 20);

  let viewport = $state(window.innerWidth);
  const left = $derived(Math.round(Math.min(Math.max(target.x - width / 2, 12), viewport - width - 12)));

  $effect(() => {
    // the last window closed while its preview was up
    if (windows.length === 0) hidePreview();
  });

  function focus(id: string): void {
    hidePreview();
    void backend.windowAction(id, "focus");
  }

  function close(event: MouseEvent, id: string): void {
    event.stopPropagation();
    void backend.windowAction(id, "close");
  }
</script>

<svelte:window bind:innerWidth={viewport} />

{#if app && windows.length > 0}
  <div
    class="previews glass"
    data-glass
    data-hot
    style:width="{width}px"
    style:left="{left}px"
    onpointerenter={holdPreview}
    onpointerleave={leavePreview}
    role="group"
    aria-label={t("Windows of {name}", { name: app.name })}
  >
    {#each windows as window (window.id)}
      <div class="card" class:current={window.active}>
        <div class="title">
          <span class="clip">{window.title}</span>
          <button aria-label={t("Close {name}", { name: window.title })} onclick={(event) => close(event, window.id)}>
            <Icon name="close" size={12} />
          </button>
        </div>
        <!-- the compositor paints the window into this box, on top of the icon -->
        <button class="shot" data-shot={window.id} aria-label={window.title} onclick={() => focus(window.id)}>
          <span class="icon"><AppIcon source={app.icon} name={app.name} /></span>
        </button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .previews {
    position: absolute;
    bottom: calc(var(--panel-bottom) + var(--headroom, 0px));
    display: flex;
    gap: 8px;
    padding: 10px;
    border-radius: 18px;
    animation: rise 0.16s var(--ease) both;
  }

  @keyframes rise {
    from {
      transform: translateY(8px);
    }
  }

  .card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: none;
    width: 208px;
    padding: 6px;
    border-radius: 12px;
    transition: background 0.12s;
  }

  .card:hover {
    background: var(--tile-hover);
  }

  .title {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 20px;
    padding-inline-start: 4px;
    font-size: 12px;
    color: var(--ink-soft);
  }

  .current .title {
    color: var(--ink);
    font-weight: 600;
  }

  .title .clip {
    flex: 1;
  }

  .title button {
    display: grid;
    place-items: center;
    flex: none;
    width: 20px;
    height: 20px;
    border-radius: 6px;
    opacity: 0;
  }

  .card:hover .title button,
  .title button:focus-visible {
    opacity: 1;
  }

  .title button:hover {
    background: color-mix(in srgb, var(--danger) 80%, transparent);
    color: #fff;
  }

  .shot {
    display: grid;
    place-items: center;
    width: 196px;
    height: 118px;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.28);
  }

  .icon {
    width: 40px;
    height: 40px;
    opacity: 0.85;
  }
</style>
