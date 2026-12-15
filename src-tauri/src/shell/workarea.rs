//! Keeps maximised windows off the dock.
//!
//! With the taskbar on auto-hide the whole screen is work area, so a maximised window
//! would slide under the dock. Registering an appbar takes a band off the bottom edge
//! the documented way. The sentinel window is the appbar: the shell wants a window whose
//! thread pumps messages, and that thread exists anyway.

use std::fs;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

use super::sentinel;
use crate::config;

/// Physical pixels wanted at the bottom of the primary monitor, 0 for none.
static WANTED: AtomicI32 = AtomicI32::new(0);
static APPLIED: AtomicI32 = AtomicI32::new(0);
static REGISTERED: AtomicBool = AtomicBool::new(false);
static OWNER: AtomicIsize = AtomicIsize::new(0);

/// Anything taller than this is a bug somewhere else, not a dock.
const TALLEST: i32 = 220;

fn data(hwnd: isize) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: HWND(hwnd as *mut core::ffi::c_void),
        ..Default::default()
    }
}

/// Ask for a band of this many physical pixels. Applied on the sentinel thread.
pub fn request(thickness: i32) {
    let thickness = thickness.clamp(0, TALLEST);
    if WANTED.swap(thickness, Ordering::SeqCst) != thickness {
        sentinel::poke(sentinel::WM_SYNC_BAND);
    }
}

/// Sentinel thread only.
pub(super) fn sync(owner: HWND) {
    let wanted = WANTED.load(Ordering::SeqCst);
    let handle = owner.0 as isize;

    if wanted == 0 {
        release();
        return;
    }

    let mut bar = data(handle);
    if !REGISTERED.swap(true, Ordering::SeqCst) {
        bar.uCallbackMessage = sentinel::WM_APPBAR;
        unsafe {
            SHAppBarMessage(ABM_NEW, &mut bar);
        }
        OWNER.store(handle, Ordering::SeqCst);
        APPLIED.store(0, Ordering::SeqCst);
        let _ = fs::write(config::file("band.json"), handle.to_string());
    }

    if APPLIED.load(Ordering::SeqCst) == wanted {
        return;
    }

    let (width, height) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    bar.uEdge = ABE_BOTTOM;
    bar.rc = RECT { left: 0, top: height - wanted, right: width, bottom: height };
    unsafe {
        SHAppBarMessage(ABM_QUERYPOS, &mut bar);
        // the shell may have nudged the rect to clear another bar, keep our thickness
        bar.rc.top = bar.rc.bottom - wanted;
        SHAppBarMessage(ABM_SETPOS, &mut bar);
    }
    APPLIED.store(wanted, Ordering::SeqCst);
}

/// Hand the band back right now. No locks, fine to call from a panic hook.
pub fn release() {
    if REGISTERED.swap(false, Ordering::SeqCst) {
        let mut bar = data(OWNER.swap(0, Ordering::SeqCst));
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut bar);
        }
        APPLIED.store(0, Ordering::SeqCst);
    }
    let _ = fs::remove_file(config::file("band.json"));
}

/// A screen resolution change moved the bottom edge.
pub(super) fn screen_changed() {
    APPLIED.store(0, Ordering::SeqCst);
}

/// Explorer restarted and lost track of every appbar.
pub(super) fn shell_restarted() {
    REGISTERED.store(false, Ordering::SeqCst);
    APPLIED.store(0, Ordering::SeqCst);
}

/// For the guard and the next start: a dead process cannot remove its own appbar and
/// Explorer would keep the band reserved until logoff.
pub fn remove_leftovers() {
    let path = config::file("band.json");
    if let Some(handle) = fs::read_to_string(&path).ok().and_then(|t| t.trim().parse::<isize>().ok()) {
        let mut bar = data(handle);
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut bar);
        }
    }
    let _ = fs::remove_file(path);
}
