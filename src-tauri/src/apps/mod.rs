//! Apps as the dock sees them: what is pinned, what is running, what is installed.

pub mod catalog;
pub mod icons;
pub mod screentime;
pub mod watcher;
pub mod windows;

use serde::Serialize;
use ::windows::core::{w, PCWSTR};
use ::windows::Win32::UI::Shell::ShellExecuteW;
use ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::util::wide;

/// Prefix that turns an AppUserModelID into something ShellExecute and the icon
/// factory both understand.
pub const APPS_FOLDER: &str = "shell:AppsFolder\\";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    /// The window handle, as text so nothing gets rounded on the way through JSON.
    pub id: String,
    pub title: String,
    pub minimized: bool,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockApp {
    pub key: String,
    pub name: String,
    pub icon: String,
    pub launch: String,
    pub pinned: bool,
    pub active: bool,
    pub windows: Vec<WindowInfo>,
}

/// Opens an exe, a shortcut, a document or a `shell:` path. Shell thread only.
pub fn launch(target: &str) {
    let target = wide(target);
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(target.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}
