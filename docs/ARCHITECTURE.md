# How Glint is put together

A map for anyone who wants to change something. The reasons behind the bigger
choices are in [PLAN.md](PLAN.md); this file is about where things live and how
they talk to each other.

## The windows

Glint has more windows than it looks like.

| Window | Made by | What it is for |
|---|---|---|
| `dock` | Tauri | A transparent strip along the bottom of the primary monitor, 720 px tall. The whole interface is drawn in it. Most of it is empty and lets the mouse through. |
| backdrop | `shell/backdrop.rs` | An empty native window exactly under `dock`. Holds one composition visual per glass surface, painted with the host backdrop brush. This is the blur. |
| sentinel | `shell/sentinel.rs` | One invisible pixel with its own thread. Owns the restore hotkey, the appbar that reserves screen space, and the system broadcasts. |
| `settings` | Tauri | A normal window, created on demand. Same bundle as the dock, loaded with `?view=settings`. |

`dock` is an owned window of the backdrop, which keeps the pair together in
z-order without any bookkeeping.

## Threads

```
main            Tauri event loop, dock and backdrop windows
glint-sentinel  message loop: hotkey, appbar, TaskbarCreated, session end, 500 ms tick
glint-pointer   compares the cursor to the hot rectangles every 14 ms
glint-apps      rebuilds the dock's app list when something changes
glint-pulse     volume, brightness, network, media, CPU, memory twice a second
glint-shell     one STA thread for all shell COM work (app list, icons, shortcuts)
```

Plus a second **process**, `glint.exe --guard <pid>`, which waits for the first
one to die and puts the taskbar back if it died without doing so itself.

`glint.exe --restore` is a third way to start the executable. It asks a running
dock to quit, waits for it, repairs whatever is left and exits. Setup calls it
from `src-tauri/windows/hooks.nsh`.

## From a click to Windows and back

The front end never calls Windows directly. It has a typed wrapper,
`src/lib/backend.ts`, around the commands in `src-tauri/src/ipc.rs`. Events flow
the other way:

| Event | Payload | Sent when |
|---|---|---|
| `apps` | the dock's app list | a window opens, closes, changes title or focus |
| `pulse` | volume, network, media, load | twice a second, only if something changed |
| `settings` | all settings | after any change, to both windows |
| `pointer` | `true` / `false` | the cursor enters or leaves the interactive area |
| `screen` | nothing | resolution, scaling or Explorer changed |

Commands that open something (`open_page`, `power_action`) take a name from a
fixed list on the Rust side. The web layer cannot ask for an arbitrary program.

## Shape reporting

This is the part that is easiest to break.

The dock window is far bigger than the dock. Two kinds of rectangles are
measured in the page by `src/lib/shape.ts` and sent to `set_shape`:

- elements marked `data-glass` become panes of the backdrop: a rounded, clipped
  visual each, with the element's corner radius, so the blur has exactly the
  shape of the surface
- elements marked `data-hot` are where the mouse counts. Outside of them the
  window ignores the cursor and clicks reach whatever is underneath

While something animates (a panel rising, the pill growing under the cursor)
the shape is measured every frame for the length of the animation, so the blur
moves with the surface instead of snapping to its final place.

If you add a surface, give it both attributes. If you add something that sticks
out of a surface (a tooltip, a magnified icon) and needs to be clickable, it
needs a `data-hot` element under it.

## Taskbar

`shell/taskbar.rs` is short and worth reading in full before touching it. The
rule is that `%APPDATA%\glint\taskbar.json` exists for exactly as long as
somebody owes the user a taskbar. Everything else follows from that: who
writes it, who deletes it, and what the next start does when it finds one.

## Front end

```
src/
  App.svelte            picks the view, applies accent / icon size / tint
  dock/Dock.svelte      the bar: start button, apps, media, status, clock
  dock/AppButton.svelte one app, its indicator and tooltip
  panels/               Launcher, ControlCenter, CalendarPanel, AppMenu
  settings/             the settings window
  lib/state.svelte.ts   one reactive object, fed by backend events
  lib/magnify.ts        the hover effect, as a Svelte action
  lib/shape.ts          shape reporting, see above
  lib/demo.ts           stand-in backend for `npm run dev` in a browser
```

State is one `$state` object. Components read it, and change it only through
the functions exported next to it.
