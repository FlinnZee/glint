//! Docks on the other screens.
//!
//! The dock proper is a tall window on the primary monitor with the glass window under
//! it, a thread that watches the mouse and a region that follows every panel. None of
//! that is repeated here. A copy is a small window of its own, exactly as large as the
//! bar it shows: the apps and the clock on solid glass, without panels.
//!
//! Experimental and off by default. It was written on a machine with one screen, so
//! the only testing it has seen is a copy on that same screen, see `also_primary`.

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::{config, dock, shell};

const PREFIX: &str = "mirror-";
/// Clear space around the bar inside its window, where the shadow falls. CSS pixels.
const MARGIN: f64 = 14.0;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Screen {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    scale: f64,
}

#[derive(Clone, Copy)]
struct Copy {
    screen: Screen,
    /// What the page last said its bar measures: width, height, and whether it wants
    /// the whole width of the screen.
    bar: Option<(f64, f64, bool)>,
    /// Hidden because something has the screen to itself.
    covered: bool,
}

static COPIES: Mutex<Option<HashMap<String, Copy>>> = Mutex::new(None);

/// For working on this with one screen: with `GLINT_MIRROR_HERE` set, a debug build
/// puts a copy on the primary monitor as well.
fn also_primary() -> bool {
    cfg!(debug_assertions) && std::env::var_os("GLINT_MIRROR_HERE").is_some()
}

fn other_screens(app: &AppHandle) -> Vec<Screen> {
    let primary = app.primary_monitor().ok().flatten().map(|monitor| *monitor.position());
    let mut screens: Vec<Screen> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .filter(|monitor| Some(*monitor.position()) != primary || also_primary())
        .map(|monitor| Screen {
            left: monitor.position().x,
            top: monitor.position().y,
            width: monitor.size().width as i32,
            height: monitor.size().height as i32,
            scale: monitor.scale_factor(),
        })
        .collect();
    // the same screen keeps the same window from one arrangement to the next
    screens.sort_by_key(|screen| (screen.left, screen.top));
    screens
}

/// Where the window goes for a bar of this size: left, top, width, height in physical
/// pixels. Centred along the bottom edge, or the full width when the bar fills it.
fn spot(screen: Screen, bar: (f64, f64, bool)) -> (i32, i32, u32, u32) {
    let (bar_width, bar_height, fill) = bar;
    let px = |css: f64| (css * screen.scale).round() as i32;
    let width = if fill { screen.width } else { px(bar_width + MARGIN * 2.0).min(screen.width) };
    let height = px(bar_height + MARGIN * 2.0).min(screen.height);
    let left = screen.left + (screen.width - width) / 2;
    let top = screen.top + screen.height - height;
    (left, top, width.max(1) as u32, height.max(1) as u32)
}

/// Out of Alt+Tab and the taskbar, and a click on an icon does not take the focus from
/// the app it is about to bring up.
fn dress(hwnd: HWND) {
    dock::edit_ex_style(hwnd, WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0, WS_EX_APPWINDOW.0);
}

fn put(window: &WebviewWindow, copy: &Copy) {
    let Some(bar) = copy.bar else { return };
    let Ok(hwnd) = window.hwnd() else { return };
    let (left, top, width, height) = spot(copy.screen, bar);
    // Straight to Windows. The library's own `set_size` and `show` write the window's
    // styles afresh each time and would undress it again.
    dress(hwnd);
    let mut how = SWP_NOACTIVATE | SWP_NOZORDER;
    if !copy.covered {
        how |= SWP_SHOWWINDOW;
    }
    unsafe {
        let _ = SetWindowPos(hwnd, None, left, top, width as i32, height as i32, how);
    }
}

/// One-time changes to a window the library made, like `dock::prepare`. Main thread.
fn prepare(window: &WebviewWindow) {
    let Ok(hwnd) = window.hwnd() else { return };
    dress(hwnd);
    shell::ignore_menu_key(hwnd);
}

