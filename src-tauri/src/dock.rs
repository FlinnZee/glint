//! Where the dock window is, what shape it has, and when it takes the mouse.
//!
//! The window is a transparent strip across the bottom of the primary monitor, tall
//! enough for the largest panel. Almost all of it is empty, and the empty part must
//! behave as if it was not there. The front end reports the rectangles that are really
//! in use; a small thread watches the cursor and switches the window between taking
//! input and letting it fall through.
//!
//! The window library is told as little as possible about any of this. It was asked for
//! a hidden window and still believes it has one. Showing, hiding and click-through are
//! done straight on the handle, because its own calls either take the focus away from
//! whatever the user is doing, or rewrite every style bit from its idea of the window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, SetForegroundWindow, SetLayeredWindowAttributes,
    SetWindowLongPtrW, ShowWindow, GWL_EXSTYLE, LWA_ALPHA, SW_HIDE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

use crate::shell::backdrop::{self, Pane};
use crate::shell::{lens, sentinel, taskbar, winkey};

pub const LABEL: &str = "dock";

/// Logical height of the strip. The launcher is the tallest thing that opens in it.
const STRIP: f64 = 720.0;

#[derive(Clone, Copy)]
struct Frame {
    x: i32,
    y: i32,
    scale: f64,
}

static FRAME: Mutex<Frame> = Mutex::new(Frame { x: 0, y: 0, scale: 1.0 });
/// Screen rectangles that take the mouse.
static HOT: Mutex<Vec<RECT>> = Mutex::new(Vec::new());
/// Where each app's icon is on screen, for things that fly to it.
static SPOTS: Mutex<Vec<(String, RECT)>> = Mutex::new(Vec::new());
static OBSCURED: AtomicBool = AtomicBool::new(false);
static REVEALED: AtomicBool = AtomicBool::new(false);

pub fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

fn raw(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok()
}

