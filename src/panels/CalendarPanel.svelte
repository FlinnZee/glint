<script lang="ts">
  import { backend } from "../lib/backend";
  import { clock, firstWeekday, longDate, monthTitle, weekdayNames } from "../lib/format";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { closeAll, dock } from "../lib/state.svelte";
  import Panel from "./Panel.svelte";

  const first = firstWeekday();
  const weekdays = weekdayNames(first);

  // which month is on screen, as its first day
  let month = $state(new Date(dock.now.getFullYear(), dock.now.getMonth(), 1));

  const today = $derived(dock.now.toDateString());
  const time = $derived(clock(dock.now, dock.settings.clock24h, false));
  const seconds = $derived(String(dock.now.getSeconds()).padStart(2, "0"));

  // always six rows, so the panel does not change height from month to month
  const days = $derived.by(() => {
    const lead = (month.getDay() - first + 7) % 7;
    return Array.from({ length: 42 }, (_, i) => {
      const date = new Date(month.getFullYear(), month.getMonth(), i - lead + 1);
      return {
        date,
        number: date.getDate(),
        outside: date.getMonth() !== month.getMonth(),
        today: date.toDateString() === today,
        weekend: date.getDay() === 0 || date.getDay() === 6,
      };
    });
  });

  const onThisMonth = $derived(
    month.getFullYear() === dock.now.getFullYear() && month.getMonth() === dock.now.getMonth(),
  );

  function step(by: number): void {
    month = new Date(month.getFullYear(), month.getMonth() + by, 1);
  }

  function back(): void {
    month = new Date(dock.now.getFullYear(), dock.now.getMonth(), 1);
  }

  function wheel(event: WheelEvent): void {
    event.preventDefault();
    step(event.deltaY > 0 ? 1 : -1);
  }

  function dateSettings(): void {
    closeAll();
    void backend.openPage("datetime");
  }
</script>

<Panel width={332} anchor={dock.anchor} label={t("Calendar")}>
  <header>
    <div class="time numeric">{time}<span class="seconds">{seconds}</span></div>
    <div class="today">{longDate(dock.now)}</div>
  </header>

  <div class="bar">
    <button class="month" disabled={onThisMonth} title={onThisMonth ? "" : t("Back to this month")} onclick={back}>
      {monthTitle(month)}
    </button>
    <button class="nav" aria-label={t("Previous month")} onclick={() => step(-1)}><Icon name="left" size={16} /></button>
    <button class="nav" aria-label={t("Next month")} onclick={() => step(1)}><Icon name="right" size={16} /></button>
  </div>

  <div class="month-grid" onwheel={wheel}>
    {#each weekdays as name (name)}
      <span class="weekday">{name}</span>
    {/each}
    {#each days as day (day.date.getTime())}
      <span class="day numeric" class:outside={day.outside} class:today={day.today} class:weekend={day.weekend}>
        {day.number}
      </span>
    {/each}
  </div>

  <button class="link" onclick={dateSettings}>{t("Date and time settings")}</button>
</Panel>

<style>
  header {
    padding: 4px 6px 14px;
    border-bottom: 1px solid var(--rim-soft);
  }

  .time {
    font: 300 42px/1 var(--display);
    letter-spacing: -0.01em;
  }

  .seconds {
    margin-inline-start: 6px;
    font-size: 17px;
    font-weight: 400;
    color: var(--ink-faint);
  }

  .today {
    margin-top: 6px;
    color: var(--ink-soft);
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 12px 0 8px 6px;
  }

  .month {
    margin-inline-end: auto;
    padding: 3px 8px;
    margin-inline-start: -8px;
    border-radius: 8px;
    font: 600 15px var(--display);
  }

  .month:not(:disabled):hover {
    background: var(--tile-hover);
  }

  :global([dir="rtl"]) .nav :global(svg) {
    transform: scaleX(-1);
  }

  .nav {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 10px;
    color: var(--ink-soft);
  }

  .nav:hover {
    background: var(--tile-hover);
    color: var(--ink);
  }

  .month-grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    row-gap: 2px;
    justify-items: center;
  }

  .weekday {
    padding: 4px 0 8px;
    font-size: 10.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-faint);
  }

  .day {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 12px;
    font-size: 13px;
  }

  .day.weekend {
    color: var(--ink-soft);
  }

  .day.outside {
    color: var(--ink-faint);
    opacity: 0.6;
  }

  .day.today {
    background: var(--lit);
    color: var(--lit-ink);
    font-weight: 700;
    opacity: 1;
  }

  .link {
    display: block;
    width: 100%;
    margin-top: 10px;
    padding: 9px;
    border-radius: 12px;
    font-size: 12px;
    color: var(--ink-soft);
    background: var(--tile);
  }

  .link:hover {
    background: var(--tile-hover);
    color: var(--ink);
  }
</style>
