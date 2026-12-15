<div align="center">

<img src="assets/glint.svg" width="112" alt="Glint">

# Glint

**A glass dock that takes the place of the Windows taskbar.**

Pinned and running apps, a launcher, a control center, media controls and a
calendar, in a pill that floats or a bar that spans the screen.

[![Release](https://img.shields.io/github/v/release/FlinnZee/glint?label=release&color=ffc24d)](https://github.com/FlinnZee/glint/releases/latest)
[![License](https://img.shields.io/badge/license-MIT-8ab4ff)](LICENSE)
![Windows 11](https://img.shields.io/badge/Windows-11-6ee7b7)

[Download](https://github.com/FlinnZee/glint/releases/latest) ·
[What it does](#what-it-does) ·
[Getting your taskbar back](#getting-your-taskbar-back) ·
[Build it yourself](#build-it-yourself)

<br>

<img src="docs/media/control-center.webp" alt="The dock with the control center open">

</div>

<sub>The pictures on this page come from the browser preview, with stand-in apps
and a painted wallpaper. On your desktop the dock shows your own apps and blurs
whatever is really behind it.</sub>

## What it does

**One row for everything you run.** Pinned apps and open windows share the dock,
grouped by program. A dot means running, a bar means it has focus. Click to
launch, focus, cycle through an app's windows or minimise it. Right-click for
its windows, a new window, pin or unpin, and close. The apps you had pinned to
the Windows taskbar are already there on first start.

**Two layouts.** A pill in the middle of the screen, or a bar from edge to edge
with a search field and live CPU and memory. Switch between them while it runs.

<img src="docs/media/pill.webp" alt="Pill layout">
<img src="docs/media/bar.webp" alt="Bar layout">

**A launcher that knows every app.** It reads the same list the Start menu
uses, so Store apps show up next to classic ones. Type to filter, Enter to
start the first hit.

<img src="docs/media/launcher.webp" alt="Launcher">

**The controls you reach for most.** Network, Bluetooth, volume, brightness,
whatever is playing, a few shortcuts and the power buttons. The clock opens a
calendar.

<img src="docs/media/calendar.webp" alt="Calendar">

**Glass without a camera pointed at your screen.** Other docks get their blur
by recording the desktop and blurring the frames. Glint hands the job to the
Windows compositor, which already has the picture, and never sees a pixel of
what is behind it. No screen capture permission, no capture indicator, nothing
to trust.

**It stays out of the way.** Maximised windows stop above the dock. Fullscreen
games, videos and presentations get the whole screen. Auto-hide is there if you
want it, and so is magnification on hover.

**Settings for the things worth changing.** Layout, icon size, how dark the
glass is, accent colour, what the clock shows, which apps are pinned and in
what order.

<div align="center">
<img src="docs/media/settings.webp" width="720" alt="Settings window">
</div>

## Install

1. Get `Glint_0.1.0_x64-setup.exe` from the
   [latest release](https://github.com/FlinnZee/glint/releases/latest).
2. Run it. It installs for your user only and does not ask for administrator
   rights.
3. Start Glint. The taskbar steps aside and the dock takes its place.

The installer is not code signed, so SmartScreen shows a warning the first time:
**More info**, then **Run anyway**. If you would rather check than trust, the
release page lists the SHA-256 of the file:

```powershell
Get-FileHash .\Glint_0.1.0_x64-setup.exe -Algorithm SHA256
```

**Requirements.** Windows 11, 64-bit. Glint is built and tested there. It should
also start on Windows 10 and draw solid glass instead of blur, but nobody has
tried that yet, so tell me how it goes. WebView2 is part of Windows 11; on a
system without it the installer fetches it from Microsoft.

## Getting your taskbar back

Hiding the taskbar is the one thing here that could really ruin an afternoon,
so it is the part that got the most attention. Glint does not patch, inject
into or kill anything in Explorer. It switches the taskbar to auto-hide, hides
its window, and writes down how things were first.

| If | Then |
|---|---|
| You quit from the tray icon or the dock's menu | The taskbar comes back as it was |
| You press <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>T</kbd> | Glint restores the taskbar and quits. This runs on its own thread and works even if the interface is frozen |
| You sign out, restart or shut down | Restored before the session ends |
| Glint crashes or is ended in Task Manager | A small guard process notices and restores it |
| The guard is killed too, or the power goes | The next start repairs it before doing anything else |
| You update or uninstall while it runs | Setup asks the dock to step down first |
| None of the above is around any more | Run [`scripts/restore-taskbar.ps1`](scripts/restore-taskbar.ps1) |

The last one, in a terminal:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\restore-taskbar.ps1
```

If you want the dock without giving up the taskbar, switch off **Replace the
Windows taskbar** in settings and Glint sits above it.

## What it touches

No network access, no telemetry, no update check, no screen capture, no
keyboard or mouse hooks, no administrator rights. The full list of what Glint
reads and changes on your machine is in [SECURITY.md](SECURITY.md).

## Not there yet

- One monitor. The dock lives on the primary display.
- Bottom edge only.
- No notification area icons.
- The Windows key still opens Start.
- English only.

These are roughly in the order I plan to get to them. The reasoning is in
[docs/PLAN.md](docs/PLAN.md).

## Build it yourself

You need [Node.js](https://nodejs.org) 20 or newer and a stable
[Rust](https://rustup.rs) toolchain with the MSVC target.

```powershell
git clone https://github.com/FlinnZee/glint.git
cd glint
npm install
npx tauri build
```

The installer lands in `src-tauri\target\release\bundle\nsis`.

`npx tauri dev` runs the real dock from source. `npm run dev` serves the
interface alone at <http://localhost:1420> with sample data, which is the quick
way to work on how things look. [CONTRIBUTING.md](CONTRIBUTING.md) has the rest,
and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) is a map of the code.

## Credits

Glint exists because of two projects that got there first:

- [Glass Dock](https://github.com/Nixouuu/glass-dock) by nixouuu, for the
  centered pill and the control center.
- [Lucent](https://github.com/Ayoub-Yone/Lucent) by Ayoub-Yone, for the widget
  bar and for taking taskbar recovery seriously.

Glint is its own code and artwork from the first line. More in
[CREDITS.md](CREDITS.md).

## License

[MIT](LICENSE)

<div align="center">
<br>
Made by <b>DRV0iD (NiMAA)</b>
</div>
