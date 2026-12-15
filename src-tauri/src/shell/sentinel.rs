//! A tiny invisible window with its own thread and message loop.
//!
//! It owns the things that have to keep working when the UI does not: the restore
//! hotkey, logoff and shutdown, Explorer restarting, and the appbar that reserves the
//! dock's strip of the screen. It also listens for foreground changes, because by the
//! time a click reaches the dock, the dock is the foreground window and the app the
//! user was actually in is no longer discoverable.

use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};
use windows::Win32::UI::Shell::ABN_POSCHANGED;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetMessageW, GetSystemMetrics,
    GetWindowThreadProcessId,
    IsWindow, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetLayeredWindowAttributes, SetTimer, ShowWindow,
    TranslateMessage, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZESTART, LWA_ALPHA, MSG, SM_CYSCREEN, SPI_SETWORKAREA,
    SW_SHOWNOACTIVATE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLOSE,
    WM_DEVICECHANGE, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_HOTKEY, WM_QUERYENDSESSION, WM_SETTINGCHANGE,
    WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::{taskbar, workarea};

pub const WM_SYNC_BAND: u32 = WM_APP + 1;
pub const WM_APPBAR: u32 = WM_APP + 2;

const DBT_DEVICEARRIVAL: usize = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;

const CLASS: PCWSTR = w!("GlintSentinel");
const HOTKEY_RESTORE: i32 = 0x474C; // "GL"
const TICK: usize = 1;

#[derive(Debug, Clone, Copy)]
pub enum Signal {
    /// Ctrl+Alt+Shift+T, or something asked the process to close.
    Restore,
    SessionEnding,
    ShellRestarted,
    ScreenChanged,
    /// Another program's window came to the front.
    Foreground,
    /// A drive was plugged in or taken out.
    Drives,
    /// This window is on its way down to the dock.
    Minimised(isize),
}

type Handler = Box<dyn Fn(Signal) + Send + Sync>;

static HANDLER: OnceLock<Handler> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static LAST_FOREIGN: AtomicIsize = AtomicIsize::new(0);
/// Until when a "taskbar created" broadcast is our own doing, in system uptime.
static OWN_CALL: AtomicU64 = AtomicU64::new(0);

/// The tray relay is about to send the broadcast Explorer sends after a restart. The
/// next one to arrive is that one and no reason to rebuild anything.
pub fn expect_own_call() {
    OWN_CALL.store(unsafe { GetTickCount64() } + 3000, Ordering::SeqCst);
}

fn tell(signal: Signal) {
    if let Some(handler) = HANDLER.get() {
        handler(signal);
    }
}

/// The window that had focus before the user reached for the dock.
pub fn last_foreign_window() -> isize {
    LAST_FOREIGN.load(Ordering::SeqCst)
}

/// Remembers `hwnd` as that window, unless it is one of ours. The foreground hook only
/// reports changes, so a window that was in front all along would otherwise be unknown.
pub fn note_foreground(hwnd: HWND) {
    let mut owner = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut owner));
    }
    if !hwnd.is_invalid() && owner != 0 && owner != std::process::id() {
        LAST_FOREIGN.store(hwnd.0 as isize, Ordering::SeqCst);
    }
}

/// Post a message to the sentinel from any thread. Quietly does nothing before it is up.
pub fn poke(message: u32) {
    let hwnd = WINDOW.load(Ordering::SeqCst);
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut core::ffi::c_void)), message, WPARAM(0), LPARAM(0));
        }
    }
}