fn build(app: &AppHandle, label: &str) {
    let built = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html?view=mirror".into()))
        .title("Glint")
        .inner_size(480.0, 90.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .focused(false)
        .visible(false)
        .build();
    match built {
        Ok(window) => {
            let _ = app.run_on_main_thread(move || prepare(&window));
        }
        Err(err) => config::log(&format!("dock for another screen: {err}")),
    }
}

fn arrange(app: &AppHandle) {
    let screens = if config::get().all_monitors { other_screens(app) } else { Vec::new() };

    // Nothing is done to a window while the list is locked: window calls wait for the
    // main thread, and the main thread may be waiting for the list in `resized`.
    let mut now = HashMap::new();
    {
        let Ok(mut copies) = COPIES.lock() else { return };
        let before = copies.take().unwrap_or_default();
        for (i, screen) in screens.into_iter().enumerate() {
            let label = format!("{PREFIX}{i}");
            let bar = before.get(&label).and_then(|copy| copy.bar);
            now.insert(label, Copy { screen, bar, covered: false });
        }
        *copies = Some(now.clone());
    }

    for (label, copy) in &now {
        match app.get_webview_window(label) {
            // its screen may have moved or changed size
            Some(window) => put(&window, copy),
            // the page reports its size as soon as it has loaded, and the list is ready for that
            None => build(app, label),
        }
    }
    for (label, window) in app.webview_windows() {
        if label.starts_with(PREFIX) && !now.contains_key(&label) {
            let _ = window.destroy();
        }
    }
}

/// Brings the copies in line with the setting and the screens that are there now.
pub fn sync(app: &AppHandle) {
    // Building a window from the main thread while it is in the middle of a command
    // deadlocks on Windows, the same as for the settings window.
    let app = app.clone();
    std::thread::spawn(move || arrange(&app));
}

/// The page of a copy measured its bar.
pub fn resized(window: &WebviewWindow, width: f64, height: f64, fill: bool) {
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return;
    }
    let copy = {
        let Ok(mut copies) = COPIES.lock() else { return };
        let Some(copy) = copies.as_mut().and_then(|copies| copies.get_mut(window.label())) else { return };
        copy.bar = Some((width, height, fill));
        *copy
    };
    put(window, &copy);
}

/// Called as the foreground changes. `taken` is the screen a full-screen window has to
/// itself, if there is one: the copy there steps aside and the others stay.
pub fn step(app: &AppHandle, taken: Option<RECT>) {
    let mut turned = Vec::new();
    {
        let Ok(mut copies) = COPIES.lock() else { return };
        let Some(copies) = copies.as_mut() else { return };
        for (label, copy) in copies.iter_mut() {
            let covered = taken.is_some_and(|taken| {
                taken.left == copy.screen.left
                    && taken.top == copy.screen.top
                    && taken.right - taken.left == copy.screen.width
                    && taken.bottom - taken.top == copy.screen.height
            });
            if covered != copy.covered {
                copy.covered = covered;
                // one that has not been measured yet is not on screen to begin with
                if copy.bar.is_some() {
                    turned.push((label.clone(), covered));
                }
            }
        }
    }
    for (label, covered) in turned {
        if let Some(hwnd) = app.get_webview_window(&label).and_then(|window| window.hwnd().ok()) {
            unsafe {
                let _ = ShowWindow(hwnd, if covered { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: Screen = Screen { left: 1920, top: 0, width: 2560, height: 1440, scale: 1.5 };

    #[test]
    fn a_pill_is_centred_on_the_bottom_edge() {
        let (left, top, width, height) = spot(SIDE, (500.0, 64.0, false));
        // 500 + 2 * 14 CSS pixels at 150 %
        assert_eq!(width, 792);
        assert_eq!(height, 138);
        assert_eq!(left, 1920 + (2560 - 792) / 2);
        assert_eq!(top, 1440 - 138);
    }

    #[test]
    fn a_bar_takes_the_whole_width() {
        let (left, _, width, _) = spot(SIDE, (500.0, 64.0, true));
        assert_eq!((left, width), (1920, 2560));
    }

    #[test]
    fn a_bar_wider_than_the_screen_is_cut_to_it() {
        let small = Screen { left: 0, top: 0, width: 800, height: 600, scale: 1.0 };
        let (left, _, width, _) = spot(small, (1400.0, 64.0, false));
        assert_eq!((left, width), (0, 800));
    }
}
