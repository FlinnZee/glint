# Contributing

Thanks for looking. Glint is a small project and patches are welcome, as are
bug reports with enough detail to reproduce them.

## Getting it running

You need Windows 11, [Node.js](https://nodejs.org) 20 or newer and a
[Rust](https://rustup.rs) toolchain (stable 1.88 or newer, MSVC).

```powershell
git clone https://github.com/FlinnZee/glint.git
cd glint
npm install
npx tauri dev
```

`tauri dev` starts the real thing, which hides your taskbar while it runs.
`Ctrl+Alt+Shift+T` brings it back and quits.

For work on the interface alone there is a faster loop:

```powershell
npm run dev
```

and open <http://localhost:1420>. A stand-in backend answers with sample data
and the page paints its own wallpaper, so you can style panels without a
running dock. `?view=settings` shows the settings window, and
`?layout=bar&panel=control` opens straight into a layout and a panel.

## Before you send a pull request

```powershell
npm run check          # svelte-check, must be clean
cd src-tauri
cargo test --lib
cargo clippy
```

Then run the dock for real and try the thing you changed. A lot of this code is
about window behaviour that no test covers.

## A few house rules

- **The taskbar always comes back.** Any change near `src-tauri/src/shell` has
  to keep every restore path working: normal quit, the hotkey, logoff, a killed
  process, a reboot in the middle. If you add a new way to exit, add the
  restore to it.
- **No screen capture and no network.** These are promises made in the README,
  not implementation details.
- **Keep the command surface small.** The front end talks to Rust through
  `src-tauri/src/ipc.rs`. Anything that opens a program or a settings page goes
  through a fixed list there, not through a string from the web side.
- Comments say why, not what. Match the style of the file you are in.

## Reporting bugs

Please include your Windows version (`winver`), display scaling, whether you
use more than one monitor, and the contents of `%APPDATA%\glint\glint.log` if
there is anything in it.
