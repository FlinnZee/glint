//! Standing in for the Windows taskbar without damaging it.
//!
//! Nothing is patched or killed. The taskbar is switched to auto-hide, so it hands its
//! strip of the work area back, and then its windows are hidden. What it looked like
//! before goes to `taskbar.json` first. As long as that file exists, somebody still owes
//! the user a taskbar: this process on the way out, the guard if we get killed, or the
//! next start if the whole machine went down.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetSystemMetrics, GetWindowRect, GetWindowTextW, IsWindowVisible, ShowWindow,
    SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOWNA,
};

use super::tray;
use crate::config;

#[derive(Serialize, Deserialize)]
struct Before {
    autohide: bool,
}

static TAKEN_OVER: AtomicBool = AtomicBool::new(false);
/// Set once the process is on its way out. After that nothing may hide the taskbar again.
static LEAVING: AtomicBool = AtomicBool::new(false);

fn remembered() -> Option<Before> {
    let text = fs::read_to_string(config::file("taskbar.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn remember(before: &Before) {
    let _ = fs::create_dir_all(config::dir());
    if let Ok(json) = serde_json::to_string(before) {
        let _ = fs::write(config::file("taskbar.json"), json);
    }
}

fn forget() {
    let _ = fs::remove_file(config::file("taskbar.json"));
}

/// Explorer's main taskbar. Glint may own a window of the same class in front of it
/// (see `tray`), in this process or in the one a guard is watching, so the first hit is
/// not always the right one.
pub fn main_bar() -> Option<HWND> {
    let mut after: Option<HWND> = None;
    for _ in 0..8 {
        let bar = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), None) }.ok()?;
        if bar.is_invalid() {
            return None;
        }
        let mut title = [0u16; 64];
        let length = unsafe { GetWindowTextW(bar, &mut title) }.max(0) as usize;
        if String::from_utf16_lossy(&title[..length]) != tray::TITLE {
            return Some(bar);
        }
        after = Some(bar);
    }
    None
}

/// The main taskbar, then one per extra monitor.
fn bars() -> Vec<HWND> {
    let mut found = Vec::new();
    unsafe {
        if let Some(main) = main_bar() {
            found.push(main);
        }
        let mut after: Option<HWND> = None;
        // a monitor count nobody has, just so a misbehaving shell cannot spin us forever
        for _ in 0..32 {
            match FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) {
                Ok(bar) if !bar.is_invalid() => {
                    found.push(bar);
                    after = Some(bar);
                }
                _ => break,
            }
        }
    }
    found
}

fn appbar_data() -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: bars().first().copied().unwrap_or_default(),
        ..Default::default()
    }
}

fn state() -> u32 {
    let mut data = appbar_data();
    unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) as u32 }
}

fn set_autohide(on: bool) {
    let current = state();
    if (current & ABS_AUTOHIDE != 0) == on {
        // every ABM_SETSTATE makes Explorer re-lay the desktop, so skip the pointless ones
        return;
    }
    let mut data = appbar_data();
    let wanted = if on { ABS_AUTOHIDE } else { 0 } | (current & ABS_ALWAYSONTOP);
    data.lParam = LPARAM(wanted as isize);
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut data);
    }
}

fn show_all() {
    for bar in bars() {
        unsafe {
            let _ = ShowWindow(bar, SW_SHOWNA);
        }
    }
}

fn hide_all() {
    for bar in bars() {
        unsafe {
            if IsWindowVisible(bar).as_bool() {
                let _ = ShowWindow(bar, SW_HIDE);
            }
        }
    }
}

/// How many pixels of the primary monitor's bottom edge the Windows taskbar is using
/// right now. Zero while it is hidden, auto-hidden, or docked to another edge.
pub fn height_at_bottom() -> i32 {
    if TAKEN_OVER.load(Ordering::SeqCst) || state() & ABS_AUTOHIDE != 0 {
        return 0;
    }
    let Some(main) = bars().first().copied() else { return 0 };
    unsafe {
        let mut rect = RECT::default();
        if !IsWindowVisible(main).as_bool() || GetWindowRect(main, &mut rect).is_err() {
            return 0;
        }
        let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let along_bottom = rect.right - rect.left >= width && rect.bottom >= height && rect.top > height / 2;
        if along_bottom {
            height - rect.top
        } else {
            0
        }
    }
}

/// Hide the taskbar. Does nothing once the process has started to quit.
pub fn take_over() {
    if LEAVING.load(Ordering::SeqCst) {
        return;
    }
    if bars().is_empty() {
        // Explorer is not up (yet). The sentinel calls again when it announces itself.
        return;
    }
    if remembered().is_none() {
        remember(&Before { autohide: state() & ABS_AUTOHIDE != 0 });
    }
    TAKEN_OVER.store(true, Ordering::SeqCst);
    set_autohide(true);
    hide_all();
}

/// Bring the taskbar back exactly as it was. Idempotent.
pub fn give_back() {
    TAKEN_OVER.store(false, Ordering::SeqCst);
    show_all();
    if let Some(before) = remembered() {
        set_autohide(before.autohide);
        // With no Explorer there is nobody to receive the state, so the file stays and
        // the next start finishes the job.
        if !bars().is_empty() {
            forget();
        }
    }
}

/// Called on the way out of the process, before `give_back`.
pub fn leaving() {
    LEAVING.store(true, Ordering::SeqCst);
}

/// Windows likes to show the taskbar again when Start opens or the shell restarts.
pub fn keep_hidden() {
    if TAKEN_OVER.load(Ordering::SeqCst) && !LEAVING.load(Ordering::SeqCst) {
        hide_all();
    }
}

/// Explorer restarted and built a brand new taskbar.
pub fn shell_restarted() {
    if TAKEN_OVER.load(Ordering::SeqCst) {
        take_over();
    }
}

/// A state file with no owner means an earlier run never got to clean up.
pub fn repair_leftovers() -> bool {
    if remembered().is_none() {
        return false;
    }
    give_back();
    true
}
