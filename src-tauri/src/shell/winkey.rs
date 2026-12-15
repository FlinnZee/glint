//! The Windows key opens the launcher.
//!
//! Windows keeps that key for itself and offers no hotkey for "Win on its own", so this
//! takes a low level keyboard hook. The hook looks at one thing: whether a Windows key
//! went down and came up again with nothing in between. No key is kept, logged or held
//! back. Win+E, Win+L and every other shortcut go through untouched.
//!
//! Start is kept from opening the way keyboard tools have long done it: right before
//! the key comes up, the system is shown a key press that means nothing, so what it
//! sees is a shortcut and not a lone Windows key.
//!
//! The hook is only installed while the setting is on.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_APP,
    WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

/// Not assigned to anything, on any keyboard.
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
const WM_PRESSED: u32 = WM_APP + 1;

static WANTED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// The Windows key that is down right now, 0 for neither.
static HELD: AtomicU32 = AtomicU32::new(0);
static ALONE: AtomicBool = AtomicBool::new(false);
static PRESSED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// `pressed` runs on the hook's thread each time the key was tapped on its own.
pub fn start(pressed: impl Fn() + Send + Sync + 'static) {
    let _ = PRESSED.set(Box::new(pressed));
}

pub fn set_enabled(on: bool) {
    WANTED.store(on, Ordering::SeqCst);
    if on {
        spawn();
    } else {
        let thread = THREAD.load(Ordering::SeqCst);
        if thread != 0 {
            unsafe {
                let _ = PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// While something fullscreen is in front the key is left alone. Games have their own
/// ideas about it.
pub fn pause(on: bool) {
    PAUSED.store(on, Ordering::SeqCst);
}

fn spawn() {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    if std::thread::Builder::new().name("glint-keys".into()).spawn(run).is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        crate::config::log("could not start the keyboard thread");
    }
}

fn key(code: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    }
}

fn is_down(code: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(code.0 as i32) < 0 }
}

/// Looks at one key event. Nothing is ever held back, the key goes on its way.
fn on_key(code: u32, down: bool) {
    let windows_key = code == VK_LWIN.0 as u32 || code == VK_RWIN.0 as u32;
    if down {
        if !windows_key {
            ALONE.store(false, Ordering::SeqCst);
        } else if HELD.swap(code, Ordering::SeqCst) != code {
            // a fresh press, not the repeats that follow while it is held.
            // Ctrl+Win and friends are shortcuts even if the other key came first.
            let modified = is_down(VK_CONTROL) || is_down(VK_MENU) || is_down(VK_SHIFT);
            ALONE.store(!modified, Ordering::SeqCst);
        }
        return;
    }

    if !windows_key || HELD.swap(0, Ordering::SeqCst) != code {
        return;
    }
    if !ALONE.swap(false, Ordering::SeqCst) {
        return;
    }

    // The system handles these two before it gets to the key-up we are looking at,
    // so by then the Windows key has been "used" and Start stays shut.
    let keys = [key(MASK, false), key(MASK, true)];
    let sent = unsafe { SendInput(&keys, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == keys.len() {
        unsafe {
            let _ = PostThreadMessageW(THREAD.load(Ordering::SeqCst), WM_PRESSED, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && !PAUSED.load(Ordering::SeqCst) {
        let event = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        // What we send ourselves, and what other tools send, is not the user's hand.
        // Debug builds take it anyway, so a script can drive the key.
        let injected = event.flags.0 & LLKHF_INJECTED.0 != 0 && !cfg!(debug_assertions);
        let down = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
        if !injected {
            on_key(event.vkCode, down);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

fn run() {
    unsafe {
        let mut message = MSG::default();
        // gives the thread its message queue, so a quit request cannot get lost
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);

        let module = GetModuleHandleW(None).ok().map(Into::into);
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module, 0) {
            Ok(installed) => {
                while WANTED.load(Ordering::SeqCst) && GetMessageW(&mut message, None, 0, 0).as_bool() {
                    if message.message == WM_PRESSED {
                        if let Some(pressed) = PRESSED.get() {
                            pressed();
                        }
                    }
                    DispatchMessageW(&message);
                }
                let _ = UnhookWindowsHookEx(installed);
            }
            Err(_) => {
                // not wanted any more, or this would be tried again and again
                WANTED.store(false, Ordering::SeqCst);
                crate::config::log("the keyboard hook was refused, the Windows key stays with Start");
            }
        }

        HELD.store(0, Ordering::SeqCst);
        THREAD.store(0, Ordering::SeqCst);
        RUNNING.store(false, Ordering::SeqCst);
    }
    // switched off and on again while this was winding down
    if WANTED.load(Ordering::SeqCst) && THREAD.load(Ordering::SeqCst) == 0 {
        spawn();
    }
}
