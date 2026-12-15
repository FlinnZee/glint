//! USB sticks and external disks, and "Safely remove hardware" for them.
//!
//! Ejecting asks Plug and Play to remove the device, the same request the notification
//! area icon makes. Nothing is forced: if a program still has a file open on the drive,
//! Windows refuses and the drive stays.

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Parent, CM_Request_Device_EjectW, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW, CR_SUCCESS, DIGCF_DEVICEINTERFACE,
    DIGCF_PRESENT, PNP_VETO_TYPE, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    SP_DEVINFO_DATA,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    BusTypeUsb, CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceProperty, GUID_DEVINTERFACE_DISK, IOCTL_STORAGE_GET_DEVICE_NUMBER,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY,
};
use windows::Win32::System::IO::DeviceIoControl;

use crate::util::{from_wide, wide};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    /// `E`, without the colon
    pub letter: String,
    pub label: String,
    pub total: u64,
    pub free: u64,
}

/// A handle that only allows asking the device about itself, which any user may do.
struct Device(HANDLE);

impl Device {
    fn open(path: &str) -> Option<Device> {
        let path = wide(path);
        unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .ok()
            .map(Device)
        }
    }

    fn volume(letter: char) -> Option<Device> {
        Device::open(&format!("\\\\.\\{letter}:"))
    }

    fn number(&self) -> Option<STORAGE_DEVICE_NUMBER> {
        let mut number = STORAGE_DEVICE_NUMBER::default();
        let mut returned = 0u32;
        unsafe {
            DeviceIoControl(
                self.0,
                IOCTL_STORAGE_GET_DEVICE_NUMBER,
                None,
                0,
                Some(&mut number as *mut _ as *mut core::ffi::c_void),
                std::mem::size_of::<STORAGE_DEVICE_NUMBER>() as u32,
                Some(&mut returned),
                None,
            )
            .ok()?;
        }
        Some(number)
    }

    fn on_usb(&self) -> bool {
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        // the descriptor is followed by strings we do not need, but it has to fit
        let mut out = [0u8; 1024];
        let mut returned = 0u32;
        unsafe {
            let asked = DeviceIoControl(
                self.0,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(&query as *const _ as *const core::ffi::c_void),
                std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
                Some(out.as_mut_ptr() as *mut core::ffi::c_void),
                out.len() as u32,
                Some(&mut returned),
                None,
            );
            if asked.is_err() || (returned as usize) < std::mem::size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
                return false;
            }
            let descriptor = std::ptr::read_unaligned(out.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR);
            descriptor.BusType == BusTypeUsb
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn describe(letter: char) -> Option<Drive> {
    let root = wide(&format!("{letter}:\\"));
    let root = PCWSTR(root.as_ptr());
    let kind = unsafe { GetDriveTypeW(root) };
    let external = match kind {
        DRIVE_REMOVABLE => true,
        DRIVE_FIXED => Device::volume(letter).is_some_and(|device| device.on_usb()),
        _ => false,
    };
    if !external {
        return None;
    }

    let (mut total, mut free) = (0u64, 0u64);
    // fails for a card reader with no card in it, which is not a drive worth listing
    unsafe { GetDiskFreeSpaceExW(root, None, Some(&mut total), Some(&mut free)).ok()? };

    let mut name = [0u16; 64];
    let label = unsafe {
        match GetVolumeInformationW(root, Some(&mut name), None, None, None, None) {
            Ok(()) => from_wide(&name),
            Err(_) => String::new(),
        }
    };
    Some(Drive { letter: letter.to_string(), label, total, free })
}

pub fn list() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    // A and B are floppy letters, and asking about them can spin up hardware that is not there
    ('C'..='Z').filter(|letter| mask & (1 << (*letter as u32 - 'A' as u32)) != 0).filter_map(describe).collect()
}

/// The Plug and Play node of the disk a volume lives on.
fn disk_node(wanted: &STORAGE_DEVICE_NUMBER) -> Option<u32> {
    unsafe {
        let set = SetupDiGetClassDevsW(
            Some(&GUID_DEVINTERFACE_DISK),
            PCWSTR::null(),
            None,
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
        .ok()?;

        let mut found = None;
        for index in 0..64 {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(set, None, &GUID_DEVINTERFACE_DISK, index, &mut interface).is_err() {
                break;
            }

            // The detail struct ends in a path of unknown length. u64s keep it aligned.
            let mut buffer = [0u64; 160];
            let detail = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut info = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            let size = std::mem::size_of_val(&buffer) as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &interface, Some(detail), size, None, Some(&mut info)).is_err() {
                continue;
            }

            let path = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let room = (size as usize - 4) / 2;
            let path = from_wide(std::slice::from_raw_parts(path, room));
            let Some(number) = Device::open(&path).and_then(|device| device.number()) else { continue };
            if number.DeviceType == wanted.DeviceType && number.DeviceNumber == wanted.DeviceNumber {
                found = Some(info.DevInst);
                break;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
        found
    }
}

fn request_eject(node: u32) -> bool {
    let mut veto = PNP_VETO_TYPE::default();
    let mut culprit = [0u16; 260];
    let asked = unsafe { CM_Request_Device_EjectW(node, Some(&mut veto), Some(&mut culprit), 0) };
    asked == CR_SUCCESS && veto.0 == 0
}

pub fn eject(letter: &str) -> Result<(), String> {
    let letter = letter.chars().next().filter(|c| c.is_ascii_alphabetic()).ok_or("not a drive letter")?;
    let letter = letter.to_ascii_uppercase();
    // only what `list` would show: never the system disk, whatever the caller sends
    if describe(letter).is_none() {
        return Err("that drive cannot be ejected".into());
    }

    let number = Device::volume(letter).and_then(|device| device.number()).ok_or("the drive did not answer")?;
    let disk = disk_node(&number).ok_or("the drive was not found among the disks")?;

    // The disk hangs off the USB device, and that is the thing to remove. A few card
    // readers only accept the request on the disk itself.
    let mut parent = 0u32;
    let has_parent = unsafe { CM_Get_Parent(&mut parent, disk, 0) } == CR_SUCCESS;
    if (has_parent && request_eject(parent)) || request_eject(disk) {
        Ok(())
    } else {
        Err("in use".into())
    }
}
