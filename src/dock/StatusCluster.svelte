<script lang="ts">
  import { t } from "../lib/i18n";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { dock, toggle } from "../lib/state.svelte";

  const pulse = $derived(dock.pulse);

  const network = $derived.by((): IconName => {
    if (pulse.network.kind === "none" || !pulse.network.online) return "offline";
    return pulse.network.kind === "wifi" ? "wifi" : "wired";
  });

  const sound = $derived.by((): IconName => {
    if (pulse.muted || pulse.volume === 0) return "mute";
    return (pulse.volume ?? 0) < 40 ? "volume-low" : "volume";
  });
</script>

<button
  class="status"
  class:open={dock.panel === "control"}
  aria-label={t("Control center")}
  onclick={(event) => toggle("control", event.currentTarget)}
>
  <Icon name={network} />
  {#if pulse.volume !== null}
    <Icon name={sound} />
  {/if}
  {#if pulse.battery}
    <span class="battery numeric" class:low={pulse.battery.percent <= 20 && !pulse.battery.charging}>
      <Icon name={pulse.battery.charging ? "bolt" : "battery"} size={16} />
      {pulse.battery.percent}%
    </span>
  {/if}
</button>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: none;
    height: calc(var(--icon) - 4px);
    padding: 0 12px;
    border-radius: 13px;
    transition:
      background 0.14s,
      color 0.14s;
  }

  .status:hover {
    background: var(--tile-hover);
  }

  .status.open {
    background: var(--lit);
    color: var(--lit-ink);
  }

  .battery {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    font-weight: 600;
  }

  .battery.low {
    color: var(--danger);
  }
</style>
