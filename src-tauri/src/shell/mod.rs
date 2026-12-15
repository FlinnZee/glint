//! Everything that touches the Windows shell itself: the taskbar, the work area,
//! and the safety nets around them.

pub mod autostart;
pub mod backdrop;
pub mod guard;
pub mod sentinel;
pub mod taskbar;
pub mod workarea;

/// Puts the desktop back the way Windows had it. Safe to call from anywhere, any number
/// of times: quit, the tray menu, the panic hook, session end, the hotkey.
pub fn release_desktop() {
    workarea::release();
    taskbar::give_back();
}
