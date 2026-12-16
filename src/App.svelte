<script lang="ts">
  import { onMount } from "svelte";
  import Dock from "./dock/Dock.svelte";
  import Lens from "./dock/Lens.svelte";
  import Mirror from "./dock/Mirror.svelte";
  import Settings from "./settings/Settings.svelte";
  import { language } from "./lib/i18n";
  import { markPreview } from "./lib/preview";
  import { connect, dock } from "./lib/state.svelte";

  // one bundle for every window: the settings window loads the same page with
  // ?view=settings, a dock on another screen with ?view=mirror
  const asked = new URLSearchParams(location.search).get("view");
  const view = asked === "settings" || asked === "mirror" ? asked : "dock";
  document.documentElement.dataset.view = view;
  markPreview();

  let ready = $state(false);

  const liquid = $derived(dock.settings.glass === "liquid" && dock.liquid);
  // Liquid glass is drawn from a picture of the screen. Until that arrives, and
  // whenever it stops arriving, the surfaces look the way they do with blur.
  const look = $derived.by(() => {
    // nothing is behind the copies on the other screens to blur or bend
    if (view === "mirror") return "solid";
    if (liquid && dock.lens) return "liquid";
    return dock.blur && dock.settings.glass !== "solid" ? "blur" : "solid";
  });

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
    root.dataset.look = look;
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
  {:else if view === "mirror"}
    <Mirror />
  {:else}
    {#if liquid}
      <Lens />
    {/if}
    <Dock />
  {/if}
{/if}
