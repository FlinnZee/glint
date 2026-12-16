//! Top level windows: which of them are "apps" in the taskbar sense, who owns them,
//! and the handful of things the dock does to them.

use std::collections::HashMap;
use std::sync::Mutex;

use windows::core::{BOOL, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, PROPERTYKEY, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
    PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GWL_STYLE, GW_OWNER, SC_MINIMIZE,
    SW_RESTORE, WM_CLOSE, WM_SYSCOMMAND, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_THICKFRAME,
};

use crate::util::{from_wide, wide};

/// System.AppUserModel.ID
pub const PKEY_APP_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

#[derive(Debug, Clone)]
pub struct AppWindow {
    pub hwnd: isize,
    pub title: String,
    /// Full path of the program behind the window.
    pub exe: String,
    /// Only set for packaged apps, where the exe says nothing useful.
    pub app_id: Option<String>,
    pub minimized: bool,
}

impl AppWindow {
    pub fn key(&self) -> String {
        match &self.app_id {
            Some(id) => id.to_lowercase(),
            None => self.exe.to_lowercase(),
        }
    }
}

fn handle(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

pub fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn title_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        found.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// The AppUserModelID a window was tagged with, if any. Needs COM on the calling thread.
fn app_id_of(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let value = store.GetValue(&PKEY_APP_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let id = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const core::ffi::c_void));
        id.filter(|id| !id.is_empty())
    }
}

fn cloaked(hwnd: HWND) -> bool {
    let mut value = 0u32;
    let read = unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut value as *mut u32 as *mut core::ffi::c_void, 4)
    };
    read.is_ok() && value != 0
}

/// Roughly the rule Alt+Tab uses.
fn belongs_on_dock(hwnd: HWND, own_pid: u32) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let wants_button = ex & WS_EX_APPWINDOW.0 != 0;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && !wants_button {
            return false;
        }
        if ex & WS_EX_NOACTIVATE.0 != 0 && !wants_button {
            return false;
        }
        let owned = GetWindow(hwnd, GW_OWNER).map(|owner| !owner.is_invalid()).unwrap_or(false);
        if owned && !wants_button {
            return false;
        }
        // other virtual desktops, suspended Store apps
        if cloaked(hwnd) {
            return false;
        }
    }
    if pid_of(hwnd) == own_pid {
        return false;
    }
    !matches!(
        class_of(hwnd).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
    )
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HWND>);
    list.push(hwnd);
    true.into()
}

/// Every window that deserves a place on the dock, front to back.
pub fn list() -> Vec<AppWindow> {
    let mut all: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut Vec<HWND> as isize));
    }

    let own_pid = unsafe { GetCurrentProcessId() };
    let mut found = Vec::new();
    for hwnd in all {
        if !belongs_on_dock(hwnd, own_pid) {
            continue;
        }
        let title = title_of(hwnd);
        if title.is_empty() {
            continue;
        }
        let Some(exe) = exe_of(pid_of(hwnd)) else { continue };

        // Store apps all live in ApplicationFrameHost.exe. The id on the frame window
        // is the only thing that tells Calculator from Settings.
        let hosted = class_of(hwnd) == "ApplicationFrameWindow";
        let app_id = if hosted { app_id_of(hwnd) } else { None };
        if hosted && app_id.is_none() {
            continue;
        }

        found.push(AppWindow {
            hwnd: hwnd.0 as isize,
            title,
            exe,
            app_id,
            minimized: unsafe { IsIconic(hwnd).as_bool() },
        });
    }
    found
}

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn exists(raw: isize) -> bool {
    unsafe { IsWindow(Some(handle(raw))).as_bool() }
}

pub fn activate(raw: isize) {
    let hwnd = handle(raw);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

pub fn minimize(raw: isize) {
    // through the system menu rather than ShowWindow, so the window animates as usual
    unsafe {
        let _ = PostMessageW(Some(handle(raw)), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
    }
}

pub fn close(raw: isize) {
    unsafe {
        let _ = PostMessageW(Some(handle(raw)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// The monitor a window is on, as a rectangle on the desktop.
pub fn screen_of(raw: isize) -> Option<RECT> {
    unsafe {
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(handle(raw), MONITOR_DEFAULTTONEAREST), &mut info)
            .as_bool()
            .then_some(info.rcMonitor)
    }
}

/// True when the window covers its whole monitor: a game, a video, a presentation.
pub fn covers_screen(raw: isize) -> bool {
    if raw == 0 {
        return false;
    }
    let hwnd = handle(raw);
    if matches!(class_of(hwnd).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "") {
        return false;
    }
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return false;
        }
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return false;
        }
        let screen = info.rcMonitor;
        let covers = rect.left <= screen.left
            && rect.top <= screen.top
            && rect.right >= screen.right
            && rect.bottom >= screen.bottom;
        if !covers {
            return false;
        }
        // With the taskbar out of the way an ordinary maximised window reaches all four
        // edges too. What gives it away is that it still has its frame.
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let framed = style & WS_THICKFRAME.0 != 0 || style & WS_CAPTION.0 == WS_CAPTION.0;
        !(IsZoomed(hwnd).as_bool() && framed)
    }
}

static DESCRIPTIONS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// A readable name for a program: the description from its version resource, or the
/// file name when it has none.
pub fn display_name(exe: &str) -> String {
    let key = exe.to_lowercase();
    if let Ok(mut cache) = DESCRIPTIONS.lock() {
        let cache = cache.get_or_insert_with(HashMap::new);
        if let Some(name) = cache.get(&key) {
            return name.clone();
        }
        let name = file_description(exe).unwrap_or_else(|| file_stem(exe));
        cache.insert(key, name.clone());
        return name;
    }
    file_stem(exe)
}

fn file_stem(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn file_description(exe: &str) -> Option<String> {
    let path = wide(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, block.as_mut_ptr() as *mut core::ffi::c_void).ok()?;

        // which language the strings were written in
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let query = wide("\\VarFileInfo\\Translation");
        if !VerQueryValueW(block.as_ptr() as *const _, PCWSTR(query.as_ptr()), &mut ptr, &mut len).as_bool() || len < 4 {
            return None;
        }
        let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
        let query = wide(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", pair[0], pair[1]));
        if !VerQueryValueW(block.as_ptr() as *const _, PCWSTR(query.as_ptr()), &mut ptr, &mut len).as_bool() || len == 0 {
            return None;
        }
        let text = from_wide(std::slice::from_raw_parts(ptr as *const u16, len as usize));
        let text = text.trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}
