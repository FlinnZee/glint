// Stand-in backend for working on the UI in a normal browser tab. Nothing here ships
// behaviour: it only has to answer the same commands with believable data.

import { isoDate } from "./format";
import { requestedSettings, wallpaperFrame } from "./preview";
import type { ClipItem, DockApp, Drive, Installed, Pulse, ScreenTime, Settings } from "./types";

type Handler = (payload: unknown) => void;
const handlers = new Map<string, Handler[]>();

export function on(event: string, handler: Handler): void {
  handlers.set(event, [...(handlers.get(event) ?? []), handler]);
}

function emit(event: string, payload: unknown): void {
  for (const handler of handlers.get(event) ?? []) handler(structuredClone(payload));
}

const palette = ["#5b8cff", "#ff7a59", "#34c98e", "#b78cff", "#ffc857", "#ff6b9a", "#3fc5e0", "#9aa3b2"];

/** A flat tile with the app's initial, so the preview has no third-party artwork in it. */
function tile(name: string, index: number): string {
  const colour = palette[index % palette.length];
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96">` +
    `<rect x="6" y="6" width="84" height="84" rx="22" fill="${colour}"/>` +
    `<rect x="6" y="6" width="84" height="42" rx="22" fill="#fff" fill-opacity=".14"/>` +
    `<text x="48" y="63" font-family="Segoe UI, sans-serif" font-size="44" font-weight="600" ` +
    `fill="#fff" text-anchor="middle">${name[0]}</text></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

const names = [
  "Files", "Browser", "Mail", "Music", "Notes", "Terminal", "Photos", "Calendar", "Calculator",
  "Camera", "Clock", "Maps", "Paint", "Recorder", "Settings", "Store", "Sketch", "Studio",
  "Video", "Weather", "Writer", "Sheets", "Slides", "Chat", "Code", "Git", "Player", "Reader",
];
const icons = new Map(names.map((name, i) => [name.toLowerCase(), tile(name, i)]));

const installed: Installed[] = names
  .map((name) => ({ id: name, key: name.toLowerCase(), name, icon: name.toLowerCase(), launch: name }))
  .sort((a, b) => a.name.localeCompare(b.name));

let settings: Settings = {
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
  weatherPlace: { name: "Lisbon", region: "Portugal", latitude: 38.72, longitude: -9.14 },
  fahrenheit: false,
  winKey: true,
  previews: true,
  allMonitors: false,
  checkUpdates: true,
  minimizeAnimation: false,
  language: "system",
  startImage: null,
  seeded: true,
  pins: ["files", "browser", "mail", "music"].map((key) => {
    const app = installed.find((a) => a.key === key)!;
    return { key, name: app.name, icon: app.icon, launch: app.launch };
  }),
  ...requestedSettings(),
};

let nextWindow = 100;
const running = new Map<string, { id: string; title: string; minimized: boolean }[]>([
  ["browser", [{ id: "1", title: "Start page", minimized: false }]],
  ["music", [{ id: "2", title: "Music", minimized: false }]],
  ["code", [{ id: "3", title: "glint", minimized: false }, { id: "4", title: "notes.md", minimized: true }]],
]);
let front = "1";

function apps(): DockApp[] {
  const entry = (key: string, pinned: boolean): DockApp => {
    const app = installed.find((a) => a.key === key)!;
    const windows = (running.get(key) ?? []).map((w) => ({ ...w, active: w.id === front }));
    return { key, name: app.name, icon: app.icon, launch: app.launch, pinned, active: windows.some((w) => w.active), windows };
  };
  const pinned = settings.pins.map((pin) => entry(pin.key, true));
  const rest = [...running.keys()].filter((key) => !settings.pins.some((p) => p.key === key)).map((key) => entry(key, false));
  return [...pinned, ...rest];
}

const pulse: Pulse = {
  cpu: 12,
  memory: 41,
  uptime: 187,
  battery: { percent: 82, charging: false },
  volume: 64,
  muted: false,
  brightness: 70,
  network: { kind: "wifi", name: "Home", bars: 4, online: true },
  bluetooth: true,
  media: { title: "Night Drive", artist: "The Midnight Arcade", playing: true, art: "demo" },
};

const cover =
  "data:image/svg+xml;utf8," +
  encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">` +
      `<stop offset="0" stop-color="#ff7a59"/><stop offset="1" stop-color="#6b4dff"/></linearGradient></defs>` +
      `<rect width="96" height="96" fill="url(#g)"/><circle cx="64" cy="34" r="16" fill="#fff" fill-opacity=".35"/></svg>`,
  );

