<script lang="ts">
  import { onMount } from "svelte";
  import AppIcon from "../lib/AppIcon.svelte";
  import { backend } from "../lib/backend";
  import { span, weekday } from "../lib/format";
  import { t } from "../lib/i18n";
  import { dock } from "../lib/state.svelte";
  import Panel from "./Panel.svelte";

  onMount(() => {
    void backend.screenTime().then((report) => (dock.screenTime = report));
  });

  const report = $derived(dock.screenTime);
  const longest = $derived(Math.max(1, ...(report?.apps ?? []).map((app) => app.seconds)));
  const busiest = $derived(Math.max(1, ...(report?.week ?? []).map((day) => day.seconds)));

  async function reset(): Promise<void> {
    dock.screenTime = await backend.resetScreenTime();
  }
</script>

<Panel width={348} anchor={dock.anchor} label={t("Screen time")}>
  <header>
    <div>
      <span class="label">{t("Today")}</span>
      <div class="total numeric">{span(report?.today ?? 0)}</div>
    </div>
    {#if report && report.week.length > 1}
      <div class="week" aria-hidden="true">
        {#each report.week as day, i (day.date)}
          <div class="day" class:now={i === report.week.length - 1} title={span(day.seconds)}>
            <span class="column"><span style:height="{Math.max(6, (day.seconds / busiest) * 100)}%"></span></span>
            <span class="name">{weekday(day.date).slice(0, 2)}</span>
          </div>
        {/each}
      </div>
    {/if}
  </header>

  {#if report && report.apps.length > 0}
    <ul>
      {#each report.apps as app (app.key)}
        <li>
          <span class="art"><AppIcon source={app.icon} name={app.name} /></span>
          <div class="about">
            <div class="line">
              <span class="clip">{app.name}</span>
              <span class="time numeric">{span(app.seconds)}</span>
            </div>
            <span class="meter"><span style:width="{(app.seconds / longest) * 100}%"></span></span>
          </div>
        </li>
      {/each}
    </ul>
    <button class="reset" onclick={reset}>{t("Forget everything")}</button>
  {:else}
    <p class="empty">{t("Apps show up here once they have been in front for a minute.")}</p>
  {/if}
</Panel>

<style>
  header {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px;
    padding: 2px 6px 14px;
  }

  .total {
    margin-top: 2px;
    font: 600 26px/1.1 var(--display);
  }

  .week {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    height: 54px;
  }

  .day {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    height: 100%;
  }

  .column {
    display: flex;
    align-items: flex-end;
    flex: 1;
    width: 9px;
  }

  .column span {
    width: 100%;
    border-radius: 3px;
    background: var(--tile-press);
  }

  .now .column span {
    background: var(--accent);
  }

  .name {
    font-size: 9px;
    color: var(--ink-faint);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 12px 6px 4px;
    list-style: none;
    border-top: 1px solid var(--rim-soft);
  }

  li {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .art {
    flex: none;
    width: 28px;
    height: 28px;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 5px;
    flex: 1;
    min-width: 0;
  }

  .line {
    display: flex;
    justify-content: space-between;
    gap: 10px;
  }

  .time {
    flex: none;
    color: var(--ink-soft);
  }

  .meter {
    height: 4px;
    border-radius: 99px;
    background: var(--tile);
    overflow: hidden;
  }

  .meter span {
    display: block;
    height: 100%;
    border-radius: 99px;
    background: var(--accent);
  }

  .reset {
    display: block;
    margin: 10px auto 0;
    padding: 5px 12px;
    border-radius: 8px;
    font-size: 12px;
    color: var(--ink-faint);
  }

  .reset:hover {
    background: var(--tile-hover);
    color: var(--ink);
  }

  .empty {
    margin: 0;
    padding: 16px 12px 20px;
    border-top: 1px solid var(--rim-soft);
    text-align: center;
    color: var(--ink-soft);
  }
</style>
