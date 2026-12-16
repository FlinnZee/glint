<script lang="ts">
  import Icon, { type IconName } from "../lib/Icon.svelte";

  let {
    value,
    icon,
    label,
    onchange,
    onicon,
  }: {
    value: number;
    icon: IconName;
    label: string;
    onchange: (value: number) => void;
    /** Click on the icon, for things like mute. Leave out for a plain slider. */
    onicon?: () => void;
  } = $props();

  let track: HTMLElement;
  let dragging = $state(false);
  // What the thumb shows. While dragging it leads; otherwise it follows the real value,
  // which may also be changed from the keyboard's volume keys.
  let shown = $state(0);
  let pending = 0;
  let frame = 0;

  $effect(() => {
    if (!dragging) shown = value;
  });

  function set(next: number): void {
    shown = Math.round(Math.min(100, Math.max(0, next)));
    pending = shown;
    // pointer events arrive faster than the display refreshes, one update a frame is plenty
    if (!frame) {
      frame = requestAnimationFrame(() => {
        frame = 0;
        onchange(pending);
      });
    }
  }

  function at(event: PointerEvent): number {
    const box = track.getBoundingClientRect();
    return ((event.clientX - box.left) / box.width) * 100;
  }

  function down(event: PointerEvent): void {
    if (event.button !== 0) return;
    dragging = true;
    track.setPointerCapture(event.pointerId);
    set(at(event));
  }

  function move(event: PointerEvent): void {
    if (dragging) set(at(event));
  }

  function up(): void {
    dragging = false;
  }

  function key(event: KeyboardEvent): void {
    const step = event.shiftKey ? 10 : 2;
    if (event.key === "ArrowRight" || event.key === "ArrowUp") set(shown + step);
    else if (event.key === "ArrowLeft" || event.key === "ArrowDown") set(shown - step);
    else return;
    event.preventDefault();
  }

  function wheel(event: WheelEvent): void {
    event.preventDefault();
    set(shown + (event.deltaY < 0 ? 2 : -2));
  }
</script>

<div
  class="slider"
  class:dragging
  bind:this={track}
  role="slider"
  tabindex="0"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={shown}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onkeydown={key}
  onwheel={wheel}
>
  <div class="fill" style:width="{shown}%"></div>
  {#if onicon}
    <button class="glyph" class:covered={shown > 9} aria-label="Toggle {label}" onpointerdown={(e) => e.stopPropagation()} onclick={onicon}>
      <Icon name={icon} size={18} />
    </button>
  {:else}
    <span class="glyph" class:covered={shown > 9}><Icon name={icon} size={18} /></span>
  {/if}
  <span class="value numeric" class:covered={shown > 92}>{shown}</span>
</div>

<style>
  .slider {
    position: relative;
    /* fills from the left in every language, like the volume keys on a keyboard */
    direction: ltr;
    height: 44px;
    border-radius: 15px;
    overflow: hidden;
    background: var(--tile);
    border: 1px solid var(--rim-soft);
    touch-action: none;
  }

  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    min-width: 0;
    background: var(--lit);
    border-radius: 0 4px 4px 0;
    transition: width 0.12s var(--ease);
  }

  .dragging .fill {
    transition: none;
  }

  .glyph,
  .value {
    position: absolute;
    top: 50%;
    translate: 0 -50%;
    color: var(--ink);
    transition: color 0.12s;
  }

  .glyph {
    left: 6px;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 10px;
  }

  button.glyph:hover {
    background: rgba(128, 128, 128, 0.25);
  }

  .value {
    right: 14px;
    font-size: 12px;
    font-weight: 600;
    pointer-events: none;
  }

  .covered {
    color: var(--lit-ink);
  }
</style>
