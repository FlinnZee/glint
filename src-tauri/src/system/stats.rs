//! Processor load, memory, uptime, battery.

use serde::Serialize;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

fn ticks(time: FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}

/// Processor load is a difference between two readings, so somebody has to remember
/// the previous one.
#[derive(Default)]
pub struct Cpu {
    idle: u64,
    busy: u64,
}

impl Cpu {
    /// Percent of all cores in use since the last call.
    pub fn sample(&mut self) -> u8 {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
            return 0;
        }
        // kernel time includes idle time
        let idle = ticks(idle);
        let total = ticks(kernel) + ticks(user);
        let (idle_delta, total_delta) = (idle.saturating_sub(self.idle), total.saturating_sub(self.busy));
        self.idle = idle;
        self.busy = total;
        if total_delta == 0 {
            return 0;
        }
        (100 - (idle_delta * 100 / total_delta).min(100)) as u8
    }
}

pub fn memory() -> u8 {
    let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut status) } {
        Ok(()) => status.dwMemoryLoad.min(100) as u8,
        Err(_) => 0,
    }
}

pub fn uptime_minutes() -> u64 {
    unsafe { GetTickCount64() / 60_000 }
}

pub fn battery() -> Option<Battery> {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    // flag 128: no battery in this machine, 255: unknown
    if status.BatteryFlag & 128 != 0 || status.BatteryFlag == 255 || status.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery { percent: status.BatteryLifePercent, charging: status.ACLineStatus == 1 })
}
