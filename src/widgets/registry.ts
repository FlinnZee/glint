import type { IconName } from "../lib/Icon.svelte";
import type { WidgetId } from "../lib/types";

export interface WidgetInfo {
  id: WidgetId;
  name: string;
  hint: string;
  icon: IconName;
}

// The order here is the order of the list in settings, and where a widget lands when
// it is switched on for the first time.
export const widgets: WidgetInfo[] = [
  { id: "search", name: "Search", hint: "A search field that opens the launcher.", icon: "search" },
  { id: "media", name: "Now playing", hint: "The current track, while something plays.", icon: "note" },
  { id: "stats", name: "System load", hint: "Processor and memory use.", icon: "pulse" },
  { id: "weather", name: "Weather", hint: "Temperature now and the next days. Uses the internet.", icon: "partly" },
  { id: "clipboard", name: "Clipboard", hint: "The last things you copied. Kept in memory only.", icon: "clipboard" },
  { id: "drives", name: "USB drives", hint: "Shows up when a drive is plugged in, with safe removal.", icon: "usb" },
  { id: "screentime", name: "Screen time", hint: "How long each app was in front today.", icon: "hourglass" },
  { id: "tray", name: "Background apps", hint: "The icons programs keep in the corner of the taskbar.", icon: "up" },
  { id: "status", name: "Control center", hint: "Network, sound and battery.", icon: "sliders" },
  { id: "clock", name: "Clock", hint: "Time, date and the calendar.", icon: "clock" },
];

/** Where `id` goes in `list` so that the result follows the order above. */
export function insertAt(list: WidgetId[], id: WidgetId): number {
  const rank = (entry: WidgetId) => widgets.findIndex((widget) => widget.id === entry);
  const at = list.findIndex((entry) => rank(entry) > rank(id));
  return at < 0 ? list.length : at;
}
