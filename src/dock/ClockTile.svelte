<script lang="ts">
  import { clock, shortDate } from "../lib/format";
  import { t } from "../lib/i18n";
  import { dock, toggle } from "../lib/state.svelte";

  const time = $derived(clock(dock.now, dock.settings.clock24h, dock.settings.showSeconds));
  const date = $derived(shortDate(dock.now));
</script>

<button
  class="clock"
  class:open={dock.panel === "calendar"}
  aria-label={t("Calendar")}
  onclick={(event) => toggle("calendar", event.currentTarget)}
>
  <span class="time numeric">{time}</span>
  <span class="date">{date}</span>
</button>

<style>
  .clock {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: center;
    flex: none;
    height: calc(var(--icon) - 4px);
    padding: 0 12px;
    border-radius: 13px;
    line-height: 1.15;
    transition:
      background 0.14s,
      color 0.14s;
  }

  .clock:hover {
    background: var(--tile-hover);
  }

  .clock.open {
    background: var(--lit);
    color: var(--lit-ink);
  }

  .time {
    font: 600 15px var(--display);
    letter-spacing: 0.01em;
  }

  .date {
    font-size: 11px;
    opacity: 0.66;
  }
</style>
