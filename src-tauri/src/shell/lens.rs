//! The picture behind the dock, for liquid glass.
//!
//! Blur is the compositor's work and this process never sees a pixel of it. Bending
//! the picture like a lens is not something the compositor offers, so in liquid mode,
//! and only then, the strip of screen under the glass is copied here, shrunk, and
//! handed to the page, which draws the refraction. One picture is kept, in memory,
//! until the next one replaces it. Nothing is written down and nothing leaves the
//! process.
//!
//! The dock itself must not be in that picture, or it would refract its own image
//! over and over. Windows can leave a window out of everything that reads the screen
//! and that is switched on for the dock's windows while this runs. The price is that
//! the dock is missing from screenshots and recordings too.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::Interface;
use windows::Win32::Foundation::{E_FAIL, E_NOTIMPL, HMODULE, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ,
    D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_MODE_ROTATION_IDENTITY, DXGI_MODE_ROTATION_UNSPECIFIED};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput1, IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_WAIT_TIMEOUT,
    DXGI_OUTDUPL_FRAME_INFO,
};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HMONITOR, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};

use crate::config;

/// The page blurs the picture anyway, so half the size in each direction is plenty.
pub const SHRINK: usize = 2;
/// Room around the glass for the blur to reach into, in screen pixels.
const MARGIN: i32 = 24;
/// At most this often, however busy the screen is.
const PACE: Duration = Duration::from_millis(33);

static ABLE: AtomicBool = AtomicBool::new(false);
static WANTED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static SERIAL: AtomicU32 = AtomicU32::new(0);
/// What the glass covers right now, in screen pixels.
static GLASS: Mutex<Option<RECT>> = Mutex::new(None);
static LATEST: Mutex<Option<Picture>> = Mutex::new(None);

struct Picture {
    serial: u32,
    /// The part of the screen it shows.
    area: RECT,
    width: u32,
    height: u32,
    /// Blue, green, red, unused; the order Windows keeps them in.
    pixels: Vec<u8>,
}

/// Leaves a window out of screenshots, recordings and our own copy of the screen, or
/// puts it back. False when the system would not do it, on Windows 10 before 2004.
pub fn hide(hwnd: HWND, on: bool) -> bool {
    unsafe { SetWindowDisplayAffinity(hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }).is_ok() }
}

/// Remembers whether `hide` worked when it was tried at start.
pub fn note_able(able: bool) {
    ABLE.store(able, Ordering::SeqCst);
}

pub fn able() -> bool {
    ABLE.load(Ordering::SeqCst)
}

/// Where the glass is. `None` while there is none on screen.
pub fn set_glass(area: Option<RECT>) {
    if let Ok(mut glass) = GLASS.lock() {
        *glass = area;
    }
}

