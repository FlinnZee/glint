//! The watcher process.
//!
//! No hook inside a process survives "End task". So a second copy of the executable is
//! started with `--guard <pid>`, opens a handle to the dock and sleeps on it. When the
//! dock is gone, for whatever reason, it checks whether the taskbar was given back and
//! does it itself if not. It has no window and uses no CPU while waiting.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, CREATE_NO_WINDOW, DETACHED_PROCESS, INFINITE,
    PROCESS_SYNCHRONIZE,
};

use super::{motion, taskbar, workarea};
use crate::config;

pub const FLAG: &str = "--guard";

pub fn spawn() {
    let Ok(exe) = std::env::current_exe() else { return };
    let started = Command::new(exe)
        .arg(FLAG)
        .arg(std::process::id().to_string())
        .creation_flags(CREATE_NO_WINDOW.0 | DETACHED_PROCESS.0)
        .spawn();
    if let Err(err) = started {
        config::log(&format!("guard did not start: {err}"));
    }
}

pub fn run(pid: u32) {
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(process, INFINITE);
            let _ = CloseHandle(process);
        }
        // if the handle could not be opened the dock is already gone, same cleanup
    }
    workarea::remove_leftovers();
    motion::give_back();
    if taskbar::repair_leftovers() {
        config::log(&format!("guard: dock {pid} went away without restoring the taskbar, restored it"));
    }
}
