// Tells the backend what the dock window looks like from the outside.
//
// Two lists go across: the glass surfaces (`data-glass`), which become the region the
// compositor blurs, and the areas that take the mouse (`data-hot`). Everything else in
// the window is treated as if it was not there.
//
// Two smaller lists ride along: where each app's icon is (`data-spot`), for windows
// flying into it, and the holes in a preview card (`data-shot`) that the compositor
// fills with a live picture of a window.
//
// Rather than hooking every animation, any change in the document starts a short burst
// of per-frame measuring. Identical measurements are not sent twice, so a burst over a
// still layout costs a handful of getBoundingClientRect calls and nothing else.

import { backend } from "./backend";

const BURST = 520;

let until = 0;
let frame = 0;
let fallback = 0;
let sent = "";
let sentSpots = "";
let sentShots = "";
let announced = false;

function round(value: number): number {
  return Math.round(value * 100) / 100;
}

function measure(): { glass: number[][]; hot: number[][] } {
  const glass: number[][] = [];
  for (const el of document.querySelectorAll<HTMLElement>("[data-glass]")) {
    const box = el.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) continue;
    const radius = parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0;
    glass.push([round(box.left), round(box.top), round(box.width), round(box.height), radius]);
  }
  const hot: number[][] = [];
  for (const el of document.querySelectorAll<HTMLElement>("[data-hot]")) {
    const box = el.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) continue;
    hot.push([round(box.left), round(box.top), round(box.width), round(box.height)]);
  }
  return { glass, hot };
}

function boxes(attribute: string): [string, number, number, number, number][] {
  const found: [string, number, number, number, number][] = [];
  for (const el of document.querySelectorAll<HTMLElement>(`[${attribute}]`)) {
    const box = el.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) continue;
    found.push([el.getAttribute(attribute) ?? "", round(box.left), round(box.top), round(box.width), round(box.height)]);
  }
  return found;
}

function sendExtras(): void {
  const spots = boxes("data-spot");
  const spotsKey = JSON.stringify(spots);
  if (spotsKey !== sentSpots) {
    sentSpots = spotsKey;
    void backend.setIconSpots(spots);
  }

  const shots = boxes("data-shot");
  const shotsKey = JSON.stringify(shots);
  if (shotsKey !== sentShots) {
    sentShots = shotsKey;
    void backend.showPreviews(shots.map(([id, x, y, width, height]) => ({ id, x, y, width, height })));
  }
}

function send(): void {
  sendExtras();
  const { glass, hot } = measure();
  const key = JSON.stringify([glass, hot]);
  if (key === sent) return;
  sent = key;
  void backend
    .setShape(glass, hot)
    .then(() => {
      if (!announced && glass.length > 0) {
        announced = true;
        return backend.dockReady();
      }
    })
    .catch(() => {
      // try again on the next frame that measures
      sent = "";
    });
}

function tick(): void {
  cancelAnimationFrame(frame);
  clearTimeout(fallback);
  frame = fallback = 0;
  send();
  if (performance.now() < until) queue();
}

// A window that is not on screen gets no animation frames, and the dock is kept hidden
// until its first shape has arrived. The timer breaks that knot; once the window is
// visible the frame always comes first.
function queue(): void {
  frame = requestAnimationFrame(tick);
  fallback = window.setTimeout(tick, 120);
}

/** Measure every frame for a little while. Call whenever something might be moving. */
export function follow(duration = BURST): void {
  until = Math.max(until, performance.now() + duration);
  if (!frame) queue();
}

export function watchShape(): void {
  const observer = new MutationObserver(() => follow());
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["class", "style", "data-glass", "data-hot"],
  });
  window.addEventListener("resize", () => follow());
  // transitions started by :hover never touch the DOM, so nothing above sees them
  document.addEventListener("transitionrun", () => follow());
  document.addEventListener("animationstart", () => follow());
  // and a slow heartbeat for anything that still got missed
  setInterval(() => follow(60), 1000);
  follow();
}
