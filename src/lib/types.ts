// Mirrors of the structs the backend serialises. Keep in step with src-tauri/src.

export type Layout = "pill" | "bar";
export type GlassKind = "blur" | "liquid" | "solid";

export interface Pin {
  key: string;
  name: string;
  icon: string;
  launch: string;
}

export type WidgetId =
  | "search"
  | "media"
  | "stats"
  | "weather"
  | "clipboard"
  | "drives"
  | "screentime"
  | "tray"
  | "status"
  | "clock";

export interface Place {
  name: string;
  region: string;
  latitude: number;
  longitude: number;
}

export interface Settings {
  layout: Layout;
  iconSize: number;
  magnify: boolean;
  glass: GlassKind;
  tint: number;
  accent: string;
  replaceTaskbar: boolean;
  reserveSpace: boolean;
  autoHide: boolean;
  hideOnFullscreen: boolean;
  clock24h: boolean;
  showSeconds: boolean;
  autostart: boolean;
  pillWidgets: WidgetId[];
  barWidgets: WidgetId[];
  weatherPlace: Place | null;
  fahrenheit: boolean;
  winKey: boolean;
  previews: boolean;
  allMonitors: boolean;
  checkUpdates: boolean;
  minimizeAnimation: boolean;
  startImage: string | null;
  /** A language id from lib/i18n, or "system". */
  language: string;
  pins: Pin[];
  seeded: boolean;
}

export interface WindowInfo {
  id: string;
  title: string;
  minimized: boolean;
  active: boolean;
}

export interface DockApp {
  key: string;
  name: string;
  icon: string;
  launch: string;
  pinned: boolean;
  active: boolean;
  windows: WindowInfo[];
}

export interface Installed {
  id: string;
  key: string;
  name: string;
  icon: string;
  launch: string;
}

export interface Network {
  kind: "wifi" | "wired" | "none";
  name: string;
  bars: number;
  online: boolean;
}

export interface Media {
  title: string;
  artist: string;
  playing: boolean;
  art: string;
}

export interface Pulse {
  cpu: number;
  memory: number;
  uptime: number;
  battery: { percent: number; charging: boolean } | null;
  volume: number | null;
  muted: boolean;
  brightness: number | null;
  network: Network;
  bluetooth: boolean | null;
  media: Media | null;
}

export interface About {
  version: string;
  author: string;
  repository: string;
  dataFolder: string;
  blur: boolean;
  liquid: boolean;
}

export interface ClipItem {
  id: number;
  kind: "text" | "picture";
  text: string;
  length: number;
  thumb: string | null;
  width: number;
  height: number;
}

export interface Drive {
  letter: string;
  label: string;
  total: number;
  free: number;
}

export interface ScreenTime {
  today: number;
  apps: { key: string; name: string; icon: string; seconds: number }[];
  week: { date: string; seconds: number }[];
}

export type PanelName =
  | "launcher"
  | "control"
  | "calendar"
  | "weather"
  | "clipboard"
  | "drives"
  | "screentime"
  | "tray";

export interface TrayIcon {
  id: number;
  tip: string;
  icon: string | null;
}

export interface Tray {
  /** False while the Windows taskbar shows these itself. */
  active: boolean;
  icons: TrayIcon[];
}

export type MenuTarget =
  | { kind: "app"; key: string; x: number }
  | { kind: "dock"; x: number }
  | { kind: "start"; x: number };

/** Where the search for a newer version stands. */
export type UpdateStatus =
  | { state: "idle" | "checking" | "current" | "failed" }
  | { state: "available"; version: string }
  | { state: "downloading"; percent: number | null };
