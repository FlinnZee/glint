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
`?layout=bar&panel=control` opens straight into a layout and a panel. The top
of `src/lib/preview.ts` lists the other switches: widgets, glass, language.

## Before you send a pull request

```powershell
npm run check          # svelte-check, must be clean
npm run locales        # every string has every translation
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
- **Nothing reads the screen or goes online behind the user's back.** Blur
  never sees a pixel. Liquid glass, the update check and the weather are the
  exceptions, each has a switch, and each is listed in SECURITY.md. A change
  that adds to that list has to add to that file.
- **A widget that is off costs nothing.** No thread, no hook, no listener for a
  widget that is not on the dock.
- **Keep the command surface small.** The front end talks to Rust through
  `src-tauri/src/ipc.rs`. Anything that opens a program or a settings page goes
  through a fixed list there, not through a string from the web side.
- Comments say why, not what. Match the style of the file you are in.

## Adding a language

1. Copy `src/locales/de.ts` to a file named after the language code and
   translate the right-hand side of every line. The English text on the left
   is the key and stays as it is.
2. Add one line to `languages` in `src/lib/i18n.ts`, and the import next to
   the others. Set `rtl: true` for a language written right to left.
3. `npm run locales` tells you what is missing.

Text in `{braces}` is filled in at run time and has to survive the translation.
If you speak one of the languages that are already there and something reads
wrong, a pull request with the better wording is just as welcome.

## Cutting a release

Maintainer notes. The updater only accepts installers signed with the project's
key, which is not in the repository and never will be.

1. Set the version in `package.json`, `src-tauri/Cargo.toml` and
   `src-tauri/tauri.conf.json`, and write the section in `CHANGELOG.md`.
2. Run `scripts\release.ps1`. It builds with
   `src-tauri/tauri.release.conf.json`, which asks for the signature that a
   plain `npx tauri build` leaves out, and writes `latest.json` next to the
   installer.
3. Create the GitHub release `vX.Y.Z` and attach the installer, its `.sig` and
   `latest.json`. The updater reads `latest.json` from whichever release is
   marked latest.

A debug build can rehearse this before anything is published:
`GLINT_UPDATE_FROM` points the check at another address, such as a folder
served on localhost, and `GLINT_UPDATE_DRY` stops after the download has been
verified.

## Reporting bugs

Please include your Windows version (`winver`), display scaling, whether you
use more than one monitor, and the contents of `%APPDATA%\glint\glint.log` if
there is anything in it.