pub(crate) fn edit_ex_style(hwnd: HWND, set: u32, clear: u32) {
    unsafe {
        let now = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = (now | set as isize) & !(clear as isize);
        if wanted != now {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
    }
}

/// Whether clicks land on the dock window or go through to whatever is under it.
fn pass_through(hwnd: HWND, on: bool) {
    if on {
        edit_ex_style(hwnd, WS_EX_TRANSPARENT.0, 0);
    } else {
        edit_ex_style(hwnd, 0, WS_EX_TRANSPARENT.0);
    }
}

/// Gives the dock the keyboard, for typing in the launcher.
pub fn focus(app: &AppHandle) {
    if let Some(hwnd) = window(app).as_ref().and_then(raw) {
        unsafe {
            // so there is somewhere to hand it back to afterwards
            sentinel::note_foreground(GetForegroundWindow());
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Hands the keyboard back to the window that had it before the dock took it.
pub fn release_focus(app: &AppHandle) {
    let Some(hwnd) = window(app).as_ref().and_then(raw) else { return };
    let before = sentinel::last_foreign_window();
    unsafe {
        if GetForegroundWindow() == hwnd && before != 0 {
            let _ = SetForegroundWindow(HWND(before as *mut core::ffi::c_void));
        }
    }
}

/// Puts the dock window, and the glass under it, along the bottom of the primary monitor.
pub fn place(app: &AppHandle) {
    let Some(window) = window(app) else { return };
    let Ok(Some(monitor)) = window.primary_monitor() else { return };

    let scale = monitor.scale_factor();
    let origin = monitor.position();
    let size = monitor.size();
    // with the Windows taskbar still showing, the dock stands on top of it
    let lift = taskbar::height_at_bottom().clamp(0, size.height as i32 / 4) as u32;
    let height = ((STRIP * scale).round() as u32).min(size.height - lift);
    let top = origin.y + (size.height - lift - height) as i32;

    let _ = window.set_size(PhysicalSize::new(size.width, height));
    let _ = window.set_position(PhysicalPosition::new(origin.x, top));
    backdrop::place(origin.x, top, size.width as i32, height as i32);

    if let Ok(mut frame) = FRAME.lock() {
        *frame = Frame { x: origin.x, y: top, scale };
    }
}

/// CSS pixels to physical ones on the dock's monitor.
pub fn to_physical(css: f64) -> i32 {
    let scale = FRAME.lock().map(|frame| frame.scale).unwrap_or(1.0);
    (css * scale).round() as i32
}

/// `glass` is `[x, y, width, height, radius]` and `hot` is `[x, y, width, height]`,
/// both in CSS pixels relative to the dock window.
pub fn set_shape(glass: &[[f64; 5]], hot: &[[f64; 4]]) {
    let Ok(frame) = FRAME.lock().map(|f| *f) else { return };
    let px = |value: f64| (value * frame.scale).round() as i32;

    // Half a device pixel inside the box the page draws, so the edge of the blur sits
    // under the rim and never peeks out next to it.
    let scale = frame.scale as f32;
    let panes: Vec<Pane> = glass
        .iter()
        .map(|g| {
            let [x, y, width, height, radius] = g.map(|value| value as f32 * scale);
            Pane { x: x + 0.5, y: y + 0.5, width: width - 1.0, height: height - 1.0, radius: (radius - 0.5).max(0.0) }
        })
        .collect();
    backdrop::set_panes(&panes);

    // liquid glass wants to know which part of the screen is behind all of it
    let behind = panes.iter().fold(None, |all: Option<RECT>, pane| {
        let one = RECT {
            left: frame.x + pane.x.floor() as i32,
            top: frame.y + pane.y.floor() as i32,
            right: frame.x + (pane.x + pane.width).ceil() as i32,
            bottom: frame.y + (pane.y + pane.height).ceil() as i32,
        };
        Some(match all {
            Some(all) => RECT {
                left: all.left.min(one.left),
                top: all.top.min(one.top),
                right: all.right.max(one.right),
                bottom: all.bottom.max(one.bottom),
            },
            None => one,
        })
    });
    lens::set_glass(behind);

    let rects: Vec<RECT> = hot
        .iter()
        .map(|h| RECT {
            left: frame.x + px(h[0]),
            top: frame.y + px(h[1]),
            right: frame.x + px(h[0] + h[2]),
            bottom: frame.y + px(h[1] + h[3]),
        })
        .collect();
    if let Ok(mut current) = HOT.lock() {
        *current = rects;
    }
}

/// The top left corner of the dock window on the desktop, in physical pixels.
pub fn origin() -> (i32, i32) {
    FRAME.lock().map(|frame| (frame.x, frame.y)).unwrap_or((0, 0))
}

/// Takes the dock out of screenshots and recordings, or puts it back. Liquid glass
/// needs it gone while it reads the screen. False if the system refused.
pub fn hide_from_capture(app: &AppHandle, on: bool) -> bool {
    let hidden = window(app).as_ref().and_then(raw).is_some_and(|hwnd| lens::hide(hwnd, on));
    backdrop::hide_from_capture(on);
    crate::shell::thumbs::hide_from_capture(on);
    hidden
}

/// A rectangle in CSS pixels inside the dock window, as screen pixels.
pub fn to_screen(x: f64, y: f64, width: f64, height: f64) -> Option<RECT> {
    let frame = FRAME.lock().map(|f| *f).ok()?;
    let px = |value: f64| (value * frame.scale).round() as i32;
    Some(RECT {
        left: frame.x + px(x),
        top: frame.y + px(y),
        right: frame.x + px(x + width),
        bottom: frame.y + px(y + height),
    })
}

pub fn set_spots(spots: Vec<(String, RECT)>) {
    if let Ok(mut current) = SPOTS.lock() {
        *current = spots;
    }
}

/// The icon of `key`, unless the dock is out of sight.
pub fn spot(key: &str) -> Option<RECT> {
    if OBSCURED.load(Ordering::SeqCst) || !REVEALED.load(Ordering::SeqCst) {
        return None;
    }
    let spots = SPOTS.lock().ok()?;
    spots.iter().find(|(owner, _)| owner == key).map(|(_, rect)| *rect)
}

fn show(app: &AppHandle, visible: bool) {
    if let Some(hwnd) = window(app).as_ref().and_then(raw) {
        unsafe {
            // never SW_SHOW: the dock appearing must not pull focus from what the user is doing
            let _ = ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
    backdrop::show(visible);
}

/// The front end has drawn its first frame and told us its shape.
pub fn reveal(app: &AppHandle) {
    if !REVEALED.swap(true, Ordering::SeqCst) && !OBSCURED.load(Ordering::SeqCst) {
        show(app, true);
    }
}

/// Hide while something fullscreen is in front, show again after.
pub fn set_obscured(app: &AppHandle, obscured: bool) {
    OBSCURED.store(obscured, Ordering::SeqCst);
    winkey::pause(obscured);
    if REVEALED.load(Ordering::SeqCst) {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || show(&handle, !obscured));
    }
}

/// One-time changes to the window the library made for us.
pub fn prepare(app: &AppHandle) {
    let Some(hwnd) = window(app).as_ref().and_then(raw) else { return };

    // A tool window stays out of Alt+Tab, and the system does not push it around when
    // the work area changes, which it does the moment the dock reserves its own strip.
    // Layered is what makes WS_EX_TRANSPARENT mean "clicks go to the window below".
    edit_ex_style(hwnd, WS_EX_TOOLWINDOW.0 | WS_EX_LAYERED.0, WS_EX_APPWINDOW.0);
    // A layered window that is never given attributes keeps the hit area it had when
    // the style was set, however much it grows later. This one is born 1200 wide, so
    // on a wider screen everything to the right of that took no clicks at all.
    unsafe {
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
    }
    pass_through(hwnd, true);
    crate::shell::ignore_menu_key(hwnd);

    // Tie it to the backdrop so the pair moves through z-order together.
    if backdrop::create().is_some() {
        backdrop::adopt(hwnd);
    } else {
        crate::config::log("backdrop window could not be created, the dock will have no blur");
    }
}

fn pressed(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

pub fn watch_pointer(app: AppHandle) {
    let _ = std::thread::Builder::new().name("glint-pointer".into()).spawn(move || {
        let mut taking_input = false;
        loop {
            std::thread::sleep(Duration::from_millis(14));

            // Never switch while a button is down. A slider drag that leaves the panel
            // keeps going, and a window dragged across the dock is not interrupted.
            if pressed(VK_LBUTTON.0) || pressed(VK_RBUTTON.0) {
                continue;
            }

            let mut cursor = POINT::default();
            if unsafe { GetCursorPos(&mut cursor) }.is_err() {
                continue;
            }
            let over = !OBSCURED.load(Ordering::SeqCst)
                && HOT.lock().is_ok_and(|rects| {
                    rects.iter().any(|r| {
                        cursor.x >= r.left && cursor.x < r.right && cursor.y >= r.top && cursor.y < r.bottom
                    })
                });

            if over != taking_input {
                let Some(hwnd) = window(&app).as_ref().and_then(raw) else { return };
                pass_through(hwnd, !over);
                taking_input = over;
                // the web view does not reliably get a leave event once it stops
                // receiving the mouse, so say it out loud
                let _ = app.emit("pointer", over);
            }
        }
    });
}
