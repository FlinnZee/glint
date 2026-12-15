//! The notification area, kept within reach while the taskbar is hidden.
//!
//! Windows 11 offers no way to ask which programs have an icon in the corner of the
//! taskbar, let alone to click one. What it does have is the way those icons get there:
//! `Shell_NotifyIcon` looks up the first window of class `Shell_TrayWnd` and sends it a
//! `WM_COPYDATA` describing the icon. So while Glint stands in for the taskbar it keeps
//! an invisible window of that class in front of Explorer's. Every message that arrives
//! is handed on to the real taskbar and Explorer's answer is handed back, which leaves
//! the Windows tray exactly as it would be without us. On the way past, the icon, its
//! tooltip and the message its owner wants for clicks are written down.
//!
//! Nothing is read out of another process. The data is what each program chose to send.
//!
//! Icons that were there before Glint started have to be learned too. Explorer has a
//! way of asking for them: after a restart it broadcasts "TaskbarCreated" and every
//! program puts its icon up again. The relay sends the same broadcast once, and for a
//! few seconds afterwards it answers the way a taskbar that has just started would,
//! without ever taking an icon away from the real one (see `relay_data`).
//!
//! Rules this window lives by:
//!   * it exists only while the setting is on and Explorer's taskbar exists
//!   * when Explorer goes away it is destroyed at once, so that a restarting shell never
//!     meets a taskbar that is not its own
//!   * it can not be made visible, whoever asks
//!   * its thread does nothing else, and gives up on a taskbar that does not answer
//!   * it dies with the process, and Explorer's window is the first of its class again

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{GetCurrentThreadId, OpenProcess, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CopyIcon, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos, GetWindowRect,
    GetWindowThreadProcessId, InSendMessage, IsWindow, MsgWaitForMultipleObjects, PeekMessageW, PostMessageW,
    PostThreadMessageW, RegisterClassW, RegisterWindowMessageW, SendMessageTimeoutW, SendNotifyMessageW,
    SetLayeredWindowAttributes, SetWindowPos, HICON, HWND_BROADCAST, HWND_TOPMOST, LWA_ALPHA, MSG, MSGFLT_ALLOW,
    PM_REMOVE, QS_ALLINPUT, SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, WINDOWPOS, WM_COMMAND, WM_CONTEXTMENU, WM_COPYDATA, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_NULL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_USER, WM_WINDOWPOSCHANGING, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::{sentinel, taskbar};
use crate::apps::icons;
use crate::config;

const CLASS: PCWSTR = w!("Shell_TrayWnd");
/// How the stand-in is told apart from the real thing, by us and by the guard process.
pub const TITLE: &str = "Glint tray relay";

// What `Shell_NotifyIcon` puts on the wire. The layout is the same for 32 and 64 bit
// senders: handles travel as 32 bit numbers.
const KIND_ICON: usize = 1;
const SIGNATURE: u32 = 0x3475_3423;
const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SET_VERSION: u32 = 4;
const HAS_MESSAGE: u32 = 0x01;
const HAS_ICON: u32 = 0x02;
const HAS_TIP: u32 = 0x04;
const HAS_STATE: u32 = 0x08;
const HAS_GUID: u32 = 0x20;
/// Asks for the standard tooltip, which only programs using the newer callback style do.
const SHOWS_TIP: u32 = 0x80;
const STATE_HIDDEN: u32 = 0x01;
/// The first event of the newer callback style, where the position rides in `wparam`.
const SELECTED: u32 = WM_USER;

static WANTED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
static RELAY: AtomicIsize = AtomicIsize::new(0);
static REAL: AtomicIsize = AtomicIsize::new(0);
static NEXT: AtomicU32 = AtomicU32::new(1);
static ICONS: Mutex<Vec<Icon>> = Mutex::new(Vec::new());
/// Until when programs are answering our call to announce themselves, in system uptime.
static ASKING_UNTIL: AtomicU64 = AtomicU64::new(0);
/// Icons whose first change was turned away during that time. Once each, never twice.
static TURNED_AWAY: Mutex<Vec<Key>> = Mutex::new(Vec::new());

/// What makes two messages be about the same icon: its identifier if it has one,
/// otherwise the window that owns it and the number that window gave it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    Guid([u8; 16]),
    Number(isize, u32),
}

