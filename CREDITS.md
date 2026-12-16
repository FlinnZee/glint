# Credits

Glint is made by **DRV0iD (NiMAA)**.

## Inspiration

Two projects made me want to build this, and both are worth your time:

- **[Glass Dock](https://github.com/Nixouuu/glass-dock)** by nixouuu. The
  centered pill, the control center one click away, and the general idea that
  the bottom of a Windows desktop can look this good.
- **[Lucent](https://github.com/Ayoub-Yone/Lucent)** by Ayoub-Yone. The
  full-width widget bar, and above all the care it takes to never leave you
  without a taskbar. Glint's guard process and restore hotkey exist because
  Lucent showed that this problem deserves more than one safety net.

Glint is its own implementation. It shares no source code, artwork or assets
with either project, and it takes a different road in a few places (the blur
is drawn by the Windows compositor instead of by capturing the screen, for
one). If you like Glint, go and star those two as well.

## Data

Weather comes from [Open-Meteo](https://open-meteo.com), which offers it
without a key or an account, under CC BY 4.0.

## Built with

| | |
|---|---|
| [Tauri](https://tauri.app) | window, webview, installer and updater |
| [Svelte](https://svelte.dev) | the interface |
| [windows-rs](https://github.com/microsoft/windows-rs) | every call into Windows |
| [Vite](https://vite.dev) | front end build |
| [serde](https://serde.rs), [tokio](https://tokio.rs), [png](https://github.com/image-rs/image-png), [base64](https://github.com/marshallpierce/rust-base64) | the usual suspects |

The interface uses Segoe UI Variable, which ships with Windows. The icons in
the dock chrome are drawn by hand for this project. App icons shown at run time
belong to their respective apps and are read from your own system; none are
bundled.
