<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { toggle } from "../lib/state.svelte";
</script>

<button class="search" onclick={(event) => toggle("launcher", event.currentTarget)}>
  <Icon name="search" size={16} />
  <span>{t("Search apps")}</span>
</button>

<style>
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
    width: 220px;
    height: calc(var(--icon) - 4px);
    margin-inline-start: 10px;
    padding: 0 14px;
    border-radius: 13px;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    color: var(--ink-soft);
    transition: background 0.14s;
  }

  .search:hover {
    background: var(--tile-hover);
  }

  /* the pill has less room to give away */
  :global(.stage:not(.bar)) .search {
    width: 150px;
    margin-inline-start: 0;
  }
</style>