let clips: ClipItem[] = [
  { id: 4, kind: "text", text: "https://github.com/FlinnZee/glint", length: 33, thumb: null, width: 0, height: 0 },
  { id: 3, kind: "picture", text: "", length: 0, thumb: cover, width: 1280, height: 720 },
  {
    id: 2,
    kind: "text",
    text: "Maximised windows stop above the dock.\nFullscreen apps get the whole screen.",
    length: 77,
    thumb: null,
    width: 0,
    height: 0,
  },
  { id: 1, kind: "text", text: "npm run dev", length: 11, thumb: null, width: 0, height: 0 },
];

// a coloured disc with a letter, standing in for a program's own icon
function badge(colour: string, letter: string): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><circle cx="16" cy="16" r="14" fill="${colour}"/>` +
    `<text x="16" y="21.5" text-anchor="middle" font-family="Segoe UI, sans-serif" font-size="15" font-weight="700" fill="#fff">${letter}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const trayIcons = [
  { id: 1, tip: "Cloud sync\nUp to date", icon: badge("#3b82f6", "C") },
  { id: 2, tip: "Messenger", icon: badge("#8b5cf6", "M") },
  { id: 3, tip: "Password manager", icon: badge("#10b981", "P") },
  { id: 4, tip: "Game launcher", icon: badge("#334155", "G") },
  { id: 5, tip: "Screen recorder", icon: badge("#ef4444", "R") },
  { id: 6, tip: "Glint", icon: badge("#f59e0b", "G") },
];

let drives: Drive[] = [{ letter: "E", label: "Photos", total: 62_000_000_000, free: 21_400_000_000 }];

function screenTime(): ScreenTime {
  const day = (back: number) => {
    const date = new Date();
    date.setDate(date.getDate() - back);
    return isoDate(date);
  };
  const spent: [string, number][] = [["code", 7260], ["browser", 4380], ["music", 2100], ["mail", 960], ["files", 420]];
  return {
    today: spent.reduce((sum, [, seconds]) => sum + seconds, 0),
    apps: spent.map(([key, seconds]) => {
      const app = installed.find((entry) => entry.key === key)!;
      return { key, name: app.name, icon: app.icon, seconds };
    }),
    week: [19800, 24100, 9000, 27300, 21600, 12400, 15120].map((seconds, i) => ({ date: day(6 - i), seconds })),
  };
}

setInterval(() => {
  pulse.cpu = Math.max(3, Math.min(96, pulse.cpu + Math.round((Math.random() - 0.5) * 14)));
  emit("pulse", pulse);
}, 2000);

function refresh(): void {
  emit("apps", apps());
}

function clicked(key: string, fresh: boolean): void {
  const windows = running.get(key) ?? [];
  if (windows.length === 0 || fresh) {
    const id = String(nextWindow++);
    running.set(key, [...windows, { id, title: installed.find((a) => a.key === key)?.name ?? key, minimized: false }]);
    front = id;
  } else {
    const current = windows.find((w) => w.id === front);
    if (current && windows.length === 1) {
      current.minimized = true;
      front = "";
    } else {
      const at = current ? windows.indexOf(current) : -1;
      const next = windows[(at + 1) % windows.length];
      next.minimized = false;
      front = next.id;
    }
  }
  refresh();
}

