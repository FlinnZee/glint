//! Clipboard history.
//!
//! Kept in memory and nowhere else: it is gone when Glint quits. Nothing is recorded
//! unless the clipboard widget is on the dock, and anything a program marks as private
//! (password managers do) is left alone.
//!
//! Listening needs a window with a message loop, and putting something back on the
//! clipboard needs a window to own it. Both happen on a thread of their own with a
//! message-only window. Reading the clipboard waits on whichever program filled it, and
//! a program that hangs must not be able to stall the thread behind the restore hotkey.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, PostMessageW, RegisterClassW,
    SetForegroundWindow, SetTimer, TranslateMessage, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
    WM_CLIPBOARDUPDATE, WM_TIMER, WNDCLASSW,
};

use crate::shell::sentinel;
use crate::util::{png_data_url, wide};

const CLASS: PCWSTR = w!("GlintClipboard");
const WM_SYNC: u32 = WM_APP + 1;
/// wparam: the id of the history entry
const WM_PASTE: u32 = WM_APP + 2;
const SETTLE: usize = 1;
/// A program that copies often writes in several steps and then takes the clipboard
/// once more to hand its data over for good. Reading straight away gets in its way.
const SETTLE_MS: u32 = 140;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

const KEEP: usize = 30;
const KEEP_PICTURES: usize = 6;
/// Longer texts and bigger pictures are not worth holding on to.
const LONGEST_TEXT: usize = 400_000;
const BIGGEST_PICTURE: usize = 48 * 1024 * 1024;
const THUMB: u32 = 240;

#[derive(Clone, PartialEq)]
struct Picture {
    /// The device independent bitmap exactly as it came, so it can go back unchanged.
    dib: Vec<u8>,
    thumb: String,
    width: u32,
    height: u32,
}

#[derive(Clone, PartialEq)]
enum Content {
    Text(String),
    Picture(Picture),
}

struct Entry {
    id: u32,
    content: Content,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    id: u32,
    kind: &'static str,
    /// The start of the text, enough for a few lines in the panel.
    text: String,
    length: usize,
    thumb: Option<String>,
    width: u32,
    height: u32,
}

static HISTORY: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
static WANTED: AtomicBool = AtomicBool::new(false);
static LISTENING: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static CHANGED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

fn post(message: u32, value: usize) {
    let hwnd = WINDOW.load(Ordering::SeqCst);
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut core::ffi::c_void)), message, WPARAM(value), LPARAM(0));
        }
    }
}

fn announce() {
    if let Some(changed) = CHANGED.get() {
        changed();
    }
}

pub fn set_enabled(on: bool) {
    if WANTED.swap(on, Ordering::SeqCst) != on {
        post(WM_SYNC, 0);
    }
}

