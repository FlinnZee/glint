<script lang="ts">
  import { onMount } from "svelte";
  import Dock from "./dock/Dock.svelte";
  import Settings from "./settings/Settings.svelte";
  import { language } from "./lib/i18n";
  import { markPreview } from "./lib/preview";
  import { connect, dock } from "./lib/state.svelte";

  // one bundle, two windows: the settings window loads the same page with ?view=settings
  const view = new URLSearchParams(location.search).get("view") === "settings" ? "settings" : "dock";
  document.documentElement.dataset.view = view;
  markPreview();

  let ready = $state(false);

  onMount(() => {
    void connect().then(() => (ready = true));
    // the dock is not a web page: no right-click "Reload", no accidental text drags
    window.addEventListener("contextmenu", (event) => event.preventDefault());
    window.addEventListener("dragstart", (event) => event.preventDefault());
  });

  $effect(() => {
    const root = document.documentElement;
    root.style.setProperty("--accent", dock.settings.accent);
    root.style.setProperty("--icon", `${dock.settings.iconSize}px`);
    root.style.setProperty("--tint", String(dock.settings.tint));
    // not `data-glass`: that attribute marks the surfaces themselves, see lib/shape.ts
    root.dataset.look = dock.blur ? dock.settings.glass : "solid";
  });

  $effect(() => {
    const speaking = language();
    document.documentElement.lang = speaking.id;
    document.documentElement.dir = speaking.rtl ? "rtl" : "ltr";
  });
</script>

{#if ready}
  {#if view === "settings"}
    <Settings />
  {:else}
    <Dock />
  {/if}
{/if}
