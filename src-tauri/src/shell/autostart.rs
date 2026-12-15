//! "Start with Windows": one value under the current user's Run key, nothing machine wide.

use windows::core::w;
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

use crate::util::wide;

pub fn set(enabled: bool) {
    let run = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = w!("Glint");
    unsafe {
        if enabled {
            let Ok(exe) = std::env::current_exe() else { return };
            let command = wide(&format!("\"{}\"", exe.display()));
            let bytes = (command.len() * 2) as u32;
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                run,
                name,
                REG_SZ.0,
                Some(command.as_ptr() as *const core::ffi::c_void),
                bytes,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, run, name);
        }
    }
}
