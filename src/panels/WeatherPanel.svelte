<script lang="ts">
  import { backend } from "../lib/backend";
  import { weekday } from "../lib/format";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { closeAll, dock } from "../lib/state.svelte";
  import { sky } from "../lib/weather";
  import Panel from "./Panel.svelte";

  const now = $derived(dock.forecast);
  const outlook = $derived(now ? sky(now.code, now.day) : null);

  function settings(): void {
    closeAll();
    void backend.openSettings();
  }
</script>

<Panel width={332} anchor={dock.anchor} label={t("Weather")}>
  {#if now && outlook}
    <header>
      <div class="big">
        <Icon name={outlook.icon} size={44} />
        <span class="degrees numeric">{now.temperature}°</span>
      </div>
      <div class="where">
        <strong class="clip">{now.place}</strong>
        <span>{t(outlook.label)}</span>
      </div>
    </header>

    <div class="facts">
      <div class="tile">
        <span class="label">{t("Feels like")}</span>
        <span class="numeric">{now.feels}°</span>
      </div>
      <div class="tile">
        <span class="label">{t("Wind")}</span>
        <span class="numeric">{now.wind} {now.fahrenheit ? "mph" : "km/h"}</span>
      </div>
      <div class="tile">
        <span class="label">{t("Humidity")}</span>
        <span class="numeric">{now.humidity}%</span>
      </div>
    </div>

    <ul class="days">
      {#each now.days as day, i (day.date)}
        <li>
          <span class="name">{i === 0 ? t("Today") : weekday(day.date)}</span>
          <Icon name={sky(day.code).icon} size={20} />
          <span class="high numeric">{day.high}°</span>
          <span class="low numeric">{day.low}°</span>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="empty">
      <Icon name="partly" size={36} />
      {#if dock.settings.weatherPlace}
        <p>{t("No answer from the weather service. Glint will try again.")}</p>
      {:else}
        <p>{t("Pick a place in settings and the weather shows up here.")}</p>
        <button class="tile" onclick={settings}>{t("Open settings")}</button>
      {/if}
    </div>
  {/if}
</Panel>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 4px 6px 14px;
  }

  .big {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .degrees {
    font: 300 46px/1 var(--display);
  }

  .where {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    min-width: 0;
    color: var(--ink-soft);
  }

  .where strong {
    max-width: 150px;
    font-size: 15px;
    color: var(--ink);
  }

  .facts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }

  .facts .tile {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px 12px;
    border-radius: 14px;
    font-weight: 600;
  }

  .days {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 4px;
    margin: 14px 0 0;
    padding: 12px 0 2px;
    list-style: none;
    border-top: 1px solid var(--rim-soft);
  }

  .days li {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .name {
    font-size: 11px;
    color: var(--ink-soft);
  }

  .high {
    font-weight: 600;
  }

  .low {
    margin-top: -4px;
    font-size: 12px;
    color: var(--ink-faint);
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 22px 16px;
    text-align: center;
    color: var(--ink-soft);
  }

  .empty p {
    margin: 0;
  }

  .empty button {
    padding: 8px 16px;
    border-radius: 12px;
    color: var(--ink);
  }
</style>
