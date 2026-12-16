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
