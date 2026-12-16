<script lang="ts">
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock } from "../lib/state.svelte";
</script>

<button class="stats numeric" onclick={() => backend.openPage("taskmanager")} title={t("Open Task Manager")}>
  <Icon name="pulse" size={16} />
  <span>{dock.pulse.cpu}%</span>
  <span class="faint">{t("CPU")}</span>
  <span>{dock.pulse.memory}%</span>
  <span class="faint">{t("RAM")}</span>
</button>

<style>
  .stats {
    display: flex;
    align-items: center;
    gap: 5px;
    flex: none;
    height: calc(var(--icon) - 4px);
    padding: 0 14px;
    border-radius: 13px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    font-weight: 600;
    transition: background 0.14s;
  }

  .stats:hover {
    background: var(--tile-hover);
  }

  .faint {
    margin-inline-end: 6px;
    font-weight: 400;
    font-size: 11px;
    color: var(--ink-faint);
  }

  .faint:last-child {
    margin-inline-end: 0;
  }
</style>
