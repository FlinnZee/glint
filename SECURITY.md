# Security

## What Glint does on your machine

A taskbar replacement touches more of the system than most small apps, so here
is the whole list. Where something only happens while a setting is on, it says
so.

### Always

- **Taskbar.** Switches the Windows taskbar to auto-hide and hides its windows.
  Nothing in Explorer is patched, injected into or terminated. The previous
  state is saved to `%APPDATA%\glint\taskbar.json` and put back on exit.
- **Other windows.** Reads titles, owning executables and icons of open windows
  to draw the dock, and is told by Windows which one comes to the front or is
  minimised. Activates, minimises or asks them to close when you click.
- **Installed apps.** Reads the shell's Apps folder (what the Start menu shows).
- **System controls.** Volume through Core Audio, brightness through the
  display driver or DDC/CI, Bluetooth radio state, the name and strength of the
  current network, battery level, CPU and memory load.
- **Media.** Title, artist and cover of what is playing, through the same
  system media session Windows uses for its own flyout.
- **Files.** Settings, a small log and a few state files in `%APPDATA%\glint`.
  A picture you choose for the start button is copied there too.

### Only while the setting or widget is on

- **Windows key** (on by default). A low level keyboard hook that looks at one
  thing: whether a Windows key went down and came up with nothing in between.
  No key is recorded, kept or held back, and Win shortcuts pass through.
- **Background apps widget** (on by default). An invisible window with the
  taskbar's class name receives the messages programs send to put an icon in
  the notification area, passes each one on to the real taskbar unchanged and
  notes the icon, its tooltip and where its clicks go. Nothing is read out of
  another process. The window goes away with the widget.
- **Window previews** (on by default). The compositor paints live thumbnails of
  windows into a transparent window of Glint's. Glint holds a handle to each
  thumbnail and never the pixels.
- **Update check** (on by default). Once a day Glint downloads
  `latest.json` from this repository's newest release on GitHub. GitHub sees
  the request and nothing about you is put into it. An update is downloaded
  only when you press the button, and it is run only if its signature matches
  the public key built into the version you have.
- **Weather widget** (asks for nothing until you set a place). Searching for a
  town sends what you type and the interface language to Open-Meteo's
  geocoding service. After that, the coordinates of the place you picked are
  sent to Open-Meteo for the forecast, about every twenty minutes while the
  widget is on the dock.
- **Clipboard widget.** While it is on the dock Glint is told when the
  clipboard changes and keeps the last 30 texts and 6 pictures in memory. They
  are gone when Glint quits and are never written to disk. Anything a program
  marks as private, the way password managers do, is skipped.
- **Screen time widget.** Adds up how long each app was in front, per day, for
  seven days, in `%APPDATA%\glint\screentime.json`. Nothing finer than "this
  app, this many minutes, that day". The panel has a button that forgets it.
- **USB drives widget.** Lists removable drives and asks Windows to remove one
  safely when you click. Windows refuses if a file is still open.
- **Liquid glass.** The one mode in which Glint reads the screen. About thirty
  times a second it copies the part of the primary monitor that lies under the
  dock and its open panel, at half size, to draw the refraction. One picture
  is held in memory until the next replaces it. It is not saved and not sent.
  To keep the dock out of its own picture its windows are excluded from screen
  capture, which also keeps it out of screenshots and recordings.
- **Fly into the dock when minimised.** Switches off Windows' own minimise and
  maximise animation while it is on and puts it back when it is off or Glint
  quits.
- **Start with Windows.** One registry value,
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Glint`.

### Never

- No telemetry, no crash upload, no account, no advertising identifiers.
- No screen reading outside liquid glass. Blur is done by the Windows
  compositor; Glint never receives the pixels behind the dock.
- No mouse hook, and no keyboard hook beyond the one for the Windows key. The
  restore hotkey `Ctrl+Alt+Shift+T` is a normal registered hotkey.
- No administrator rights. The installer is per-user.

## Builds and updates

The installer is not code signed, so SmartScreen will warn on first run. Check
the SHA-256 on the release page against the file you downloaded, or build from
source: it is a `npm install` and one command.

Updates are signed with a separate key that only the maintainer holds. Each
release carries the signature next to the installer, and the updater refuses a
download that does not match. That protects an update on its way to you. It
does not replace code signing and it says nothing about the first install.

## Reporting a problem

If you find something that looks like a vulnerability, please do not open a
public issue. Use GitHub's
[private vulnerability reporting](https://github.com/FlinnZee/glint/security/advisories/new)
instead. I will answer as soon as I can, and credit you in the fix unless you
would rather stay anonymous.
