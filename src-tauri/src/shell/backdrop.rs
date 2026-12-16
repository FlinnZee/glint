//! The glass.
//!
//! An empty window that sits directly under the dock window, same position, same size.
//! It holds one composition visual per glass surface (the dock, an open panel, a menu),
//! painted with the host backdrop brush and clipped to a rounded rectangle. The
//! compositor blurs whatever is behind those visuals. Nothing is captured and nothing
//! is read back: this process never sees the pixels.
//!
//! The obvious tool for this, the acrylic accent policy, does not work here. On
//! Windows 11 it ignores the window region and always fills the whole window, and it
//! turns into flat grey as soon as the window gets rounded corners.
//!
//! The dock window is made an owned window of this one, which is what pins the two
//! together in z-order.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use windows::core::{w, Interface, BOOL};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    GWLP_HWNDPARENT, HWND_TOPMOST, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, WM_NCHITTEST,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBackdropBrush, CompositionColorBrush, CompositionRoundedRectangleGeometry, Compositor,
    ContainerVisual,
};
use windows_numerics::{Vector2, Vector3};

/// A glass surface in backdrop window coordinates, physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

/// One blurred, tinted, rounded rectangle.
struct Sheet {
    holder: ContainerVisual,
    outline: CompositionRoundedRectangleGeometry,
}

struct Glass {
    compositor: Compositor,
    root: ContainerVisual,
    blur: CompositionBackdropBrush,
    tint: CompositionColorBrush,
    sheets: Vec<Sheet>,
    // Dropping either of these takes the picture off the screen.
    _target: DesktopWindowTarget,
    _queue: Option<DispatcherQueueController>,
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);
static WORKING: AtomicBool = AtomicBool::new(false);

thread_local! {
    // Composition objects belong to the thread that made them, which is the main one.
    static GLASS: RefCell<Option<Glass>> = const { RefCell::new(None) };
}

const HTTRANSPARENT: isize = -1;

fn window() -> Option<HWND> {
    let raw = WINDOW.load(Ordering::SeqCst);
    (raw != 0).then_some(HWND(raw as *mut core::ffi::c_void))
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        // the dock window above handles the mouse
        WM_NCHITTEST => LRESULT(HTTRANSPARENT),
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn build(hwnd: HWND) -> windows::core::Result<Glass> {
    unsafe {
        // Without this the brush paints black. The attribute came with Windows 11, so
        // on Windows 10 this is where we find out and give up.
        let yes = BOOL::from(true);
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            &yes as *const BOOL as *const core::ffi::c_void,
            std::mem::size_of::<BOOL>() as u32,
        )?;

        // A compositor needs a dispatcher queue on its thread. Something else in the
        // process may have made one already, in which case this fails and that is fine.
        let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })
        .ok();

        let compositor = Compositor::new()?;
        let target = compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)?;
        let root = compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;

        let blur = compositor.CreateHostBackdropBrush()?;
        let tint = compositor.CreateColorBrush()?;

        Ok(Glass { compositor, root, blur, tint, sheets: Vec::new(), _target: target, _queue: queue })
    }
}

impl Glass {
    fn add_sheet(&mut self) -> windows::core::Result<()> {
        let c = &self.compositor;
        let fill = Vector2 { X: 1.0, Y: 1.0 };

        let blurred = c.CreateSpriteVisual()?;
        blurred.SetRelativeSizeAdjustment(fill)?;
        blurred.SetBrush(&self.blur)?;

        let smoked = c.CreateSpriteVisual()?;
        smoked.SetRelativeSizeAdjustment(fill)?;
        smoked.SetBrush(&self.tint)?;

        let outline = c.CreateRoundedRectangleGeometry()?;
        let holder = c.CreateContainerVisual()?;
        holder.SetClip(&c.CreateGeometricClipWithGeometry(&outline)?)?;
        let layers = holder.Children()?;
        layers.InsertAtBottom(&blurred)?;
        layers.InsertAtTop(&smoked)?;

        self.root.Children()?.InsertAtTop(&holder)?;
        self.sheets.push(Sheet { holder, outline });
        Ok(())
    }

