import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as demo from "./demo";
import type { About, ClipItem, DockApp, Drive, Installed, Pulse, ScreenTime, Settings, Tray, UpdateStatus } from "./types";

/** False when the page is opened in a plain browser (`npm run dev`), where a stand-in backend answers. */
export const native = "__TAURI_INTERNALS__" in window;

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  return native ? invoke<T>(command, args) : demo.call<T>(command, args);
}

export function on<T>(event: string, handler: (payload: T) => void): void {
  if (native) void listen<T>(event, (e) => handler(e.payload));
  else demo.on(event, handler as (payload: unknown) => void);
}

export const backend = {
  about: () => call<About>("about"),
  settings: () => call<Settings>("settings"),
  updateSettings: (changes: Partial<Settings>) => call<Settings>("update_settings", { changes }),

  setShape: (glass: number[][], hot: number[][]) => call<void>("set_shape", { glass, hot }),
  dockReady: () => call<void>("dock_ready"),
  lensFrame: (after: number) => call<ArrayBuffer>("lens_frame", { after }),
  mirrorSize: (width: number, height: number, fill: boolean) => call<void>("mirror_size", { width, height, fill }),

  updateStatus: () => call<UpdateStatus>("update_status"),
  checkUpdate: () => call<UpdateStatus>("check_update"),
  installUpdate: () => call<void>("install_update"),
  reserve: (height: number) => call<void>("reserve", { height }),
  focusDock: () => call<void>("focus_dock"),
  releaseFocus: () => call<void>("release_focus"),
  trayIcons: () => call<Tray>("tray_icons"),
  trayPress: (id: number, button: "left" | "right" | "double") => call<void>("tray_press", { id, button }),
  setIconSpots: (spots: [string, number, number, number, number][]) => call<void>("set_icon_spots", { spots }),
  showPreviews: (holes: { id: string; x: number; y: number; width: number; height: number }[]) =>
    call<void>("show_previews", { holes }),
  startImage: () => call<string | null>("start_image"),
  chooseStartImage: () => call<Settings>("choose_start_image"),
  clearStartImage: () => call<Settings>("clear_start_image"),

  apps: () => call<DockApp[]>("apps"),
  icon: (source: string) => call<string | null>("icon", { source }),
  installedApps: (refresh = false) => call<Installed[]>("installed_apps", { refresh }),
  launch: (target: string) => call<void>("launch", { target }),
  appClicked: (key: string, fresh = false) => call<void>("app_clicked", { key, fresh }),
  windowAction: (id: string, action: "focus" | "minimize" | "close") => call<void>("window_action", { id, action }),
  pin: (app: { key: string; name: string; icon: string; launch: string }) => call<void>("pin", app),
  unpin: (key: string) => call<void>("unpin", { key }),
  movePin: (key: string, to: number) => call<void>("move_pin", { key, to }),

  pulse: () => call<Pulse>("pulse"),
  setVolume: (percent: number) => call<void>("set_volume", { percent: Math.round(percent) }),
  setMuted: (muted: boolean) => call<void>("set_muted", { muted }),
  setBrightness: (percent: number) => call<void>("set_brightness", { percent: Math.round(percent) }),
  setBluetooth: (on: boolean) => call<void>("set_bluetooth", { on }),
  mediaControl: (action: "toggle" | "next" | "previous") => call<void>("media_control", { action }),
  mediaCover: () => call<string | null>("media_cover"),
  power: (action: "lock" | "sleep" | "signout" | "restart" | "shutdown") => call<void>("power_action", { action }),

  clipboardItems: () => call<ClipItem[]>("clipboard_items"),
  clipboardPaste: (id: number) => call<void>("clipboard_paste", { id }),
  clipboardRemove: (id: number) => call<ClipItem[]>("clipboard_remove", { id }),
  clipboardClear: () => call<void>("clipboard_clear"),
  drives: () => call<Drive[]>("drives"),
  ejectDrive: (letter: string) => call<Drive[]>("eject_drive", { letter }),
  screenTime: () => call<ScreenTime>("screen_time"),
  resetScreenTime: () => call<ScreenTime>("reset_screen_time"),

  openPage: (page: string) => call<void>("open_page", { page }),
  openSettings: () => call<void>("open_settings"),
  closeSettings: () => call<void>("close_settings"),
  quit: () => call<void>("quit"),
};
