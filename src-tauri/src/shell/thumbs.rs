//! Live pictures of other windows, drawn by the compositor.
//!
//! A DWM thumbnail is what Alt+Tab and the taskbar previews are made of: the compositor
//! paints one window's current contents into a rectangle of another. No pixels are read
//! here. All this process ever holds is a handle, so there is nothing to keep or leak.
//!
//! The thumbnails sit on one transparent window that covers the screen, floats above
//! the dock and lets every click through. It is only shown while something is on it.
//! Two things draw there: the previews above a dock icon, and the flight of a window
//! into its icon when it is minimised.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmFlush, DwmGetWindowAttribute, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties, DWMWA_EXTENDED_FRAME_BOUNDS, DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY,
    DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics, IsIconic, IsWindow,
    PeekMessageW, PostMessageW, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow,
    HWND_TOPMOST, LWA_ALPHA, MSG, PM_REMOVE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, WM_APP, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const CLASS: PCWSTR = w!("GlintOverlay");
const WM_WAKE: u32 = WM_APP + 1;
const FLIGHT: Duration = Duration::from_millis(230);

/// One window to show, and the screen rectangle it may fill.
pub struct Shot {
    pub source: isize,
    pub hole: RECT,
}

enum Job {
    Previews(Vec<Shot>),
    Fly { source: isize, from: RECT, to: RECT },
}

static JOBS: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Whether the overlay is kept out of anything that reads the screen, see `lens`.
static UNSEEN: AtomicBool = AtomicBool::new(false);
/// Where each window was last seen while it was not minimised.
static PLACES: Mutex<Option<HashMap<isize, RECT>>> = Mutex::new(None);

fn handle(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

fn send(job: Job) {
    let jobs = JOBS.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        if std::thread::Builder::new().name("glint-overlay".into()).spawn(move || run(rx)).is_err() {
            crate::config::log("could not start the overlay thread");
        }
        Mutex::new(tx)
    });
    if let Ok(jobs) = jobs.lock() {
        let _ = jobs.send(job);
    }
    let hwnd = WINDOW.load(Ordering::SeqCst);
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(Some(handle(hwnd)), WM_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Replaces the previews on screen with these. An empty list takes them all away.
pub fn hide_from_capture(on: bool) {
    UNSEEN.store(on, Ordering::SeqCst);
    let raw = WINDOW.load(Ordering::SeqCst);
    if raw != 0 {
        super::lens::hide(handle(raw), on);
    }
}

pub fn previews(shots: Vec<Shot>) {
    // nothing to clear if nothing was ever shown
    if shots.is_empty() && JOBS.get().is_none() {
        return;
    }
    send(Job::Previews(shots));
}

/// Shrinks a picture of `source` from where the window was into `to`.
pub fn fly(source: isize, to: RECT) {
    let from = PLACES.lock().ok().and_then(|places| places.as_ref()?.get(&source).copied());
    if let Some(from) = from {
        send(Job::Fly { source, from, to });
    }
}

/// Call with the windows that are open right now, every so often. A minimised window no
/// longer knows where it was on screen, so that has to be noted beforehand.
pub fn note_places(open: impl Iterator<Item = isize>) {
    let Ok(mut places) = PLACES.lock() else { return };
    let before = places.take().unwrap_or_default();
    let mut now = HashMap::with_capacity(before.len());
    for raw in open {
        let hwnd = handle(raw);
        let seen = unsafe {
            if IsIconic(hwnd).as_bool() {
                None
            } else {
                // the frame as drawn, without the invisible border used for resizing
                let mut frame = RECT::default();
                DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    &mut frame as *mut RECT as *mut core::ffi::c_void,
                    std::mem::size_of::<RECT>() as u32,
                )
                .ok()
                .map(|()| frame)
            }
        };
        if let Some(place) = seen.or_else(|| before.get(&raw).copied()) {
            now.insert(raw, place);
        }
    }
    *places = Some(now);
}

pub fn forget_places() {
    if let Ok(mut places) = PLACES.lock() {
        *places = None;
    }
}

struct Thumb {
    source: isize,
    id: isize,
}

impl Drop for Thumb {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

struct Flight {
    thumb: Thumb,
    from: RECT,
    to: RECT,
    began: Instant,
}

/// The largest rectangle with the proportions of `size` that fits inside `hole`, centred.
fn fit(size: SIZE, hole: RECT) -> RECT {
    let (room_w, room_h) = ((hole.right - hole.left).max(1) as f64, (hole.bottom - hole.top).max(1) as f64);
    let (w, h) = (size.cx.max(1) as f64, size.cy.max(1) as f64);
    // small windows are not blown up past their real size
    let scale = (room_w / w).min(room_h / h).min(1.0);
    let (w, h) = ((w * scale).round() as i32, (h * scale).round() as i32);
    let left = hole.left + ((room_w as i32) - w) / 2;
    let top = hole.top + ((room_h as i32) - h) / 2;
    RECT { left, top, right: left + w, bottom: top + h }
}

fn between(from: RECT, to: RECT, t: f64) -> RECT {
    let mix = |a: i32, b: i32| (a as f64 + (b - a) as f64 * t).round() as i32;
    RECT {
        left: mix(from.left, to.left),
        top: mix(from.top, to.top),
        right: mix(from.right, to.right),
        bottom: mix(from.bottom, to.bottom),
    }
}

struct Stage {
    hwnd: HWND,
    /// Screen position of the overlay's top left corner.
    origin: POINT,
    shown: bool,
    previews: Vec<Thumb>,
    flights: Vec<Flight>,
}

impl Stage {
    fn busy(&self) -> bool {
        !self.previews.is_empty() || !self.flights.is_empty()
    }

