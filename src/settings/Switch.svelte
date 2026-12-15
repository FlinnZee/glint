<script lang="ts">
  let {
    on,
    label,
    disabled = false,
    onchange,
  }: { on: boolean; label: string; disabled?: boolean; onchange: (on: boolean) => void } = $props();
</script>

<button class="switch" class:on role="switch" aria-checked={on} aria-label={label} {disabled} onclick={() => onchange(!on)}>
  <span class="knob"></span>
</button>

<style>
  .switch {
    position: relative;
    display: block;
    width: 44px;
    height: 26px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.14);
    transition: background 0.18s;
  }

  .switch.on {
    background: var(--accent);
  }

  .switch:disabled {
    opacity: 0.35;
  }

  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 20px;
    height: 20px;
    border-radius: 99px;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.4);
    transition: transform 0.2s var(--ease);
  }

  .on .knob {
    transform: translateX(18px);
    background: #17140a;
  }
</style>
