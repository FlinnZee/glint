# Security

## What Glint does on your machine

A taskbar replacement touches more of the system than most small apps, so here
is the whole list.

- **Taskbar.** Switches the Windows taskbar to auto-hide and hides its windows.
  Nothing in Explorer is patched, injected into or terminated. The previous
  state is saved to `%APPDATA%\glint\taskbar.json` and put back on exit.
- **Other windows.** Reads titles, owning executables and icons of open windows
  to draw the dock. Activates, minimises or asks them to close when you click.
- **Installed apps.** Reads the shell's Apps folder (what the Start menu shows).
- **System controls.** Volume through Core Audio, brightness through the
  display driver or DDC/CI, Bluetooth radio state, the name and strength of the
  current network, battery level, CPU and memory load.
- **Media.** Title, artist and cover of what is playing, through the same
  system media session Windows uses for its own flyout.
- **Registry.** One value, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Glint`,
  and only while "Start with Windows" is switched on.
- **Files.** Settings, a small log and the two state files in `%APPDATA%\glint`.

What it does not do:

- No network access of any kind. No telemetry, no update check, no crash upload.
- No screen capture. The blur is done by the Windows compositor; Glint never
  receives the pixels behind the dock.
- No keyboard or mouse hooks. The only hotkey is a normal registered one,
  `Ctrl+Alt+Shift+T`.
- No administrator rights. The installer is per-user.

## Builds are not signed

The installer is not code signed, so SmartScreen will warn on first run. Check
the SHA-256 on the release page against the file you downloaded, or build from
source: it is a `npm install` and one command.

## Reporting a problem

If you find something that looks like a vulnerability, please do not open a
public issue. Use GitHub's
[private vulnerability reporting](https://github.com/FlinnZee/glint/security/advisories/new)
instead. I will answer as soon as I can, and credit you in the fix unless you
would rather stay anonymous.
