<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";
</script>

<button
  class="cell"
  class:open={dock.panel === "clipboard"}
  aria-label={t("Clipboard")}
  onclick={(event) => toggle("clipboard", event.currentTarget)}
>
  <Icon name="clipboard" />
  {#if dock.clips.length > 0}
    <span class="count numeric">{dock.clips.length}</span>
  {/if}
</button>

<style>
  .count {
    font-size: 12px;
    font-weight: 600;
    opacity: 0.8;
  }
</style>