/// Starts the clipboard thread. `changed` is called whenever the history is different.
pub fn start(changed: impl Fn() + Send + Sync + 'static) {
    if CHANGED.set(Box::new(changed)).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new().name("glint-clipboard".into()).spawn(run);
    if spawned.is_err() {
        crate::config::log("could not start the clipboard thread");
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_CLIPBOARDUPDATE => {
            // restarts the wait if it is already running, so a burst is read once
            SetTimer(Some(hwnd), SETTLE, SETTLE_MS, None);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == SETTLE => {
            let _ = KillTimer(Some(hwnd), SETTLE);
            if changed(hwnd) {
                announce();
            }
            LRESULT(0)
        }
        WM_SYNC => {
            sync(hwnd);
            announce();
            LRESULT(0)
        }
        WM_PASTE => {
            paste_now(hwnd, wparam.0 as u32);
            announce();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn run() {
    let hwnd = unsafe {
        let Ok(instance) = GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Glint clipboard"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
    };
    let Ok(hwnd) = hwnd else {
        crate::config::log("clipboard window could not be created");
        return;
    };
    WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);
    // whatever was asked for before this thread was up
    sync(hwnd);

    unsafe {
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub fn items() -> Vec<Item> {
    let Ok(history) = HISTORY.lock() else { return Vec::new() };
    history
        .iter()
        .map(|entry| match &entry.content {
            Content::Text(text) => Item {
                id: entry.id,
                kind: "text",
                text: text.chars().take(400).collect(),
                length: text.chars().count(),
                thumb: None,
                width: 0,
                height: 0,
            },
            Content::Picture(picture) => Item {
                id: entry.id,
                kind: "picture",
                text: String::new(),
                length: 0,
                thumb: Some(picture.thumb.clone()),
                width: picture.width,
                height: picture.height,
            },
        })
        .collect()
}

pub fn remove(id: u32) {
    if let Ok(mut history) = HISTORY.lock() {
        history.retain(|entry| entry.id != id);
    }
}

pub fn clear() {
    if let Ok(mut history) = HISTORY.lock() {
        history.clear();
    }
}

/// Puts an entry back on the clipboard and pastes it into the window the user was in.
pub fn paste(id: u32) {
    post(WM_PASTE, id as usize);
}

fn remember(content: Content) -> bool {
    let Ok(mut history) = HISTORY.lock() else { return false };
    if let Some(at) = history.iter().position(|entry| entry.content == content) {
        if at == 0 {
            return false;
        }
        // copied again: move it up instead of listing it twice
        let entry = history.remove(at);
        history.insert(0, entry);
        return true;
    }
    history.insert(0, Entry { id: NEXT_ID.fetch_add(1, Ordering::SeqCst), content });

    let mut pictures = 0;
    history.retain(|entry| match entry.content {
        Content::Picture(_) => {
            pictures += 1;
            pictures <= KEEP_PICTURES
        }
        Content::Text(_) => true,
    });
    history.truncate(KEEP);
    true
}

unsafe fn open(owner: HWND) -> bool {
    // whoever just copied may still be holding it
    for _ in 0..6 {
        if OpenClipboard(Some(owner)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    false
}

unsafe fn bytes_of(format: u32) -> Option<Vec<u8>> {
    let handle = GetClipboardData(format).ok()?;
    let global = HGLOBAL(handle.0);
    let size = GlobalSize(global);
    let ptr = GlobalLock(global) as *const u8;
    if ptr.is_null() || size == 0 {
        return None;
    }
    let bytes = std::slice::from_raw_parts(ptr, size).to_vec();
    let _ = GlobalUnlock(global);
    Some(bytes)
}

/// Programs that handle secrets say so with these two formats.
unsafe fn marked_private() -> bool {
    let excluded = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
    if excluded != 0 && IsClipboardFormatAvailable(excluded).is_ok() {
        return true;
    }
    let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
    if history != 0 && IsClipboardFormatAvailable(history).is_ok() {
        if let Some(bytes) = bytes_of(history) {
            return bytes.len() >= 4 && bytes[..4] == [0, 0, 0, 0];
        }
    }
    false
}

unsafe fn read_text() -> Option<String> {
    let bytes = bytes_of(CF_UNICODETEXT)?;
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let len = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
    if len == 0 || len > LONGEST_TEXT {
        return None;
    }
    let text = String::from_utf16_lossy(&units[..len]);
    (!text.trim().is_empty()).then_some(text)
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// A small RGBA copy of a clipboard bitmap. Only the plain 24 and 32 bit kinds, which is
/// what screenshots and browsers produce.
fn thumbnail(dib: &[u8]) -> Option<(u32, u32, u32, u32, Vec<u8>)> {
    if dib.len() < 40 {
        return None;
    }
    let header = le32(dib, 0) as usize;
    let width = le32(dib, 4) as i32;
    let raw_height = le32(dib, 8) as i32;
    let bits = u16::from_le_bytes([dib[14], dib[15]]) as usize;
    let compression = le32(dib, 16);
    let colours = le32(dib, 32) as usize;

    if width <= 0 || raw_height == 0 || !(bits == 24 || bits == 32) {
        return None;
    }
    if !(compression == 0 || (compression == 3 && bits == 32)) {
        return None;
    }
    let (width, height) = (width as usize, raw_height.unsigned_abs() as usize);
    let top_down = raw_height < 0;
    let masks = if compression == 3 && header == 40 { 12 } else { 0 };
    let start = header + masks + colours * 4;
    let stride = (width * bits).div_ceil(32) * 4;
    if start + stride * height > dib.len() {
        return None;
    }
    let step = bits / 8;
    let pixel = |x: usize, y: usize| -> &[u8] {
        let row = if top_down { y } else { height - 1 - y };
        let at = start + row * stride + x * step;
        &dib[at..at + step]
    };

    // plenty of programs leave the fourth byte at zero and mean "opaque"
    let has_alpha = bits == 32 && (0..height).step_by(7).any(|y| (0..width).step_by(7).any(|x| pixel(x, y)[3] != 0));

    let scale = (width.max(height) as f32 / THUMB as f32).max(1.0);
    let (tw, th) = (((width as f32 / scale) as usize).max(1), ((height as f32 / scale) as usize).max(1));
    let mut out = Vec::with_capacity(tw * th * 4);
    for ty in 0..th {
        for tx in 0..tw {
            // a few samples per block, enough to keep text in a screenshot readable
            let (x0, x1) = ((tx * width) / tw, (((tx + 1) * width) / tw).max((tx * width) / tw + 1));
            let (y0, y1) = ((ty * height) / th, (((ty + 1) * height) / th).max((ty * height) / th + 1));
            let (sx, sy) = (((x1 - x0) / 3).max(1), ((y1 - y0) / 3).max(1));
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            let mut y = y0;
            while y < y1 {
                let mut x = x0;
                while x < x1 {
                    let px = pixel(x, y);
                    sum[0] += px[2] as u32;
                    sum[1] += px[1] as u32;
                    sum[2] += px[0] as u32;
                    sum[3] += if has_alpha { px[3] as u32 } else { 255 };
                    count += 1;
                    x += sx;
                }
                y += sy;
            }
            out.extend(sum.map(|channel| (channel / count) as u8));
        }
    }
    Some((width as u32, height as u32, tw as u32, th as u32, out))
}

unsafe fn read_picture() -> Option<Picture> {
    if IsClipboardFormatAvailable(CF_DIB).is_err() {
        return None;
    }
    let dib = bytes_of(CF_DIB)?;
    if dib.len() > BIGGEST_PICTURE {
        return None;
    }
    let (width, height, tw, th, small) = thumbnail(&dib)?;
    let thumb = png_data_url(tw, th, &small)?;
    Some(Picture { dib, thumb, width, height })
}

/// The clipboard has new contents. True when the history changed.
fn changed(owner: HWND) -> bool {
    if !LISTENING.load(Ordering::SeqCst) {
        return false;
    }
    let content = unsafe {
        if !open(owner) {
            return false;
        }
        let content = if marked_private() {
            None
        } else {
            read_text().map(Content::Text).or_else(|| read_picture().map(Content::Picture))
        };
        let _ = CloseClipboard();
        content
    };
    content.is_some_and(remember)
}

/// Start or stop listening to match what was asked for.
fn sync(owner: HWND) {
    let wanted = WANTED.load(Ordering::SeqCst);
    if LISTENING.swap(wanted, Ordering::SeqCst) == wanted {
        return;
    }
    unsafe {
        if wanted {
            if AddClipboardFormatListener(owner).is_err() {
                LISTENING.store(false, Ordering::SeqCst);
                crate::config::log("could not listen to the clipboard");
            }
        } else {
            let _ = RemoveClipboardFormatListener(owner);
        }
    }
    if !wanted {
        // switching the widget off also forgets what it had seen
        clear();
    }
}

unsafe fn place(format: u32, bytes: &[u8]) {
    let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else { return };
    let ptr = GlobalLock(global) as *mut u8;
    if ptr.is_null() {
        return;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    let _ = GlobalUnlock(global);
    // on success the memory belongs to the system from here on
    let _ = SetClipboardData(format, Some(HANDLE(global.0)));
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

fn paste_now(owner: HWND, id: u32) {
    let content = {
        let Ok(mut history) = HISTORY.lock() else { return };
        let Some(at) = history.iter().position(|entry| entry.id == id) else { return };
        // to the top first, so the update our own write causes is recognised as a repeat
        let entry = history.remove(at);
        let content = entry.content.clone();
        history.insert(0, entry);
        content
    };

    unsafe {
        if !open(owner) {
            return;
        }
        let _ = EmptyClipboard();
        match &content {
            Content::Text(text) => {
                let units = wide(text);
                let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
                place(CF_UNICODETEXT, &bytes);
            }
            Content::Picture(picture) => place(CF_DIB, &picture.dib),
        }
        let _ = CloseClipboard();

        // the dock has the keyboard while its panel is open, hand it back first
        let target = sentinel::last_foreign_window();
        if target == 0 {
            return;
        }
        let _ = SetForegroundWindow(HWND(target as *mut core::ffi::c_void));
        std::thread::sleep(Duration::from_millis(90));
        let keys = [key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)];
        SendInput(&keys, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bottom-up 24 bit bitmap, 4 x 2: the top row red, the bottom row blue.
    fn sample() -> Vec<u8> {
        let mut dib = vec![0u8; 40];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&4i32.to_le_bytes());
        dib[8..12].copy_from_slice(&2i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        for colour in [[255u8, 0, 0], [0, 0, 255]] {
            // stored blue, green, red; the first stored row is the bottom one
            for _ in 0..4 {
                dib.extend(colour);
            }
        }
        dib
    }

    #[test]
    fn a_bottom_up_bitmap_comes_out_the_right_way_round() {
        let (width, height, tw, th, pixels) = thumbnail(&sample()).unwrap();
        assert_eq!((width, height, tw, th), (4, 2, 4, 2));
        assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
        assert_eq!(&pixels[16..20], &[0, 0, 255, 255]);
    }

    #[test]
    fn a_cut_off_bitmap_is_refused() {
        let mut dib = sample();
        dib.truncate(50);
        assert!(thumbnail(&dib).is_none());
    }

    #[test]
    fn copying_the_same_thing_twice_keeps_one_entry() {
        clear();
        assert!(remember(Content::Text("one".into())));
        assert!(remember(Content::Text("two".into())));
        assert!(remember(Content::Text("one".into())));
        assert!(!remember(Content::Text("one".into())));
        let listed = items();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].text, "one");
        clear();
    }
}
