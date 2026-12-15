# Changelog

All notable changes to Glint are listed here. Versions follow
[semantic versioning](https://semver.org).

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
