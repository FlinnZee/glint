# Glint: plan

Working notes, release by release. Kept in the repo so the reasoning behind the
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

Things that were looked at and pushed back on purpose. Most of them arrived in
0.2, see below.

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
  widgets/           what sits on the bar besides the apps
  panels/            launcher, control center, calendar, menus, widget panels
  settings/          settings window
  locales/           translations
  lib/               bridge to the backend, state, shape reporting, liquid glass
src-tauri/src/
  shell/             taskbar, work area, hotkey thread, watcher, backdrop,
                     Windows key, tray relay, thumbnails, screen copy
  apps/              windows, installed apps, icons, screen time
  system/            audio, brightness, network, media, power, stats,
                     clipboard, drives
  dock.rs            window placement and hit testing
  mirrors.rs         docks on the other screens
  updates.rs         update check and install
  ipc.rs             commands exposed to the front end
```

## 0.2

Most of the "not in 0.1" list, plus the widgets Lucent has that do not need an
account.

- [x] Widget picker, weather, clipboard history, USB drives, screen time
- [x] Windows key opens the launcher
- [x] Notification area icons
- [x] Window previews on hover, minimise into the icon
- [x] A picture on the start button
- [x] Liquid glass as an option
- [x] Translations: Arabic, German, Spanish, French
- [x] Auto update
- [x] A dock on the other screens, as an experiment

### Decisions in 0.2

**The Windows key, in process.** The plan was a helper process for the keyboard
hook. It turned out simpler and no less safe to keep it in Glint on a thread of
its own: the hook does nothing but compare key codes, it is removed when the
setting is off, and a hook that dies with its process cannot leave the key
dead. Start is kept shut the way keyboard tools have done it for years, by
letting the system see a meaningless key before the Windows key comes up.

**The notification area without touching Explorer.** Windows has no API to list
tray icons. Reading them out of Explorer's toolbar, which is what older tools
did, stopped working with Windows 11 and was never something to be proud of.
What still works is being where the icons arrive: a window with the taskbar's
class name gets the messages, hands every one to the real taskbar and returns
its answer. Explorer's own tray stays exactly as it would be, which matters on
the day Glint quits. The cost is that icons from before Glint started have to
be asked for again, and a few programs do not answer.

**Liquid glass means reading the screen.** 0.1 made a point of never doing
that, and blur still does not. But a lens cannot be had from the compositor,
so the choice was between no liquid glass and an honest opt-in. It is the
second: off by default, said plainly in settings and in SECURITY.md, limited to
the strip under the glass, one frame in memory. The dock has to be excluded
from capture so it does not refract itself, and that takes it out of
screenshots too. That side effect is printed right under the switch.

**Going online, twice.** Weather and the update check are the first things in
Glint that use the network. Each has a switch, the weather asks for nothing
until a town is set, and neither sends anything that identifies the machine.

**Signed updates before signed installers.** The updater will only run a
download whose signature matches the public key compiled into the running
version. The key lives outside the repository. A code signing certificate for
the installer itself is a separate matter and still open.

**Other screens get a copy, not a second dock.** Doubling the blur window, the
click-through thread and the panels per monitor is a lot of machinery to write
without a second monitor on the desk. A small solid window with the apps and
the clock needs none of it. It ships switched off and marked experimental
until people with more screens have tried it.

## After 0.2

Roughly in order: the dock on other edges, drag to reorder, panels on the
other screens, code signing for the installer, more languages.
