//! Everything that touches the Windows shell itself: the taskbar, the work area,
//! and the safety nets around them.

pub mod autostart;
pub mod backdrop;
pub mod guard;
pub mod lens;
pub mod motion;
pub mod sentinel;
pub mod taskbar;
pub mod thumbs;
pub mod tray;
pub mod winkey;
pub mod workarea;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{SC_KEYMENU, WM_SYSCOMMAND};

/// Puts the desktop back the way Windows had it. Safe to call from anywhere, any number
/// of times: quit, the tray menu, the panic hook, session end, the hotkey.
pub fn release_desktop() {
    tray::set_enabled(false);
    workarea::release();
    taskbar::give_back();
    motion::give_back();
}

unsafe extern "system" fn drop_key_menu(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // the low four bits of the command are for the system's own use
    if message == WM_SYSCOMMAND && (wparam.0 & 0xFFF0) == SC_KEYMENU as usize {
        return LRESULT(0);
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

/// Alt on its own asks a window for its menu. Ours have none, and Windows would wait in
/// its menu loop for the next key while nothing else in the app gets a turn. Call this
/// on the thread that owns the window.
pub fn ignore_menu_key(hwnd: HWND) {
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(drop_key_menu), 1, 0);
    }
}
