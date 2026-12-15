//! Lock, sleep, sign out, restart, shut down.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

fn shutdown(args: &[&str]) -> Result<(), String> {
    // shutdown.exe already holds the privilege this needs and shows the usual
    // "an app is preventing shutdown" screen when something has unsaved work
    Command::new("shutdown.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn run(action: &str) -> Result<(), String> {
    match action {
        "lock" => unsafe { LockWorkStation() }.map_err(|e| e.to_string()),
        "sleep" => {
            unsafe {
                let _ = SetSuspendState(false, false, false);
            }
            Ok(())
        }
        "signout" => shutdown(&["/l"]),
        "restart" => shutdown(&["/r", "/t", "0"]),
        "shutdown" => shutdown(&["/s", "/t", "0"]),
        other => Err(format!("unknown power action: {other}")),
    }
}
