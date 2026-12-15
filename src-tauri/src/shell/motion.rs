//! Windows' own minimise and maximise animation.
//!
//! Glint's flight of a window into its dock icon and the system's animation would play
//! on top of each other, so the system's is switched off while ours is on. The change
//! is made for the running session only and is never written to the user's profile.
//! Like the taskbar, what was there before goes to a file first, so that every way out
//! (quit, hotkey, guard process, next start) can put it back.

use std::fs;

use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, ANIMATIONINFO, SPI_GETANIMATION, SPI_SETANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

use crate::config;

const NOTE: &str = "animation.json";

fn animated() -> Option<bool> {
    let mut info = ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: 0 };
    unsafe {
        SystemParametersInfoW(
            SPI_GETANIMATION,
            info.cbSize,
            Some(&mut info as *mut _ as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    Some(info.iMinAnimate != 0)
}

fn set(on: bool) {
    let mut info = ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: on as i32 };
    unsafe {
        // no update flags: not saved, not broadcast, gone at sign-out at the latest
        let _ = SystemParametersInfoW(
            SPI_SETANIMATION,
            info.cbSize,
            Some(&mut info as *mut _ as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
}

/// Switches the system animation off, if it is on.
pub fn take_over() {
    if fs::metadata(config::file(NOTE)).is_ok() {
        // already ours, from this run or a crashed one
        set(false);
        return;
    }
    if animated() == Some(true) {
        let _ = fs::create_dir_all(config::dir());
        if fs::write(config::file(NOTE), "{\"animated\":true}").is_ok() {
            set(false);
        }
    }
}

/// Puts the animation back if this program took it away. True when it did something.
pub fn give_back() -> bool {
    if fs::metadata(config::file(NOTE)).is_err() {
        return false;
    }
    set(true);
    let _ = fs::remove_file(config::file(NOTE));
    true
}
