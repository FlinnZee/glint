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
| overlay | `shell/thumbs.rs` | Transparent, covers the screen, lets every click through. The compositor paints window thumbnails on it: the previews above an icon and the flight of a minimised window. Hidden while empty. |
| tray relay | `shell/tray.rs` | Invisible, with the taskbar's class name. Programs find it when they put an icon in the notification area; it passes the message on to Explorer and takes notes. |
| clipboard | `system/clipboard.rs` | Message-only. Hears about clipboard changes and owns what the history puts back. |
| `mirror-N` | `mirrors.rs` | One per extra monitor while "A dock on every screen" is on. Same bundle with `?view=mirror`, cut to the size of its bar. |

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
glint-keys      the keyboard hook for the Windows key, only while that setting is on
glint-clipboard message loop of the clipboard window
glint-overlay   owns the thumbnail overlay
glint-tray      owns the tray relay window
glint-lens      copies the screen behind the glass, only in liquid mode
glint-updates   wakes twice an hour to see whether the daily check is due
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
| `launcher` | nothing | the Windows key was tapped |
| `clipboard` | the history | something was copied |
| `drives` | removable drives | one was plugged in or removed |
| `update` | where the update check stands | it starts, finishes, finds something, downloads |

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

## Glass

There are three kinds and the page picks one with `data-look` on the root.

- **blur** is the backdrop window described above. Nothing else is involved.
- **solid** is the same window with a plain dark fill instead of the brush.
- **liquid** adds a WebGL canvas behind everything in the dock window
  (`src/lib/lens.ts`). `shell/lens.rs` copies the screen under the glass with
  desktop duplication, halves it and hands the newest picture to the page when
  it asks. The shader draws one rounded box per `data-glass` surface and looks
  up the picture a little further in the nearer a pixel is to the rim. Because
  the dock would otherwise show up in its own source, its windows are excluded
  from capture for as long as this runs. Until the first picture arrives, and
  whenever none can be had, the look falls back to blur.

## Taskbar

`shell/taskbar.rs` is short and worth reading in full before touching it. The
rule is that `%APPDATA%\glint\taskbar.json` exists for exactly as long as
somebody owes the user a taskbar. Everything else follows from that: who
writes it, who deletes it, and what the next start does when it finds one.

## Front end

```
src/
  App.svelte            picks the view, applies accent / icon size / tint / language
  dock/Dock.svelte      the bar: start button, apps, widgets
  dock/AppButton.svelte one app, its indicator and tooltip
  dock/PreviewPopup.svelte  the frame around the live thumbnails
  dock/Mirror.svelte    the dock on another screen
  widgets/              one file per widget, and registry.ts that lists them
  panels/               Launcher, ControlCenter, CalendarPanel, AppMenu and one
                        panel per widget that opens something
  settings/             the settings window
  locales/              one table per language, English text is the key
  lib/state.svelte.ts   one reactive object, fed by backend events
  lib/i18n.ts           t(), the list of languages, the locale for dates
  lib/magnify.ts        the hover effect, as a Svelte action
  lib/shape.ts          shape reporting, see above
  lib/lens.ts           liquid glass
  lib/demo.ts           stand-in backend for `npm run dev` in a browser
```

A widget is a component in `src/widgets`, a line in `registry.ts`, and if it
keeps anything on the Rust side, a check of `settings.uses("its-id")` so that
nothing runs while it is not on the dock.

State is one `$state` object. Components read it, and change it only through
the functions exported next to it.
