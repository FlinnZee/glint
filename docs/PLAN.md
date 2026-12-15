# Glint: plan

Working notes for the first release. Kept in the repo so the reasoning behind the
shape of the code is not lost.

## What it is

A dock for Windows 11 that stands in for the taskbar: pinned and running apps, a
launcher, a control center, media controls and a calendar, drawn on glass. It
should also start on Windows 10, with solid glass, but that has not been tried.

Two projects showed that this is worth doing and how far it can go:

- [Glass Dock](https://github.com/Nixouuu/glass-dock) by nixouuu: the centered
  pill, the control center, the feeling that everything is one click away.
- [Lucent](https://github.com/Ayoub-Yone/Lucent) by Ayoub-Yone: the full-width
  widget bar, and a very careful approach to never leaving the user without a
  taskbar.

Glint borrows ideas from both and shares no code or artwork with either.

## Goals for 0.1

- [x] Dock with pinned and running apps, grouped by program
- [x] Two layouts: floating pill and full-width bar, switchable live
- [x] Hover magnification
- [x] Launcher: every installed app, search as you type
- [x] Control center: volume, brightness, network, Bluetooth, power
- [x] Media chip and transport controls for whatever is playing
- [x] Calendar behind the clock, CPU and memory in the launcher
- [x] Replace the Windows taskbar, with three independent ways to get it back
- [x] Blur what is behind the dock without capturing the screen
- [x] Settings window, tray icon, start with Windows
- [x] Installer

## Not in 0.1

Things that were looked at and pushed back on purpose:

- **Windows key opens the launcher.** Needs a low-level keyboard hook in a helper
  process. Works, but it is the kind of thing antivirus engines dislike and it
  deserves its own release with proper testing.
- **Several monitors.** The dock lives on the primary display. Secondary taskbars
  are hidden along with the main one, so this is the first thing to fix.
- **Dock on the top or the sides.**
- **Notification area icons.** Reading them means poking at Explorer internals.
- **Auto update.** Needs a signing key and a release pipeline that owns it.
- **Translations.** English only for now, strings are not yet split out.

## Decisions

### Tauri and a web front end

The dock is mostly layout, type and animation. That is quick to get right in
HTML and slow to get right in raw Direct2D. The cost is a WebView2 process.
Everything that talks to Windows is Rust on the other side of a small command
surface, so the front end could be swapped later without touching it.

### Glass without screen capture

Both reference apps draw their glass by duplicating the desktop and blurring
the frames in a shader. It looks great. It also means the app reads the screen,
which is a hard thing to ask people to trust.

Glint asks the compositor to do it instead. A second, empty window sits directly
under the dock and holds a small composition tree: one rounded, clipped visual
per glass surface, painted with the host backdrop brush and a tint. DWM blurs
whatever is behind those visuals. Glint never sees a pixel of it. The web layer
draws the rim and the highlights on top.

The first attempt used the acrylic accent that a lot of tools rely on. On
current Windows 11 builds it fills the whole window rectangle no matter what
region the window has, and goes flat grey as soon as the corners are rounded, so
it could not follow the shape of a pill. The composition brush can, and it is a
documented API. It needs Windows 11; where it is missing the dock draws solid
glass instead.

### Click-through

The dock window is a tall transparent strip, so most of it has to let clicks
fall through to whatever is underneath. The front end reports the rectangles
that are really interactive and a small thread compares the cursor against them
and flips the window's hit testing. A drag that starts inside stays captured
until the button comes up.

### Never lose the taskbar

Hiding the taskbar is the one thing here that can really annoy someone if it
goes wrong, so there are layers:

1. The state the taskbar was in is written to disk before anything is touched.
2. Every normal exit path restores it: quit, tray menu, logoff, shutdown, panic.
3. `Ctrl+Alt+Shift+T` restores it and quits, handled on its own thread so it
   works even if the UI is stuck.
4. A second copy of the process does nothing but wait for the first to die. If
   it dies without cleaning up, the watcher does it.
5. The next start checks for a leftover state file and repairs before doing
   anything else.
6. `scripts/restore-taskbar.ps1` does the same from a terminal.
7. The installer and the uninstaller run `glint.exe --restore` before they touch
   any files, because setup programs end a running process without asking.

### App identity

Windows are grouped by executable path, or by AppUserModelID for packaged apps
that all live inside `ApplicationFrameHost`. The launcher list comes from the
shell's own Apps folder, which is the same source the Start menu uses, so it
includes Store apps without any special handling.

## Layout of the code

```
src/                 Svelte front end
  dock/              the bar itself
  panels/            launcher, control center, calendar, menus
  settings/          settings window
  lib/               bridge to the backend, state, shape reporting
src-tauri/src/
  shell/             taskbar, work area, hotkey thread, watcher, backdrop
  apps/              windows, installed apps, icons
  system/            audio, brightness, network, media, power, stats
  dock.rs            window placement and hit testing
  ipc.rs             commands exposed to the front end
```

## After 0.1

Roughly in order: multi-monitor, Windows key, dock on other edges, drag to
reorder, window previews on hover, notification area, auto update, translations.
