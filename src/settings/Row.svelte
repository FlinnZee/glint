<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, hint = "", children }: { title: string; hint?: string; children: Snippet } = $props();
</script>

<div class="row">
  <div class="text">
    <div class="title">{title}</div>
    {#if hint}
      <div class="hint">{hint}</div>
    {/if}
  </div>
  <div class="control">
    {@render children()}
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    min-height: 62px;
    padding: 10px 0;
    border-bottom: 1px solid var(--rim-soft);
  }

  .row:last-child {
    border-bottom: 0;
  }

  .text {
    min-width: 0;
  }

  .title {
    font-size: 13.5px;
  }

  .hint {
    margin-top: 2px;
    font-size: 12px;
    color: var(--ink-faint);
  }

  .control {
    flex: none;
  }
</style>
