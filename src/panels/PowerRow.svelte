<script lang="ts">
  import { backend } from "../lib/backend";
  import { t } from "../lib/i18n";
  import Icon, { type IconName } from "../lib/Icon.svelte";
  import { closeAll } from "../lib/state.svelte";

  type Action = "lock" | "sleep" | "restart" | "shutdown";

  const actions: { id: Action; label: string; icon: IconName; confirm: boolean }[] = [
    { id: "lock", label: "Lock", icon: "lock", confirm: false },
    { id: "sleep", label: "Sleep", icon: "moon", confirm: false },
    { id: "restart", label: "Restart", icon: "restart", confirm: true },
    { id: "shutdown", label: "Shut down", icon: "power", confirm: true },
  ];

  // Restart and shut down take two clicks. The first one arms the button for a few
  // seconds, so a stray click costs nothing.
  let armed = $state<Action | null>(null);
  let disarm = 0;

  function press(action: (typeof actions)[number]): void {
    clearTimeout(disarm);
    if (action.confirm && armed !== action.id) {
      armed = action.id;
      disarm = window.setTimeout(() => (armed = null), 3500);
      return;
    }
    armed = null;
    closeAll();
    void backend.power(action.id);
  }
</script>

<div class="row">
  {#each actions as action (action.id)}
    <button class="tile" class:armed={armed === action.id} onclick={() => press(action)}>
      <Icon name={action.icon} size={17} />
      <span>{armed === action.id ? t("Sure?") : t(action.label)}</span>
    </button>
  {/each}
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 10px 4px 8px;
    border-radius: 14px;
    font-size: 11.5px;
    color: var(--ink-soft);
  }

  button :global(svg) {
    color: var(--ink);
  }

  button.armed {
    background: color-mix(in srgb, var(--danger) 82%, transparent);
    border-color: transparent;
    color: #fff;
  }
</style>