pub fn set_enabled(on: bool) {
    WANTED.store(on, Ordering::SeqCst);
    if on && !RUNNING.swap(true, Ordering::SeqCst) {
        let started = std::thread::Builder::new().name("glint-lens".into()).spawn(run);
        if started.is_err() {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
}

/// The newest picture if it is not the one numbered `after`, ready to send to the page:
/// six numbers (serial, left and top relative to `origin`, width, height, shrink factor)
/// followed by the pixels. Only the serial when the page already has it, and a zero
/// when there is no picture at all.
pub fn picture(after: u32, origin: (i32, i32)) -> Vec<u8> {
    let latest = LATEST.lock();
    let Some(picture) = latest.as_ref().ok().and_then(|slot| slot.as_ref()) else { return vec![0; 4] };
    if picture.serial == after {
        return after.to_le_bytes().to_vec();
    }
    let mut bytes = Vec::with_capacity(24 + picture.pixels.len());
    bytes.extend_from_slice(&picture.serial.to_le_bytes());
    bytes.extend_from_slice(&(picture.area.left - origin.0).to_le_bytes());
    bytes.extend_from_slice(&(picture.area.top - origin.1).to_le_bytes());
    bytes.extend_from_slice(&picture.width.to_le_bytes());
    bytes.extend_from_slice(&picture.height.to_le_bytes());
    bytes.extend_from_slice(&(SHRINK as u32).to_le_bytes());
    bytes.extend_from_slice(&picture.pixels);
    bytes
}

/// The glass with some room around it, kept on the monitor and a whole number of
/// shrunk pixels in both directions.
fn frame_around(glass: RECT, screen: RECT) -> Option<RECT> {
    let step = SHRINK as i32;
    let left = (glass.left - MARGIN).max(screen.left);
    let top = (glass.top - MARGIN).max(screen.top);
    let right = (glass.right + MARGIN).min(screen.right);
    let bottom = (glass.bottom + MARGIN).min(screen.bottom);
    let width = (right - left) / step * step;
    let height = (bottom - top) / step * step;
    (width >= step && height >= step).then_some(RECT { left, top, right: left + width, bottom: top + height })
}

/// Makes a picture `SHRINK` times smaller in both directions, each new pixel the mean
/// of the ones it replaces. `pitch` is the length of one row in `rows`, which can be
/// more than the pixels in it.
fn shrink(rows: &[u8], pitch: usize, width: usize, height: usize) -> (usize, usize, Vec<u8>) {
    let (small_width, small_height) = (width / SHRINK, height / SHRINK);
    let mut small = vec![0u8; small_width * small_height * 4];
    let count = (SHRINK * SHRINK) as u32;
    for y in 0..small_height {
        for x in 0..small_width {
            let mut sum = [0u32; 4];
            for dy in 0..SHRINK {
                let row = (y * SHRINK + dy) * pitch;
                for dx in 0..SHRINK {
                    let at = row + (x * SHRINK + dx) * 4;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += rows[at + channel] as u32;
                    }
                }
            }
            let to = (y * small_width + x) * 4;
            for (channel, total) in sum.iter().enumerate() {
                small[to + channel] = ((total + count / 2) / count) as u8;
            }
        }
    }
    (small_width, small_height, small)
}

/// One monitor, opened for reading.
struct Eye {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    copies: IDXGIOutputDuplication,
    /// Where the monitor is on the desktop.
    screen: RECT,
    /// The last whole picture. A new one only comes when something on screen changed,
    /// but the glass can move in between, so this one is held on to.
    kept: Option<ID3D11Texture2D>,
    /// A texture the processor can read, as large as the area last asked for.
    tray: Option<(ID3D11Texture2D, u32, u32)>,
}

impl Eye {
    unsafe fn open(monitor: HMONITOR) -> windows::core::Result<Eye> {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        // the monitor has to be opened through the graphics card it is plugged into
        for card in 0u32.. {
            let Ok(adapter) = factory.EnumAdapters1(card) else { break };
            for port in 0u32.. {
                let Ok(output) = adapter.EnumOutputs(port) else { break };
                let about = output.GetDesc()?;
                if about.Monitor != monitor {
                    continue;
                }
                // a turned screen hands its picture over sideways; not worth the trouble
                if about.Rotation != DXGI_MODE_ROTATION_IDENTITY && about.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED {
                    return Err(E_NOTIMPL.into());
                }
                let mut device = None;
                let mut context = None;
                D3D11CreateDevice(
                    &adapter,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )?;
                let (Some(device), Some(context)) = (device, context) else { return Err(E_FAIL.into()) };
                let copies = output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
                return Ok(Eye { device, context, copies, screen: about.DesktopCoordinates, kept: None, tray: None });
            }
        }
        Err(E_FAIL.into())
    }

    /// Waits a moment for the screen to change. True when it did.
    unsafe fn look(&mut self) -> windows::core::Result<bool> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource: Option<IDXGIResource> = None;
        match self.copies.AcquireNextFrame(40, &mut info, &mut resource) {
            Ok(()) => {}
            Err(err) if err.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
            Err(err) => return Err(err),
        }
        // only the pointer moved, and the pointer is not part of the picture
        let same = info.LastPresentTime == 0 && self.kept.is_some();
        let copied = if same { Ok(false) } else { self.keep(resource).map(|_| true) };
        let _ = self.copies.ReleaseFrame();
        copied
    }

    unsafe fn keep(&mut self, resource: Option<IDXGIResource>) -> windows::core::Result<()> {
        let texture: ID3D11Texture2D = resource.ok_or(E_FAIL)?.cast()?;
        if self.kept.is_none() {
            let mut like = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut like);
            like.Usage = D3D11_USAGE_DEFAULT;
            like.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
            like.CPUAccessFlags = 0;
            like.MiscFlags = 0;
            let mut kept = None;
            self.device.CreateTexture2D(&like, None, Some(&mut kept))?;
            self.kept = kept;
        }
        let kept = self.kept.as_ref().ok_or(E_FAIL)?;
        self.context.CopyResource(kept, &texture);
        Ok(())
    }

    /// Reads `area` out of the kept picture and shrinks it.
    unsafe fn read(&mut self, area: RECT) -> windows::core::Result<(u32, u32, Vec<u8>)> {
        let kept = self.kept.as_ref().ok_or(E_FAIL)?;
        let width = (area.right - area.left) as u32;
        let height = (area.bottom - area.top) as u32;

        if !matches!(&self.tray, Some((_, w, h)) if *w == width && *h == height) {
            let mut like = D3D11_TEXTURE2D_DESC::default();
            kept.GetDesc(&mut like);
            like.Width = width;
            like.Height = height;
            like.Usage = D3D11_USAGE_STAGING;
            like.BindFlags = 0;
            like.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut tray = None;
            self.device.CreateTexture2D(&like, None, Some(&mut tray))?;
            self.tray = Some((tray.ok_or(E_FAIL)?, width, height));
        }
        let Some((tray, _, _)) = &self.tray else { return Err(E_FAIL.into()) };

        let from = D3D11_BOX {
            left: (area.left - self.screen.left) as u32,
            top: (area.top - self.screen.top) as u32,
            front: 0,
            right: (area.right - self.screen.left) as u32,
            bottom: (area.bottom - self.screen.top) as u32,
            back: 1,
        };
        self.context.CopySubresourceRegion(tray, 0, 0, 0, 0, kept, 0, Some(&from));

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        self.context.Map(tray, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let pitch = mapped.RowPitch as usize;
        let rows = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * height as usize);
        let (small_width, small_height, pixels) = shrink(rows, pitch, width as usize, height as usize);
        self.context.Unmap(tray, 0);
        Ok((small_width as u32, small_height as u32, pixels))
    }
}

