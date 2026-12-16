# Changelog

All notable changes to Glint are listed here. Versions follow
[semantic versioning](https://semver.org).

## 0.2.0

The release that fills in most of what 0.1 left out.

### Widgets

- A picker in settings: each layout has its own list of widgets
- Weather for a town of your choice, with a five day outlook, from Open-Meteo
- Clipboard history, kept in memory only, that skips what programs mark as private
- USB drives with safe removal
- Screen time per app, today and across the week
- Background apps: the icons of the notification area, with their clicks and menus

### Dock

- The Windows key opens the launcher. Win shortcuts are left alone
- Live previews of an app's windows when the mouse rests on its icon
- Optional: minimised windows fly into their icon
- A picture of your own on the start button, animated ones included
- Liquid glass, a third kind of glass that bends what is behind it
- Experimental: a simpler dock on every other screen

### Everything else

- Arabic, German, Spanish and French, with right-to-left layout for Arabic.
  Glint follows the language of Windows unless told otherwise
- Glint looks for updates once a day and installs them when asked. Downloads
  are verified against a signature
- The browser preview can show liquid glass over its painted wallpaper

### Fixed

- On screens wider than 1200 px the dock ignored the mouse to the right of
  that line
- Pressing Alt while the dock had focus could freeze it until the next key

### Changed

- Glint is no longer offline by design. The update check and the weather
  widget go online, each behind its own switch. Liquid glass reads the part of
  the screen under the dock. [SECURITY.md](SECURITY.md) has the details

## 0.1.0

First public release.

### Dock

- Pinned and running apps in one row, grouped by program, with indicators for
  running and focused apps
- Two layouts, switchable while it runs: a floating pill in the middle, or a
  bar from edge to edge with a search field and live CPU and memory
- Magnification on hover that keeps the icon under the cursor where it is
- Click to launch, focus, cycle through an app's windows, or minimise
- Right-click menu per app: its windows, new window, pin or unpin, close
- Taskbar pins are picked up on first start
- Auto-hide, and stepping aside for fullscreen apps

### Panels

- Launcher with every installed app, Store apps included, and search as you type
- Control center: network, Bluetooth, volume, brightness, now playing, shortcuts
  and power
- Calendar behind the clock
- Now-playing chip on the dock with play and pause

### System

- Replaces the Windows taskbar and gives it back on exit. `Ctrl+Alt+Shift+T`
  restores it at any time, a guard process restores it if Glint is killed, and
  a leftover state is repaired on the next start
- Maximised windows stop above the dock
- Glass that is blurred by the Windows compositor on Windows 11, with a solid
  fallback everywhere else. Glint never captures the screen
- Updating or uninstalling while the dock is running gives the taskbar back first
- Settings window, tray icon, optional start with Windows
- Per-user installer, no administrator rights needed
