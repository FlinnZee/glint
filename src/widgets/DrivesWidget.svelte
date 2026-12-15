<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";

  const letters = $derived(dock.drives.map((drive) => drive.letter).join(" "));

  $effect(() => {
    // the last drive went away while its panel was open
    if (dock.drives.length === 0 && dock.panel === "drives") dock.panel = null;
  });
</script>

<!-- takes no room on the dock until something is plugged in -->
{#if dock.drives.length > 0}
  <button
    class="cell"
    class:open={dock.panel === "drives"}
    aria-label={t("USB drives")}
    onclick={(event) => toggle("drives", event.currentTarget)}
  >
    <Icon name="usb" />
    <span class="letters">{letters}</span>
  </button>
{/if}

<style>
  .letters {
    font-size: 12px;
    font-weight: 600;
  }
</style>