/// Asks a dock in another process to restore the taskbar and quit, then waits until its
/// sentinel is gone or `patience` runs out.
pub fn ask_to_quit(patience: Duration) {
    unsafe {
        let Ok(other) = FindWindowW(CLASS, None) else { return };
        if other.is_invalid() {
            return;
        }
        let _ = PostMessageW(Some(other), WM_CLOSE, WPARAM(0), LPARAM(0));
        let deadline = Instant::now() + patience;
        while Instant::now() < deadline && IsWindow(Some(other)).as_bool() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

unsafe extern "system" fn foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // WINEVENT_SKIPOWNPROCESS: this only ever sees other programs
    if !hwnd.is_invalid() {
        LAST_FOREIGN.store(hwnd.0 as isize, Ordering::SeqCst);
        tell(Signal::Foreground);
    }
}

unsafe extern "system" fn minimise_started(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    // 0 is the window itself, as opposed to a caret or a scroll bar inside it
    if !hwnd.is_invalid() && object == 0 {
        tell(Signal::Minimised(hwnd.0 as isize));
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_HOTKEY if wparam.0 as i32 == HOTKEY_RESTORE => {
            tell(Signal::Restore);
            LRESULT(0)
        }
        // never stand in the way of a shutdown
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                tell(Signal::SessionEnding);
            }
            LRESULT(0)
        }
        // a polite `taskkill` closes every top level window, treat it as "please quit"
        WM_CLOSE => {
            tell(Signal::Restore);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            workarea::screen_changed();
            workarea::sync(hwnd);
            tell(Signal::ScreenChanged);
            LRESULT(0)
        }
        // Another appbar came or went, or ours was accepted. The dock should not have
        // moved, but it costs nothing to make sure.
        WM_SETTINGCHANGE if wparam.0 as u32 == SPI_SETWORKAREA.0 => {
            // Explorer tends to show the taskbar again while it re-lays the desktop
            taskbar::keep_hidden();
            tell(Signal::ScreenChanged);
            LRESULT(0)
        }
        WM_SYNC_BAND => {
            workarea::sync(hwnd);
            LRESULT(0)
        }
        WM_DEVICECHANGE => {
            if matches!(wparam.0, DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE) {
                tell(Signal::Drives);
            }
            // TRUE: no objection to whatever is being asked
            LRESULT(1)
        }
        WM_APPBAR => {
            if wparam.0 as u32 == ABN_POSCHANGED {
                // not from inside the shell's own call, do it on the next turn of the loop
                workarea::screen_changed();
                let _ = PostMessageW(Some(hwnd), WM_SYNC_BAND, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TICK => {
            taskbar::keep_hidden();
            LRESULT(0)
        }
        other if other != 0 && other == TASKBAR_CREATED.load(Ordering::SeqCst) => {
            if OWN_CALL.swap(0, Ordering::SeqCst) > GetTickCount64() {
                return LRESULT(0);
            }
            taskbar::shell_restarted();
            workarea::shell_restarted();
            workarea::sync(hwnd);
            tell(Signal::ShellRestarted);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn create_window() -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        // One fully transparent pixel in the bottom left corner. It has to exist as a
        // real top level window: message-only windows get neither the TaskbarCreated
        // broadcast nor the end-of-session messages, and cannot be appbars.
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            CLASS,
            w!("Glint"),
            WS_POPUP,
            0,
            GetSystemMetrics(SM_CYSCREEN) - 1,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .ok()?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        Some(hwnd)
    }
}

fn run() {
    let Some(hwnd) = create_window() else {
        crate::config::log("sentinel window could not be created, no hotkey and no reserved space");
        return;
    };
    WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);

    unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::SeqCst);

        let modifiers = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
        if RegisterHotKey(Some(hwnd), HOTKEY_RESTORE, modifiers, 'T' as u32).is_err() {
            crate::config::log("Ctrl+Alt+Shift+T is taken by another program");
        }

        let _hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        let _minimise_hook = SetWinEventHook(
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZESTART,
            None,
            Some(minimise_started),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );

        SetTimer(Some(hwnd), TICK, 500, None);

        // whatever was asked for before this thread was up
        workarea::sync(hwnd);

        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_RESTORE);
    }
}

pub fn start<F: Fn(Signal) + Send + Sync + 'static>(handler: F) {
    if HANDLER.set(Box::new(handler)).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("glint-sentinel".into()).spawn(run);
}