    fn lay_out(&mut self, panes: &[Pane]) -> windows::core::Result<()> {
        while self.sheets.len() < panes.len() {
            self.add_sheet()?;
        }
        // Sheets are kept and reused. A panel opening and closing would otherwise
        // rebuild its visuals sixty times a second while it animates.
        for (i, sheet) in self.sheets.iter().enumerate() {
            let Some(pane) = panes.get(i) else {
                sheet.holder.SetIsVisible(false)?;
                continue;
            };
            let size = Vector2 { X: pane.width, Y: pane.height };
            let radius = pane.radius.min(pane.width / 2.0).min(pane.height / 2.0).max(0.0);
            sheet.holder.SetOffset(Vector3 { X: pane.x, Y: pane.y, Z: 0.0 })?;
            sheet.holder.SetSize(size)?;
            sheet.outline.SetSize(size)?;
            sheet.outline.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
            sheet.holder.SetIsVisible(true)?;
        }
        Ok(())
    }
}

/// Must run on the main thread, the one that pumps messages for the dock window.
pub fn create() -> Option<HWND> {
    let hwnd = unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let class = w!("GlintBackdrop");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        });
        // No redirection bitmap: the window has no surface of its own to paint on, so
        // whatever is not covered by a visual is simply not there.
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            class,
            w!("Glint glass"),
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

        // nothing to hit until the front end has reported its first shape
        SetWindowRgn(hwnd, Some(CreateRectRgn(0, 0, 0, 0)), false);
        hwnd
    };
    WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);

    match build(hwnd) {
        Ok(glass) => {
            GLASS.with(|slot| *slot.borrow_mut() = Some(glass));
            WORKING.store(true, Ordering::SeqCst);
        }
        Err(err) => crate::config::log(&format!("no blur on this system, using solid glass: {err}")),
    }
    Some(hwnd)
}

/// False on systems where the compositor cannot do this. The front end then draws
/// its surfaces solid.
pub fn available() -> bool {
    WORKING.load(Ordering::SeqCst)
}

/// Makes `dock` an owned window of the backdrop, so it always stays right above it.
pub fn adopt(dock: HWND) {
    if let Some(backdrop) = window() {
        unsafe {
            SetWindowLongPtrW(dock, GWLP_HWNDPARENT, backdrop.0 as isize);
        }
    }
}

pub fn place(x: i32, y: i32, width: i32, height: i32) {
    if let Some(hwnd) = window() {
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, width, height, SWP_NOACTIVATE);
        }
    }
}

pub fn show(visible: bool) {
    if let Some(hwnd) = window() {
        unsafe {
            let _ = ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}

/// Leaves the glass out of anything that reads the screen, see `lens`.
pub fn hide_from_capture(on: bool) {
    if let Some(hwnd) = window() {
        super::lens::hide(hwnd, on);
    }
}

/// `darkness` 0..1 is how strongly the blur is smoked. Main thread only.
pub fn set_look(blur: bool, darkness: f32) {
    GLASS.with(|slot| {
        let slot = slot.borrow();
        let Some(glass) = slot.as_ref() else { return };
        let alpha = (darkness.clamp(0.0, 1.0) * 190.0) as u8 + 24;
        let _ = glass.tint.SetColor(Color { A: alpha, R: 0x10, G: 0x12, B: 0x14 });
        let _ = glass.root.SetIsVisible(blur);
    });
}

/// Moves the sheets of glass to where the surfaces are now. Main thread only.
pub fn set_panes(panes: &[Pane]) {
    let Some(hwnd) = window() else { return };

    GLASS.with(|slot| {
        if let Some(glass) = slot.borrow_mut().as_mut() {
            if let Err(err) = glass.lay_out(panes) {
                crate::config::log(&format!("glass: {err}"));
            }
        }
    });

    // The region is only about the mouse: outside of it the window does not exist and
    // clicks reach the desktop. Plain boxes will do, the rounding is the visuals' job.
    unsafe {
        let shape = CreateRectRgn(0, 0, 0, 0);
        for pane in panes {
            if pane.width <= 0.0 || pane.height <= 0.0 {
                continue;
            }
            let piece = CreateRectRgn(
                pane.x.floor() as i32,
                pane.y.floor() as i32,
                (pane.x + pane.width).ceil() as i32,
                (pane.y + pane.height).ceil() as i32,
            );
            CombineRgn(Some(shape), Some(shape), Some(piece), RGN_OR);
            let _ = DeleteObject(piece.into());
        }
        // the system owns the region after this call, it must not be deleted here
        SetWindowRgn(hwnd, Some(shape), true);
    }
}
