<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";
</script>

<!-- with the Windows taskbar on screen its own corner does this job -->
{#if dock.settings.replaceTaskbar}
  <button
    class="cell"
    class:open={dock.panel === "tray"}
    aria-label={t("Background apps")}
    onclick={(event) => toggle("tray", event.currentTarget)}
  >
    <Icon name="up" />
  </button>
{/if}