export async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const answer = (value: unknown) => structuredClone(value) as T;
  switch (command) {
    case "about":
      return answer({ version: "0.2.0", author: "DRV0iD (NiMAA)", repository: "https://github.com/FlinnZee/glint", dataFolder: "%APPDATA%\\glint", blur: true, liquid: true });
    case "settings":
      return answer(settings);
    case "update_status":
      return answer({ state: "idle" });
    case "check_update":
      emit("update", { state: "checking" });
      await new Promise((done) => setTimeout(done, 700));
      emit("update", { state: "current" });
      return answer({ state: "current" });
    case "lens_frame":
      // no screen to read in a browser tab, so the painted wallpaper plays its part
      return wallpaperFrame(args.after as number) as T;
    case "update_settings":
      settings = { ...settings, ...(args.changes as Partial<Settings>) };
      emit("settings", settings);
      refresh();
      return answer(settings);
    case "apps":
      return answer(apps());
    case "pulse":
      return answer(pulse);
    case "icon":
      return answer(icons.get(args.source as string) ?? null);
    case "installed_apps":
      return answer(installed);
    case "media_cover":
      return answer(cover);
    case "app_clicked":
      clicked(args.key as string, Boolean(args.fresh));
      break;
    case "launch":
      clicked(String(args.target).toLowerCase(), true);
      break;
    case "window_action": {
      for (const [key, windows] of running) {
        const at = windows.findIndex((w) => w.id === args.id);
        if (at < 0) continue;
        if (args.action === "close") windows.splice(at, 1);
        if (args.action === "minimize") windows[at].minimized = true;
        if (args.action === "focus") {
          windows[at].minimized = false;
          front = windows[at].id;
        }
        if (windows.length === 0) running.delete(key);
      }
      refresh();
      break;
    }
    case "pin":
      settings.pins.push(args as unknown as Settings["pins"][number]);
      emit("settings", settings);
      refresh();
      break;
    case "unpin":
      settings.pins = settings.pins.filter((p) => p.key !== args.key);
      emit("settings", settings);
      refresh();
      break;
    case "move_pin": {
      const from = settings.pins.findIndex((p) => p.key === args.key);
      if (from >= 0) settings.pins.splice(Math.min(args.to as number, settings.pins.length - 1), 0, ...settings.pins.splice(from, 1));
      emit("settings", settings);
      refresh();
      break;
    }
    case "set_volume":
      pulse.volume = args.percent as number;
      emit("pulse", pulse);
      break;
    case "set_muted":
      pulse.muted = args.muted as boolean;
      emit("pulse", pulse);
      break;
    case "set_brightness":
      pulse.brightness = args.percent as number;
      emit("pulse", pulse);
      break;
    case "set_bluetooth":
      pulse.bluetooth = args.on as boolean;
      emit("pulse", pulse);
      break;
    case "media_control":
      if (pulse.media && args.action === "toggle") pulse.media.playing = !pulse.media.playing;
      emit("pulse", pulse);
      break;
    case "open_settings":
      window.open("?view=settings", "_blank");
      break;
    case "start_image":
      return answer(settings.startImage ? cover : null);
    case "choose_start_image":
      settings = { ...settings, startImage: "start-button-1.png" };
      emit("settings", settings);
      return answer(settings);
    case "clear_start_image":
      settings = { ...settings, startImage: null };
      emit("settings", settings);
      return answer(settings);
    case "clipboard_items":
      return answer(clips);
    case "clipboard_remove":
      clips = clips.filter((clip) => clip.id !== args.id);
      return answer(clips);
    case "clipboard_clear":
      clips = [];
      break;
    case "tray_icons":
      return answer({ active: true, icons: trayIcons });
    case "drives":
      return answer(drives);
    case "eject_drive":
      drives = drives.filter((drive) => drive.letter !== args.letter);
      emit("drives", drives);
      return answer(drives);
    case "screen_time":
      return answer(screenTime());
    case "reset_screen_time":
      return answer({ today: 0, apps: [], week: [] });
  }
  return undefined as T;
}
