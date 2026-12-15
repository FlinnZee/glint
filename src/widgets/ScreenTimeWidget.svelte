<script lang="ts">
  import { onMount } from "svelte";
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import { span } from "../lib/format";
  import Icon from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";

  onMount(() => {
    const load = () => backend.screenTime().then((report) => (dock.screenTime = report));
    void load();
    const timer = setInterval(load, 60_000);
    return () => clearInterval(timer);
  });
</script>

<button
  class="cell"
  class:open={dock.panel === "screentime"}
  aria-label={t("Screen time")}
  onclick={(event) => toggle("screentime", event.currentTarget)}
>
  <Icon name="hourglass" size={17} />
  <span class="time numeric">{span(dock.screenTime?.today ?? 0)}</span>
</button>

<style>
  .time {
    font-size: 12px;
    font-weight: 600;
  }
</style>
