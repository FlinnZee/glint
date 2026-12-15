//! Master volume of the default playback device.
//!
//! The endpoint is looked up again on every call. That costs next to nothing and means
//! plugging in a headset or switching output just works.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

fn endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let speakers = devices.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        speakers.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

/// `(level 0..1, muted)`, or `None` when the machine has no output device.
pub fn read() -> Option<(f32, bool)> {
    let endpoint = endpoint()?;
    unsafe {
        let level = endpoint.GetMasterVolumeLevelScalar().ok()?;
        let muted = endpoint.GetMute().ok()?.as_bool();
        Some((level, muted))
    }
}

pub fn set_level(level: f32) {
    if let Some(endpoint) = endpoint() {
        unsafe {
            let _ = endpoint.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null());
        }
    }
}

pub fn set_muted(muted: bool) {
    if let Some(endpoint) = endpoint() {
        unsafe {
            let _ = endpoint.SetMute(muted, std::ptr::null());
        }
    }
}
