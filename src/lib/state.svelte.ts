import { backend, on } from "./backend";
import type { ClipItem, DockApp, Drive, MenuTarget, PanelName, Pulse, ScreenTime, Settings, UpdateStatus, WidgetId } from "./types";
import type { Forecast } from "./weather";

const defaults: Settings = {
  layout: "pill",
  iconSize: 44,
  magnify: true,
  glass: "blur",
  tint: 0.55,
  accent: "#ffc857",
  replaceTaskbar: true,
  reserveSpace: true,
  autoHide: false,
  hideOnFullscreen: true,
  clock24h: true,
  showSeconds: false,
  autostart: false,
  pillWidgets: ["media", "tray", "status", "clock"],
  barWidgets: ["search", "media", "stats", "tray", "status", "clock"],
  weatherPlace: null,
  fahrenheit: false,
  winKey: true,
  previews: true,
  allMonitors: false,
  checkUpdates: true,
  minimizeAnimation: false,
  startImage: null,
  language: "system",
  pins: [],
  seeded: false,
};

const quiet: Pulse = {
  cpu: 0,
  memory: 0,
  uptime: 0,
  battery: null,
  volume: null,
  muted: false,
  brightness: null,
  network: { kind: "none", name: "", bars: 0, online: false },
  bluetooth: null,
  media: null,
};

export const dock = $state({
  settings: defaults,
  apps: [] as DockApp[],
  pulse: quiet,
  cover: null as string | null,
  now: new Date(),
  /** Which panel is open above the dock, and the x it should be centred on. */
  panel: null as PanelName | null,
  anchor: 0,
  menu: null as MenuTarget | null,
  /** Slid out of view by auto-hide. */
  tucked: false,
  /** False where the system cannot blur behind the dock; the glass is drawn solid then. */
  blur: true,
  /** Whether liquid glass can be offered, and whether its picture of the screen is arriving. */
  liquid: false,
  lens: false,
  update: { state: "idle" } as UpdateStatus,

  /** The app whose windows are previewed above its icon. */
  preview: null as { key: string; x: number } | null,

  clips: [] as ClipItem[],
  drives: [] as Drive[],
  screenTime: null as ScreenTime | null,
  forecast: null as Forecast | null,
});

/** The widgets on the dock right now, in order. */
export function shownWidgets(): WidgetId[] {
  return dock.settings.layout === "bar" ? dock.settings.barWidgets : dock.settings.pillWidgets;
}

export function shows(widget: WidgetId): boolean {
  return shownWidgets().includes(widget);
}

let coverOf = "";

async function refreshCover(art: string | undefined): Promise<void> {
  const wanted = art ?? "";
  if (wanted === coverOf) return;
  coverOf = wanted;
  dock.cover = wanted ? await backend.mediaCover() : null;
}

function takePulse(pulse: Pulse): void {
  dock.pulse = pulse;
  void refreshCover(pulse.media?.art);
}

/** Loads everything once and then follows the backend's events. */
export async function connect(): Promise<void> {
  on<Settings>("settings", (settings) => (dock.settings = settings));
  on<DockApp[]>("apps", (apps) => (dock.apps = apps));
  on<Pulse>("pulse", takePulse);
  on<ClipItem[]>("clipboard", (clips) => (dock.clips = clips));
  on<Drive[]>("drives", (drives) => (dock.drives = drives));
  on<UpdateStatus>("update", (update) => (dock.update = update));

  const [settings, apps, pulse, about] = await Promise.all([
    backend.settings(),
    backend.apps(),
    backend.pulse(),
    backend.about(),
  ]);
  dock.blur = about.blur;
  dock.liquid = about.liquid;
  dock.settings = settings;
  dock.apps = apps;
  takePulse(pulse);
  void backend.clipboardItems().then((clips) => (dock.clips = clips));
  void backend.drives().then((drives) => (dock.drives = drives));
  void backend.updateStatus().then((update) => (dock.update = update));

  setInterval(() => (dock.now = new Date()), 1000);
}

export function centreOf(element: Element): number {
  const box = element.getBoundingClientRect();
  return box.left + box.width / 2;
}

let previewClose: ReturnType<typeof setTimeout> | undefined;

export function showPreview(key: string, x: number): void {
  clearTimeout(previewClose);
  if (dock.panel === null && dock.menu === null) dock.preview = { key, x };
}

/** The pointer is on the icon or on the preview: stay. */
export function holdPreview(): void {
  clearTimeout(previewClose);
}

/** The pointer left. A short grace period lets it cross from the icon to the preview. */
export function leavePreview(): void {
  clearTimeout(previewClose);
  previewClose = setTimeout(() => (dock.preview = null), 240);
}

export function hidePreview(): void {
  clearTimeout(previewClose);
  dock.preview = null;
}

export function toggle(panel: PanelName, trigger: Element): void {
  hidePreview();
  dock.menu = null;
  if (dock.panel === panel) {
    dock.panel = null;
    return;
  }
  dock.anchor = centreOf(trigger);
  dock.panel = panel;
  // typing in the launcher needs real keyboard focus, and losing focus is how we
  // learn that the user clicked somewhere else
  void backend.focusDock();
}

export function openMenu(menu: MenuTarget): void {
  hidePreview();
  dock.panel = null;
  dock.menu = menu;
  void backend.focusDock();
}

export function closeAll(): void {
  hidePreview();
  dock.panel = null;
  dock.menu = null;
}

/** Closed from the keyboard: the window the user was in gets the keyboard back. */
export function dismiss(): void {
  if (dock.panel === null && dock.menu === null) return;
  closeAll();
  void backend.releaseFocus();
}

export async function change(changes: Partial<Settings>): Promise<void> {
  // optimistic, the backend's answer follows a moment later and wins
  dock.settings = { ...dock.settings, ...changes };
  dock.settings = await backend.updateSettings(changes);
}