    /// Stretch over every monitor. Screens come and go, so this is done each time the
    /// overlay goes from empty to in use.
    fn cover_screens(&mut self) {
        unsafe {
            let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            self.origin = POINT { x, y };
        }
    }

    fn register(&self, source: isize) -> Option<Thumb> {
        unsafe {
            if !IsWindow(Some(handle(source))).as_bool() {
                return None;
            }
            let id = DwmRegisterThumbnail(self.hwnd, handle(source)).ok()?;
            Some(Thumb { source, id })
        }
    }

    fn draw(&self, thumb: &Thumb, at: RECT, opacity: u8) {
        let props = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY,
            rcDestination: RECT {
                left: at.left - self.origin.x,
                top: at.top - self.origin.y,
                right: at.right - self.origin.x,
                bottom: at.bottom - self.origin.y,
            },
            opacity,
            fVisible: BOOL::from(true),
            fSourceClientAreaOnly: BOOL::from(false),
            ..Default::default()
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(thumb.id, &props);
        }
    }

    fn take(&mut self, job: Job) {
        if !self.busy() {
            self.cover_screens();
        }
        match job {
            Job::Previews(shots) => {
                let mut kept = std::mem::take(&mut self.previews);
                for shot in shots {
                    // a window that is already up keeps its thumbnail and only moves
                    let thumb = match kept.iter().position(|thumb| thumb.source == shot.source) {
                        Some(at) => Some(kept.swap_remove(at)),
                        None => self.register(shot.source),
                    };
                    let Some(thumb) = thumb else { continue };
                    if let Ok(size) = unsafe { DwmQueryThumbnailSourceSize(thumb.id) } {
                        self.draw(&thumb, fit(size, shot.hole), 255);
                        self.previews.push(thumb);
                    }
                }
                // whatever is left in `kept` is unregistered as it drops
            }
            Job::Fly { source, from, to } => {
                if let Some(thumb) = self.register(source) {
                    self.draw(&thumb, from, 255);
                    self.flights.push(Flight { thumb, from, to, began: Instant::now() });
                }
            }
        }
    }

    fn step(&mut self) {
        let mut flights = std::mem::take(&mut self.flights);
        flights.retain(|flight| {
            let t = flight.began.elapsed().as_secs_f64() / FLIGHT.as_secs_f64();
            if t >= 1.0 {
                return false;
            }
            // slow start, fast finish: the window is pulled in, not pushed
            let eased = t * t * (3.0 - 2.0 * t);
            let pulled = eased * eased;
            let opacity = (255.0 * (1.0 - (t - 0.55).max(0.0) / 0.45)).round() as u8;
            self.draw(&flight.thumb, between(flight.from, flight.to, pulled), opacity);
            true
        });
        self.flights = flights;
    }

    fn show_or_hide(&mut self) {
        let wanted = self.busy();
        if wanted != self.shown {
            self.shown = wanted;
            unsafe {
                let _ = ShowWindow(self.hwnd, if wanted { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, message, wparam, lparam)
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
        // No surface of its own, so there is nothing to paint and nothing to see but the
        // thumbnails. Layered plus transparent means the mouse does not know it exists.
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE
                | WS_EX_TOPMOST,
            CLASS,
            w!("Glint overlay"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .ok()?;
        let _ = SetLayeredWindowAttributes(hwnd, Default::default(), 255, LWA_ALPHA);
        if UNSEEN.load(Ordering::SeqCst) {
            super::lens::hide(hwnd, true);
        }
        Some(hwnd)
    }
}

fn run(jobs: Receiver<Job>) {
    let Some(hwnd) = create_window() else {
        crate::config::log("overlay window could not be created, no previews");
        return;
    };
    WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);

    let mut stage = Stage { hwnd, origin: POINT::default(), shown: false, previews: Vec::new(), flights: Vec::new() };
    let mut message = MSG::default();
    loop {
        while let Ok(job) = jobs.try_recv() {
            stage.take(job);
        }
        stage.step();
        stage.show_or_hide();

        unsafe {
            if stage.flights.is_empty() {
                // nothing moving: sleep until the next job
                if !GetMessageW(&mut message, None, 0, 0).as_bool() {
                    break;
                }
                DispatchMessageW(&message);
            } else {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
                // one step for every frame the compositor puts on screen
                let _ = DwmFlush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_window_is_letterboxed_in_its_hole() {
        let hole = RECT { left: 100, top: 100, right: 300, bottom: 220 };
        let placed = fit(SIZE { cx: 1600, cy: 400 }, hole);
        assert_eq!((placed.right - placed.left, placed.bottom - placed.top), (200, 50));
        assert_eq!((placed.left, placed.top), (100, 135));
    }

    #[test]
    fn a_small_window_keeps_its_size() {
        let hole = RECT { left: 0, top: 0, right: 200, bottom: 120 };
        let placed = fit(SIZE { cx: 100, cy: 60 }, hole);
        assert_eq!((placed.left, placed.top, placed.right, placed.bottom), (50, 30, 150, 90));
    }

    #[test]
    fn a_flight_starts_and_ends_where_it_should() {
        let from = RECT { left: 0, top: 0, right: 800, bottom: 600 };
        let to = RECT { left: 900, top: 1000, right: 944, bottom: 1044 };
        assert_eq!(between(from, to, 0.0), from);
        assert_eq!(between(from, to, 1.0), to);
    }
}
