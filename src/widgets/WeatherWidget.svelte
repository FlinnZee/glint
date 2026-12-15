<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "../lib/i18n";
  import Icon from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";
  import { loadForecast, sky } from "../lib/weather";

  const REFRESH = 20 * 60 * 1000;

  // Settings arrive as a fresh object on every change. Following a plain string keeps
  // the forecast from being fetched again each time some unrelated switch is flipped.
  const wanted = $derived.by(() => {
    const place = dock.settings.weatherPlace;
    return place ? `${place.latitude},${place.longitude},${dock.settings.fahrenheit}` : "";
  });

  $effect(() => {
    if (!wanted) {
      dock.forecast = null;
      return;
    }
    const place = untrack(() => dock.settings.weatherPlace);
    const fahrenheit = untrack(() => dock.settings.fahrenheit);
    if (!place) return;

    let current = true;
    const load = () =>
      loadForecast(place, fahrenheit)
        .then((forecast) => {
          if (current) dock.forecast = forecast;
        })
        .catch(() => {
          // offline: keep showing the last one we got
        });
    void load();
    const timer = setInterval(load, REFRESH);
    return () => {
      current = false;
      clearInterval(timer);
    };
  });

  const now = $derived(dock.forecast);
</script>

<button
  class="cell"
  class:open={dock.panel === "weather"}
  aria-label={t("Weather")}
  onclick={(event) => toggle("weather", event.currentTarget)}
>
  {#if now}
    <Icon name={sky(now.code, now.day).icon} />
    <span class="degrees numeric">{now.temperature}°</span>
  {:else}
    <Icon name="partly" />
    {#if !wanted}
      <span class="hint">{t("Set a place")}</span>
    {/if}
  {/if}
</button>

<style>
  .degrees {
    font: 600 14px var(--display);
  }

  .hint {
    font-size: 12px;
    opacity: 0.7;
  }
</style>