fn handle(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

struct Icon {
    id: u32,
    owner: isize,
    uid: u32,
    guid: Option<[u8; 16]>,
    callback: u32,
    /// The callback style the program asked for, once it has said so.
    version: Option<u32>,
    /// Set when the program gave itself away as a user of the newer style.
    modern: bool,
    tip: String,
    /// Our own copy of the icon, or zero.
    picture: isize,
    hidden: bool,
    /// The picture as a data URL, made when somebody first asks for it.
    drawn: Option<String>,
}

impl Icon {
    fn key(&self) -> Key {
        match self.guid {
            Some(guid) => Key::Guid(guid),
            None => Key::Number(self.owner, self.uid),
        }
    }

    /// Programs set the style after every add. One that was added before we were
    /// listening may never repeat it, so there is a second guess.
    fn style(&self) -> u32 {
        self.version.unwrap_or(if self.modern { 4 } else { 0 })
    }
}

/// One message about one icon, as it came in.
#[derive(Debug, PartialEq)]
struct Wire {
    message: u32,
    owner: isize,
    uid: u32,
    flags: u32,
    callback: u32,
    icon: isize,
    tip: String,
    state: u32,
    state_mask: u32,
    version: u32,
    guid: [u8; 16],
}

impl Wire {
    fn key(&self) -> Key {
        if self.flags & HAS_GUID != 0 {
            Key::Guid(self.guid)
        } else {
            Key::Number(self.owner, self.uid)
        }
    }
}

fn parse(bytes: &[u8]) -> Option<Wire> {
    let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if number(0)? != SIGNATURE {
        return None;
    }
    // the icon description starts after the two numbers of the envelope
    const BODY: usize = 8;
    let tip: Vec<u16> = bytes
        .get(BODY + 24..BODY + 280)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    Some(Wire {
        message: number(4)?,
        owner: number(BODY + 4)? as isize,
        uid: number(BODY + 8)?,
        flags: number(BODY + 12)?,
        callback: number(BODY + 16)?,
        icon: number(BODY + 20)? as isize,
        tip: String::from_utf16_lossy(&tip),
        // older senders stop after the tooltip
        state: number(BODY + 280).unwrap_or(0),
        state_mask: number(BODY + 284).unwrap_or(0),
        version: number(BODY + 800).unwrap_or(0),
        guid: bytes.get(BODY + 936..BODY + 952).and_then(|raw| raw.try_into().ok()).unwrap_or([0; 16]),
    })
}

/// Brings the list up to date with one message. `copy` is our own copy of the icon in
/// it, if it carried one. Returns the copies that are no longer needed.
fn apply(icons: &mut Vec<Icon>, wire: &Wire, copy: isize, accepted: bool) -> Vec<isize> {
    let by_guid = wire.flags & HAS_GUID != 0;
    let at = icons.iter().position(|icon| icon.key() == wire.key());

    let mut spare = Vec::new();
    match wire.message {
        DELETE => {
            if let Some(at) = at {
                spare.push(icons.remove(at).picture);
            }
            spare.push(copy);
        }
        SET_VERSION => {
            if let (Some(at), true) = (at, accepted) {
                icons[at].version = Some(wire.version);
            }
            spare.push(copy);
        }
        // An icon that is added twice is refused by the taskbar, and that is exactly what
        // happens when programs are asked to announce themselves again. So an add counts
        // whatever the answer was. A change only counts for an icon the taskbar knows.
        ADD | MODIFY if wire.message == ADD || accepted => {
            let at = at.unwrap_or_else(|| {
                icons.push(Icon {
                    id: NEXT.fetch_add(1, Ordering::SeqCst),
                    owner: wire.owner,
                    uid: wire.uid,
                    guid: by_guid.then_some(wire.guid),
                    callback: 0,
                    version: None,
                    modern: false,
                    tip: String::new(),
                    picture: 0,
                    hidden: false,
                    drawn: None,
                });
                icons.len() - 1
            });
            let icon = &mut icons[at];
            icon.owner = wire.owner;
            icon.uid = wire.uid;
            icon.modern |= wire.flags & SHOWS_TIP != 0;
            if wire.message == ADD && accepted {
                // a fresh add starts over with the old style until the program says otherwise
                icon.version = None;
            }
            if wire.flags & HAS_MESSAGE != 0 {
                icon.callback = wire.callback;
            }
            if wire.flags & HAS_TIP != 0 {
                icon.tip = wire.tip.clone();
            }
            if wire.flags & HAS_STATE != 0 && wire.state_mask & STATE_HIDDEN != 0 {
                icon.hidden = wire.state & STATE_HIDDEN != 0;
            }
            if wire.flags & HAS_ICON != 0 {
                spare.push(std::mem::replace(&mut icon.picture, copy));
                icon.drawn = None;
            } else {
                spare.push(copy);
            }
        }
        _ => spare.push(copy),
    }
    spare.retain(|picture| *picture != 0);
    spare
}

fn destroy(pictures: Vec<isize>) {
    for picture in pictures {
        unsafe {
            let _ = DestroyIcon(HICON(picture as *mut core::ffi::c_void));
        }
    }
}

fn note(wire: Wire, accepted: bool) {
    let copy = if wire.flags & HAS_ICON != 0 && wire.icon != 0 && wire.message != DELETE {
        // The sender may destroy its icon the moment this call returns. Icon handles are
        // valid across the whole session, so a copy can be taken from here.
        unsafe { CopyIcon(HICON(wire.icon as *mut core::ffi::c_void)).map(|icon| icon.0 as isize).unwrap_or(0) }
    } else {
        0
    };
    let spare = match ICONS.lock() {
        Ok(mut icons) => apply(&mut icons, &wire, copy, accepted),
        Err(_) => vec![copy],
    };
    destroy(spare);
}

fn forget_all() {
    let gone: Vec<isize> = match ICONS.lock() {
        Ok(mut icons) => icons.drain(..).map(|icon| icon.picture).filter(|picture| *picture != 0).collect(),
        Err(_) => Vec::new(),
    };
    destroy(gone);
}

/// Programs that crash never take their icon back.
fn drop_orphans() {
    let gone: Vec<isize> = match ICONS.lock() {
        Ok(mut icons) => {
            let (alive, dead): (Vec<Icon>, Vec<Icon>) =
                icons.drain(..).partition(|icon| unsafe { IsWindow(Some(handle(icon.owner))).as_bool() });
            *icons = alive;
            dead.into_iter().map(|icon| icon.picture).filter(|picture| *picture != 0).collect()
        }
        Err(_) => Vec::new(),
    };
    destroy(gone);
}

#[derive(Clone, Serialize)]
pub struct Shown {
    pub id: u32,
    pub tip: String,
    pub icon: Option<String>,
}

/// The icons a taskbar would show right now, oldest first.
pub fn list() -> Vec<Shown> {
    let Ok(mut icons) = ICONS.lock() else { return Vec::new() };
    icons
        .iter_mut()
        .filter(|icon| icon.picture != 0 && !icon.hidden)
        .map(|icon| {
            if icon.drawn.is_none() {
                icon.drawn = icons::from_handle(icon.picture);
            }
            Shown { id: icon.id, tip: icon.tip.clone(), icon: icon.drawn.clone() }
        })
        .collect()
}

/// True while the relay is up, which is when `list` means anything.
pub fn active() -> bool {
    RELAY.load(Ordering::SeqCst) != 0
}

#[derive(Clone, Copy, PartialEq)]
pub enum Press {
    Left,
    Right,
    Double,
}

/// The messages a taskbar sends for one press, as `(wparam, lparam)` pairs. Programs
/// that asked for the newer style get the position and find the event in the low half
/// of `lparam`; everybody else gets their own number back and the bare event.
fn messages(version: u32, uid: u32, press: Press, at: POINT) -> Vec<(usize, isize)> {
    let mut events = match press {
        Press::Left => vec![WM_LBUTTONDOWN, WM_LBUTTONUP],
        Press::Right => vec![WM_RBUTTONDOWN, WM_RBUTTONUP],
        Press::Double => vec![WM_LBUTTONDBLCLK, WM_LBUTTONUP],
    };
    if version >= 3 {
        match press {
            Press::Left => events.push(SELECTED),
            Press::Right => events.push(WM_CONTEXTMENU),
            Press::Double => {}
        }
    }
    events
        .into_iter()
        .map(|event| {
            if version >= 4 {
                let place = (at.x as u16 as usize) | ((at.y as u16 as usize) << 16);
                (place, ((event & 0xFFFF) | (uid << 16)) as i32 as isize)
            } else {
                (uid as usize, event as isize)
            }
        })
        .collect()
}

/// Tells the owner of an icon that it was clicked, the way the taskbar would.
pub fn press(id: u32, press: Press) {
    let target = ICONS.lock().ok().and_then(|icons| {
        icons.iter().find(|icon| icon.id == id).map(|icon| (icon.owner, icon.uid, icon.callback, icon.style()))
    });
    let Some((owner, uid, callback, version)) = target else { return };
    if callback == 0 {
        return;
    }
    unsafe {
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // most programs answer by opening a menu or a window, which needs the foreground
        let mut process = 0u32;
        GetWindowThreadProcessId(handle(owner), Some(&mut process));
        let _ = AllowSetForegroundWindow(process);
        for (wparam, lparam) in messages(version, uid, press, at) {
            let _ = PostMessageW(Some(handle(owner)), callback, WPARAM(wparam), LPARAM(lparam));
        }
    }
}

fn asking() -> bool {
    let now = unsafe { GetTickCount64() };
    now < ASKING_UNTIL.load(Ordering::SeqCst)
}

/// True the first time it is asked about an icon nobody has told us about yet.
fn turn_away_once(wire: &Wire) -> bool {
    let key = wire.key();
    if ICONS.lock().is_ok_and(|icons| icons.iter().any(|icon| icon.key() == key)) {
        return false;
    }
    let Ok(mut turned) = TURNED_AWAY.lock() else { return false };
    if turned.contains(&key) {
        return false;
    }
    turned.push(key);
    true
}

unsafe fn relay_data(sender: WPARAM, lparam: LPARAM) -> LRESULT {
    let real = handle(REAL.load(Ordering::SeqCst));
    let data = lparam.0 as *const COPYDATASTRUCT;
    let bytes: &[u8] = if !data.is_null() && (*data).dwData == KIND_ICON && !(*data).lpData.is_null() {
        std::slice::from_raw_parts((*data).lpData as *const u8, (*data).cbData as usize)
    } else {
        &[]
    };
    let wire = parse(bytes);
    let asking = asking();

    if let Some(wire) = &wire {
        // A taskbar that has only just started does not know this icon, and says so.
        // Careful programs answer that by adding the icon again, which is the one
        // message that tells everything about it. Nothing is lost if they do not: the
        // next change goes through as usual.
        if asking && wire.message == MODIFY && turn_away_once(wire) {
            return LRESULT(0);
        }
    }

    let mut answer = 0usize;
    let delivered = SendMessageTimeoutW(real, WM_COPYDATA, sender, lparam, SMTO_ABORTIFHUNG, 3000, Some(&mut answer));
    if delivered.0 == 0 {
        // the taskbar is not answering; the sender gets the refusal it would get anyway
        return LRESULT(0);
    }

    if let Some(wire) = wire {
        if asking && wire.message == ADD && answer == 0 {
            // Explorer still has the icon and refuses a second one. Many programs stop
            // there and never say which callback style they use. Handing Explorer the
            // same description as a change instead updates what it has, and the program
            // hears the "added" it would hear from a taskbar that had really restarted.
            let mut again = bytes.to_vec();
            again[4..8].copy_from_slice(&MODIFY.to_le_bytes());
            let packet = COPYDATASTRUCT {
                dwData: KIND_ICON,
                cbData: again.len() as u32,
                lpData: again.as_mut_ptr() as *mut core::ffi::c_void,
            };
            let mut second = 0usize;
            let packet = LPARAM(&packet as *const COPYDATASTRUCT as isize);
            SendMessageTimeoutW(real, WM_COPYDATA, sender, packet, SMTO_ABORTIFHUNG, 3000, Some(&mut second));
            answer = second;
        }
        note(wire, answer != 0);
    }
    LRESULT(answer as isize)
}

unsafe fn pass_on(message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let real = handle(REAL.load(Ordering::SeqCst));
    if InSendMessage().as_bool() {
        let mut answer = 0usize;
        SendMessageTimeoutW(real, message, wparam, lparam, SMTO_ABORTIFHUNG, 2000, Some(&mut answer));
        LRESULT(answer as isize)
    } else {
        let _ = PostMessageW(Some(real), message, wparam, lparam);
        LRESULT(0)
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_COPYDATA => relay_data(wparam, lparam),
        // commands and private messages meant for the taskbar, such as "show the desktop"
        WM_COMMAND | WM_USER..=0xBFFF => pass_on(message, wparam, lparam),
        WM_WINDOWPOSCHANGING => {
            // a tool that "brings the taskbar back" may pick this window by mistake
            let change = lparam.0 as *mut WINDOWPOS;
            if !change.is_null() {
                (*change).flags &= !SWP_SHOWWINDOW;
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn frame_of(hwnd: HWND) -> RECT {
    let mut frame = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut frame);
    }
    frame
}

fn create_window(real: HWND) -> Option<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        // Same place and size as the taskbar, for programs that ask the window where the
        // taskbar is. Never shown, and see-through and click-through if it ever was.
        let frame = frame_of(real);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            CLASS,
            w!("Glint tray relay"),
            WS_POPUP,
            frame.left,
            frame.top,
            frame.right - frame.left,
            frame.bottom - frame.top,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .ok()?;
        let _ = SetLayeredWindowAttributes(hwnd, Default::default(), 0, LWA_ALPHA);
        // the taskbar takes these from programs that run with fewer rights than we do
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
        Some(hwnd)
    }
}

/// `FindWindow` hands out the first window of a class in stacking order, so this has to
/// stay above the taskbar. It also follows the taskbar around.
fn keep_in_front(relay: HWND, real: HWND) {
    unsafe {
        if FindWindowW(CLASS, None).ok() != Some(relay) {
            let _ = SetWindowPos(relay, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        let (wanted, current) = (frame_of(real), frame_of(relay));
        if wanted != current {
            let (width, height) = (wanted.right - wanted.left, wanted.bottom - wanted.top);
            let _ = SetWindowPos(relay, None, wanted.left, wanted.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Asks every program to put its icon up again, the way Explorer does after a restart.
/// Icons that already exist are refused by the taskbar and stay as they are; what
/// matters is that the request passes through here.
fn ask_for_icons() {
    unsafe {
        let message = RegisterWindowMessageW(w!("TaskbarCreated"));
        if message != 0 {
            sentinel::expect_own_call();
            ASKING_UNTIL.store(GetTickCount64() + 6000, Ordering::SeqCst);
            let _ = SendNotifyMessageW(HWND_BROADCAST, message, WPARAM(0), LPARAM(0));
        }
    }
}

/// One life of the relay window: from finding a taskbar to losing it.
fn serve(real: HWND) {
    let Some(relay) = create_window(real) else {
        config::log("tray relay window could not be created");
        std::thread::sleep(Duration::from_secs(5));
        return;
    };
    let shell: Option<HANDLE> = unsafe {
        let mut process = 0u32;
        GetWindowThreadProcessId(real, Some(&mut process));
        OpenProcess(PROCESS_SYNCHRONIZE, false, process).ok()
    };
    REAL.store(real.0 as isize, Ordering::SeqCst);
    RELAY.store(relay.0 as isize, Ordering::SeqCst);

    let born = Instant::now();
    let mut asked = false;
    let mut message = MSG::default();
    let mut shell_gone = false;
    loop {
        let woke = unsafe {
            match shell {
                Some(shell) => MsgWaitForMultipleObjects(Some(&[shell]), false, 400, QS_ALLINPUT),
                None => MsgWaitForMultipleObjects(None, false, 400, QS_ALLINPUT),
            }
        };
        if shell.is_some() && woke == WAIT_OBJECT_0 {
            shell_gone = true;
            break;
        }
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            if !WANTED.load(Ordering::SeqCst) || !IsWindow(Some(real)).as_bool() {
                break;
            }
        }
        keep_in_front(relay, real);
        if !asked && born.elapsed() > Duration::from_millis(1200) {
            asked = true;
            ask_for_icons();
        }
        drop_orphans();
    }

    RELAY.store(0, Ordering::SeqCst);
    REAL.store(0, Ordering::SeqCst);
    unsafe {
        let _ = DestroyWindow(relay);
        if let Some(shell) = shell {
            let _ = CloseHandle(shell);
        }
    }
    forget_all();
    ASKING_UNTIL.store(0, Ordering::SeqCst);
    if let Ok(mut turned) = TURNED_AWAY.lock() {
        turned.clear();
    }
    if shell_gone {
        config::log("Explorer went away, tray relay stepped aside");
    }
}

fn run() {
    THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    while WANTED.load(Ordering::SeqCst) {
        match taskbar::main_bar() {
            Some(real) => {
                serve(real);
                if WANTED.load(Ordering::SeqCst) {
                    // The taskbar went away under us. Whatever comes next gets time to
                    // finish starting before anything steps in front of it again.
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
            None => std::thread::sleep(Duration::from_millis(800)),
        }
    }
    THREAD.store(0, Ordering::SeqCst);
    RUNNING.store(false, Ordering::SeqCst);
    // switched back on while this was winding down
    if WANTED.load(Ordering::SeqCst) {
        set_enabled(true);
    }
}

pub fn set_enabled(on: bool) {
    WANTED.store(on, Ordering::SeqCst);
    if on {
        if !RUNNING.swap(true, Ordering::SeqCst)
            && std::thread::Builder::new().name("glint-tray".into()).spawn(run).is_err()
        {
            RUNNING.store(false, Ordering::SeqCst);
            config::log("could not start the tray thread");
        }
    } else {
        let thread = THREAD.load(Ordering::SeqCst);
        if thread != 0 {
            // wake it so the window goes now and not at the next tick
            unsafe {
                let _ = PostThreadMessageW(thread, WM_NULL, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire_bytes(message: u32, owner: u32, uid: u32, flags: u32, callback: u32, icon: u32, tip: &str) -> Vec<u8> {
        let mut bytes = vec![0u8; 8 + 956];
        let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0, SIGNATURE);
        put(4, message);
        put(8, 956);
        put(12, owner);
        put(16, uid);
        put(20, flags);
        put(24, callback);
        put(28, icon);
        for (i, unit) in tip.encode_utf16().enumerate() {
            bytes[32 + i * 2..34 + i * 2].copy_from_slice(&unit.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn an_icon_message_is_read_field_by_field() {
        let bytes = wire_bytes(ADD, 0x2808B8, 77, 7, 0x8005, 0x10033, "glint tray test");
        let wire = parse(&bytes).expect("a well formed message");
        assert_eq!((wire.message, wire.owner, wire.uid), (ADD, 0x2808B8, 77));
        assert_eq!((wire.flags, wire.callback, wire.icon), (7, 0x8005, 0x10033));
        assert_eq!(wire.tip, "glint tray test");
    }

    #[test]
    fn other_data_is_left_alone() {
        assert!(parse(&[0u8; 64]).is_none());
        assert!(parse(&wire_bytes(ADD, 1, 1, 7, 1, 1, "x")[..40]).is_none());
    }

    fn sent(message: u32, flags: u32, icon: isize, tip: &str) -> Wire {
        Wire {
            message,
            owner: 500,
            uid: 3,
            flags,
            callback: 0x8001,
            icon,
            tip: tip.into(),
            state: 0,
            state_mask: 0,
            version: 4,
            guid: [0; 16],
        }
    }

    #[test]
    fn an_icon_comes_changes_and_goes() {
        let mut icons = Vec::new();
        let all = HAS_MESSAGE | HAS_ICON | HAS_TIP;

        assert!(apply(&mut icons, &sent(ADD, all, 11, "first"), 101, true).is_empty());
        assert_eq!((icons.len(), icons[0].picture, icons[0].callback), (1, 101, 0x8001));

        // a new tooltip alone keeps the picture
        assert!(apply(&mut icons, &sent(MODIFY, HAS_TIP, 0, "second"), 0, true).is_empty());
        assert_eq!((icons[0].tip.as_str(), icons[0].picture), ("second", 101));

        // a new picture hands the old copy back
        assert_eq!(apply(&mut icons, &sent(MODIFY, HAS_ICON, 12, ""), 102, true), [101]);
        assert_eq!(icons[0].picture, 102);

        assert_eq!(icons[0].style(), 0);
        apply(&mut icons, &sent(SET_VERSION, 0, 0, ""), 0, true);
        assert_eq!(icons[0].style(), 4);

        assert_eq!(apply(&mut icons, &sent(DELETE, 0, 0, ""), 0, true), [102]);
        assert!(icons.is_empty());
    }

    #[test]
    fn a_refused_add_still_counts_but_a_refused_change_does_not() {
        let mut icons = Vec::new();
        let all = HAS_MESSAGE | HAS_ICON | HAS_TIP;
        apply(&mut icons, &sent(ADD, all, 11, "again"), 101, false);
        assert_eq!(icons.len(), 1);

        let mut nobody = Vec::new();
        assert_eq!(apply(&mut nobody, &sent(MODIFY, all, 11, "ghost"), 103, false), [103]);
        assert!(nobody.is_empty());
    }

    #[test]
    fn a_program_that_never_says_its_style_is_judged_by_its_flags() {
        let mut icons = Vec::new();
        apply(&mut icons, &sent(ADD, HAS_MESSAGE | HAS_ICON | SHOWS_TIP, 11, "quiet"), 101, false);
        assert_eq!(icons[0].style(), 4);
    }

    #[test]
    fn clicks_are_worded_for_old_and_new_programs() {
        let at = POINT { x: 300, y: 200 };
        // old style: the icon's number, then the bare event
        assert_eq!(messages(0, 9, Press::Left, at), [(9, WM_LBUTTONDOWN as isize), (9, WM_LBUTTONUP as isize)]);
        // new style: the position, then event and number packed together
        let modern = messages(4, 9, Press::Right, at);
        assert_eq!(modern.len(), 3);
        assert_eq!(modern[0], (300 | (200 << 16), (WM_RBUTTONDOWN | (9 << 16)) as isize));
        assert_eq!(modern[2].1 & 0xFFFF, WM_CONTEXTMENU as isize);
    }
}
