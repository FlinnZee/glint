//! Screen brightness.
//!
//! Two very different mechanisms hide behind one slider. A laptop panel is driven by
//! the display driver and answers on the `\\.\LCD` device. An external monitor has to
//! be asked over DDC/CI, which is slow (tens of milliseconds a call) and which plenty
//! of monitors, docks and KVM switches do not pass through. If neither answers there is
//! no slider.

use std::sync::atomic::{AtomicI32, Ordering};

use windows::core::w;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, POINT};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;

const IOCTL_QUERY_BRIGHTNESS: u32 = 0x0023_0498;
const IOCTL_SET_BRIGHTNESS: u32 = 0x0023_049c;
const GENERIC_READ_WRITE: u32 = 0xC000_0000;

/// DDC/CI is too slow to poll, so the last value read or written is kept here.
/// -1: not asked yet. -2: asked, no answer, do not ask again.
static EXTERNAL: AtomicI32 = AtomicI32::new(-1);

#[repr(C)]
#[derive(Default)]
struct PanelBrightness {
    policy: u8,
    on_ac: u8,
    on_battery: u8,
}

fn panel() -> Option<HANDLE> {
    unsafe {
        CreateFileW(
            w!("\\\\.\\LCD"),
            GENERIC_READ_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()
    }
}

fn read_panel() -> Option<u32> {
    let device = panel()?;
    let mut value = PanelBrightness::default();
    let mut returned = 0u32;
    let read = unsafe {
        let read = DeviceIoControl(
            device,
            IOCTL_QUERY_BRIGHTNESS,
            None,
            0,
            Some(&mut value as *mut PanelBrightness as *mut core::ffi::c_void),
            std::mem::size_of::<PanelBrightness>() as u32,
            Some(&mut returned),
            None,
        );
        let _ = CloseHandle(device);
        read
    };
    read.ok()?;
    // policy bit 1 = the AC value is in effect, bit 2 = the battery one
    Some(if value.policy & 1 != 0 { value.on_ac } else { value.on_battery } as u32)
}

fn write_panel(percent: u32) -> bool {
    let Some(device) = panel() else { return false };
    let level = percent.min(100) as u8;
    let mut value = PanelBrightness { policy: 3, on_ac: level, on_battery: level };
    let mut returned = 0u32;
    unsafe {
        let written = DeviceIoControl(
            device,
            IOCTL_SET_BRIGHTNESS,
            Some(&mut value as *mut PanelBrightness as *const core::ffi::c_void),
            std::mem::size_of::<PanelBrightness>() as u32,
            None,
            0,
            Some(&mut returned),
            None,
        );
        let _ = CloseHandle(device);
        written.is_ok()
    }
}

/// Runs `action` with a DDC/CI handle to the primary monitor.
fn with_external<T>(action: impl FnOnce(HANDLE) -> Option<T>) -> Option<T> {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut count = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).ok()?;
        if count == 0 {
            return None;
        }
        let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
        GetPhysicalMonitorsFromHMONITOR(monitor, &mut physical).ok()?;
        let result = action(physical[0].hPhysicalMonitor);
        let _ = DestroyPhysicalMonitors(&physical);
        result
    }
}

fn read_external() -> Option<u32> {
    with_external(|monitor| unsafe {
        let (mut low, mut now, mut high) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(monitor, &mut low, &mut now, &mut high) == 0 || high <= low {
            return None;
        }
        Some((now.saturating_sub(low)) * 100 / (high - low))
    })
}

fn write_external(percent: u32) -> bool {
    with_external(|monitor| unsafe {
        let (mut low, mut now, mut high) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(monitor, &mut low, &mut now, &mut high) == 0 || high <= low {
            return None;
        }
        let value = low + (high - low) * percent.min(100) / 100;
        (SetMonitorBrightness(monitor, value) != 0).then_some(())
    })
    .is_some()
}

/// Current brightness in percent, `None` when this screen cannot be dimmed from software.
pub fn read() -> Option<u32> {
    if let Some(percent) = read_panel() {
        return Some(percent.min(100));
    }
    match EXTERNAL.load(Ordering::SeqCst) {
        -2 => None,
        -1 => {
            let found = read_external();
            EXTERNAL.store(found.map_or(-2, |p| p as i32), Ordering::SeqCst);
            found
        }
        known => Some(known as u32),
    }
}

pub fn set(percent: u32) {
    let percent = percent.min(100);
    if write_panel(percent) {
        return;
    }
    if EXTERNAL.load(Ordering::SeqCst) != -2 && write_external(percent) {
        EXTERNAL.store(percent as i32, Ordering::SeqCst);
    }
}