fn monitor_of(area: RECT) -> HMONITOR {
    unsafe { MonitorFromPoint(POINT { x: area.left, y: area.bottom - 1 }, MONITOR_DEFAULTTOPRIMARY) }
}

fn run() {
    let mut eye: Option<Eye> = None;
    let mut shown: Option<RECT> = None;
    let mut last = Instant::now() - PACE;
    let mut complained = false;

    while WANTED.load(Ordering::SeqCst) {
        let Some(glass) = GLASS.lock().ok().and_then(|glass| *glass) else {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        };

        if eye.is_none() {
            match unsafe { Eye::open(monitor_of(glass)) } {
                Ok(opened) => {
                    eye = Some(opened);
                    shown = None;
                }
                Err(err) => {
                    // The lock screen and a few other things own the screen for a while.
                    // The page falls back to blur as long as no pictures arrive.
                    if !complained {
                        complained = true;
                        config::log(&format!("liquid glass can not read the screen yet: {err}"));
                    }
                    if let Ok(mut latest) = LATEST.lock() {
                        *latest = None;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
        }
        let Some(open) = eye.as_mut() else { continue };

        let changed = match unsafe { open.look() } {
            Ok(changed) => changed,
            Err(_) => {
                // a new resolution, a full-screen game taking over, the lock screen: start again
                eye = None;
                std::thread::sleep(Duration::from_millis(300));
                continue;
            }
        };
        let Some(area) = frame_around(glass, open.screen) else { continue };
        if open.kept.is_none() || (!changed && shown == Some(area)) {
            continue;
        }

        let since = last.elapsed();
        if since < PACE {
            std::thread::sleep(PACE - since);
        }
        match unsafe { open.read(area) } {
            Ok((width, height, pixels)) => {
                let serial = SERIAL.fetch_add(1, Ordering::SeqCst).wrapping_add(1).max(1);
                if let Ok(mut latest) = LATEST.lock() {
                    *latest = Some(Picture { serial, area, width, height, pixels });
                }
                shown = Some(area);
                last = Instant::now();
            }
            Err(_) => eye = None,
        }
    }

    drop(eye);
    if let Ok(mut latest) = LATEST.lock() {
        *latest = None;
    }
    RUNNING.store(false, Ordering::SeqCst);
    // switched back on while this was winding down
    if WANTED.load(Ordering::SeqCst) {
        set_enabled(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_pixels_become_their_mean() {
        // two rows of two pixels, with two spare bytes at the end of each row
        let rows = [
            10, 20, 30, 255, 30, 40, 50, 255, 0, 0, //
            50, 60, 70, 255, 70, 80, 90, 255, 0, 0,
        ];
        let (width, height, small) = shrink(&rows, 10, 2, 2);
        assert_eq!((width, height), (1, 1));
        assert_eq!(small, vec![40, 50, 60, 255]);
    }

    #[test]
    fn an_odd_last_column_is_left_out() {
        let rows = vec![200u8; 3 * 4 * 2];
        let (width, height, small) = shrink(&rows, 12, 3, 2);
        assert_eq!((width, height), (1, 1));
        assert_eq!(small, vec![200, 200, 200, 200]);
    }

    #[test]
    fn the_frame_stays_on_the_screen() {
        let screen = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let dock = RECT { left: 600, top: 1000, right: 1321, bottom: 1070 };
        let area = frame_around(dock, screen).unwrap();
        assert_eq!((area.left, area.top), (576, 976));
        // the bottom would be 1094 and is cut at the screen edge
        assert_eq!(area.bottom, 1080);
        assert_eq!((area.right - area.left) % 2, 0);
        assert!(area.right <= 1345);
    }

    #[test]
    fn glass_that_is_off_the_screen_gives_no_frame() {
        let screen = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let away = RECT { left: 2500, top: 100, right: 2600, bottom: 200 };
        assert_eq!(frame_around(away, screen), None);
    }
}
