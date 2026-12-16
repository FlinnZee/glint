// Extras for the browser preview (`npm run dev` without the desktop shell).
//
// The real dock has the desktop behind it and gets its blur from the compositor. A
// browser tab has neither, so the stylesheet paints a stand-in wallpaper and blurs it
// with CSS whenever `data-preview` is set. The address can also ask for a layout and
// an open panel, which is how the pictures in the README are taken:
//
//   http://localhost:1420/?layout=bar&panel=control
//   http://localhost:1420/?widgets=weather,clipboard,status,clock&panel=weather
//   http://localhost:1420/?language=ar&panel=launcher
//   http://localhost:1420/?glass=liquid&panel=control

import type { Settings, WidgetId } from "./types";

// not imported from backend.ts, which pulls in the stand-in backend, which needs this file
const native = "__TAURI_INTERNALS__" in window;
const query = new URLSearchParams(location.search);

const triggers: Record<string, string> = {
  launcher: "Apps",
  control: "Control center",
  calendar: "Calendar",
  weather: "Weather",
  clipboard: "Clipboard",
  drives: "USB drives",
  screentime: "Screen time",
  tray: "Background apps",
};

export function markPreview(): void {
  if (!native) document.documentElement.dataset.preview = "";
}

/** Settings the address asks for, on top of the stand-in defaults. */
export function requestedSettings(): Partial<Settings> {
  const wanted: Partial<Settings> = {};
  const layout = query.get("layout");
  if (layout === "bar" || layout === "pill") wanted.layout = layout;
  const glass = query.get("glass");
  if (glass === "blur" || glass === "liquid" || glass === "solid") wanted.glass = glass;
  const accent = query.get("accent");
  if (accent && /^[0-9a-f]{6}$/i.test(accent)) wanted.accent = `#${accent}`;
  const language = query.get("language");
  if (language && /^[a-z]{2,3}$/.test(language)) wanted.language = language;
  const widgets = query.get("widgets");
  if (widgets) {
    const list = widgets.split(",") as WidgetId[];
    wanted.pillWidgets = list;
    wanted.barWidgets = list;
  }
  return wanted;
}

/**
 * Call once the dock is on screen. The buttons are found by their label, so the caller
 * hands in the translator; importing it here would close a circle through the backend.
 */
export function openRequestedPanel(translate: (text: string) => string): void {
  if (native) return;
  const label = triggers[query.get("panel") ?? ""];
  if (label) document.querySelector<HTMLElement>(`.dock [aria-label="${translate(label)}"]`)?.click();
}

type Stop = [at: number, colour: string];

// The wallpaper of app.css once more, as numbers: radii and centre as fractions of the
// page, bottom layer first. Liquid glass needs the pixels behind it and CSS does not
// hand those over, so the preview paints the same picture a second time. Change one,
// change the other. A stop that fades out keeps its colour, the way CSS fades.
const sky: Stop[] = [
  [0, "#0a0d2a"],
  [0.46, "#1a1748"],
  [1, "#46225e"],
];
const glows: { rx: number; ry: number; cx: number; cy: number; stops: Stop[] }[] = [
  { rx: 0.9, ry: 0.8, cx: 0.4, cy: -0.2, stops: [[0, "#2c3f9c"], [0.72, "rgba(44, 63, 156, 0)"]] },
  { rx: 0.44, ry: 0.4, cx: 0.62, cy: 0.34, stops: [[0, "rgba(120, 104, 255, 0.5)"], [0.7, "rgba(120, 104, 255, 0)"]] },
  {
    rx: 0.6,
    ry: 0.64,
    cx: 0.08,
    cy: 1.04,
    stops: [[0, "#ff5f7e"], [0.36, "rgba(186, 72, 150, 0.55)"], [0.68, "rgba(186, 72, 150, 0)"]],
  },
  {
    rx: 0.52,
    ry: 0.7,
    cx: 0.8,
    cy: 1.12,
    stops: [[0, "#ffbe6b"], [0.3, "rgba(255, 138, 84, 0.72)"], [0.64, "rgba(255, 138, 84, 0)"]],
  },
];

/**
 * What the backend's `lens_frame` would send if the painted wallpaper were the screen:
 * the whole page at half size. See shell/lens.rs for the layout.
 */
export function wallpaperFrame(after: number): ArrayBuffer {
  const shrink = 2;
  const scale = window.devicePixelRatio || 1;
  const width = Math.max(Math.round((window.innerWidth * scale) / shrink), 1);
  const height = Math.max(Math.round((window.innerHeight * scale) / shrink), 1);
  // a new number whenever the tab changes size, and never zero
  const serial = width * 8192 + height;
  if (serial === after) return new Uint32Array([serial]).buffer;

  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext("2d")!;
  const fill = (gradient: CanvasGradient, stops: Stop[]) => {
    for (const [at, colour] of stops) gradient.addColorStop(at, colour);
    pen.fillStyle = gradient;
  };
  fill(pen.createLinearGradient(0, 0, 0, height), sky);
  pen.fillRect(0, 0, width, height);
  for (const glow of glows) {
    pen.save();
    pen.translate(glow.cx * width, glow.cy * height);
    pen.scale(glow.rx * width, glow.ry * height);
    fill(pen.createRadialGradient(0, 0, 0, 0, 0, 1), glow.stops);
    pen.fillRect(-10, -10, 20, 20);
    pen.restore();
  }

  const pixels = pen.getImageData(0, 0, width, height).data;
  const frame = new ArrayBuffer(24 + pixels.length);
  new Int32Array(frame, 0, 6).set([serial, 0, 0, width, height, shrink]);
  const out = new Uint8Array(frame, 24);
  // the screen arrives blue first
  for (let i = 0; i < pixels.length; i += 4) {
    out[i] = pixels[i + 2];
    out[i + 1] = pixels[i + 1];
    out[i + 2] = pixels[i];
    out[i + 3] = 255;
  }
  return frame;
}
