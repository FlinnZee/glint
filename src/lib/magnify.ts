// Dock magnification.
//
// Slots never change size in the layout. Each one gets two custom properties, a scale
// and a sideways shift, and the stylesheet applies them to the icon inside. The shifts
// are chosen so that the point under the cursor stays where it is while everything
// around it swells: the icon you are aiming at does not slide out from under you.
//
// The swollen row is wider than the resting one. `--breathe` reports how much room it
// needs on each side so the dock can grow to hold it.

export interface MagnifyOptions {
  enabled: boolean;
  /** How far the row may spill past its resting edges, left and right, in px. */
  spill: [number, number];
}

/** How much bigger the icon under the cursor gets. */
const PEAK = 0.4;
/** How many slots away the effect reaches. */
const REACH = 2.2;
/** Fraction of the remaining distance covered each frame when easing in and out. */
const EASE = 0.26;

function bump(distance: number): number {
  if (distance >= REACH) return 0;
  const c = Math.cos((Math.PI * distance) / (2 * REACH));
  return c * c;
}

/** Extra width a fully magnified row needs, for a given slot width. */
export function growth(pitch: number): number {
  let total = 0;
  for (let d = -Math.ceil(REACH); d <= Math.ceil(REACH); d++) total += bump(Math.abs(d));
  return PEAK * pitch * total;
}

export function magnify(node: HTMLElement, initial: MagnifyOptions) {
  let options = initial;
  let pointer: number | null = null;
  let level = 0;
  let frame = 0;

  function slots(): HTMLElement[] {
    return Array.from(node.querySelectorAll<HTMLElement>("[data-slot]"));
  }

  function rest(): void {
    for (const slot of slots()) {
      slot.style.removeProperty("--scale");
      slot.style.removeProperty("--shift");
    }
    node.style.removeProperty("--breathe");
  }

  function step(): void {
    frame = 0;
    const target = pointer !== null && options.enabled ? 1 : 0;
    level += (target - level) * EASE;
    if (Math.abs(target - level) < 0.004) level = target;

    const all = slots();
    if (level === 0 || all.length === 0) {
      rest();
      return;
    }

    // layout boxes do not move while magnified, so these are resting positions
    const first = all[0].getBoundingClientRect();
    const pitch = first.width;
    const origin = first.left;
    const at = pointer ?? origin + (pitch * all.length) / 2;

    const scales = all.map((_, i) => {
      const centre = origin + (i + 0.5) * pitch;
      return 1 + PEAK * level * bump(Math.abs(at - centre) / pitch);
    });

    // lay the swollen slots out left to right
    const lefts: number[] = [];
    let run = 0;
    for (const scale of scales) {
      lefts.push(run);
      run += pitch * scale;
    }

    // slide the whole row so the cursor is over the same spot of the same slot
    const position = Math.min(Math.max((at - origin) / pitch, 0), all.length - 0.0001);
    const under = Math.floor(position);
    const inside = position - under;
    let slide = position * pitch - (lefts[under] + inside * pitch * scales[under]);

    // but never further out than there is room for
    const restWidth = pitch * all.length;
    const [spillLeft, spillRight] = options.spill;
    const overLeft = -slide - spillLeft * level;
    const overRight = slide + run - restWidth - spillRight * level;
    if (overLeft > 0 && overRight > 0) slide += (overLeft - overRight) / 2;
    else if (overLeft > 0) slide += overLeft;
    else if (overRight > 0) slide -= overRight;

    all.forEach((slot, i) => {
      const centre = lefts[i] + (pitch * scales[i]) / 2 + slide;
      slot.style.setProperty("--scale", scales[i].toFixed(4));
      slot.style.setProperty("--shift", `${(centre - (i + 0.5) * pitch).toFixed(2)}px`);
    });
    node.style.setProperty("--breathe", `${((growth(pitch) / 2) * level).toFixed(2)}px`);

    if (level !== target || pointer !== null) frame = requestAnimationFrame(step);
  }

  function wake(): void {
    if (!frame) frame = requestAnimationFrame(step);
  }

  function move(event: PointerEvent): void {
    pointer = event.clientX;
    wake();
  }

  function leave(): void {
    pointer = null;
    wake();
  }

  node.addEventListener("pointermove", move);
  node.addEventListener("pointerleave", leave);
  // the window losing the pointer altogether does not always deliver a leave
  window.addEventListener("blur", leave);
  window.addEventListener("dockleave", leave);

  return {
    update(next: MagnifyOptions) {
      options = next;
      wake();
    },
    destroy() {
      node.removeEventListener("pointermove", move);
      node.removeEventListener("pointerleave", leave);
      window.removeEventListener("blur", leave);
      window.removeEventListener("dockleave", leave);
      cancelAnimationFrame(frame);
    },
  };
}
