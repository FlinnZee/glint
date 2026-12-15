//! The state of the machine, sampled on one thread and sent to the dock as a "pulse".

pub mod audio;
pub mod brightness;
pub mod clipboard;
pub mod drives;
pub mod media;
pub mod network;
pub mod power;
pub mod stats;

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::util::Com;

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Pulse {
    pub cpu: u8,
    pub memory: u8,
    pub uptime: u64,
    pub battery: Option<stats::Battery>,
    /// 0 to 100, `None` without an output device
    pub volume: Option<u8>,
    pub muted: bool,
    pub brightness: Option<u32>,
    pub network: network::Network,
    pub bluetooth: Option<bool>,
    pub media: Option<media::Media>,
}

static LATEST: Mutex<Option<Pulse>> = Mutex::new(None);

pub fn latest() -> Pulse {
    LATEST.lock().ok().and_then(|pulse| pulse.clone()).unwrap_or_default()
}

fn run(app: AppHandle) {
    let _com = Com::multithreaded();
    let mut cpu = stats::Cpu::default();
    let mut media = media::Reader::new();
    let mut pulse = Pulse::default();
    cpu.sample();

    // Not everything changes at the same pace. Volume and playback are read twice a
    // second so the UI follows the keyboard keys, the rest far less often.
    let mut beat: u64 = 0;
    loop {
        if let Some((level, muted)) = audio::read() {
            pulse.volume = Some((level * 100.0).round() as u8);
            pulse.muted = muted;
        } else {
            pulse.volume = None;
        }
        pulse.media = media.read();

        if beat.is_multiple_of(4) {
            pulse.cpu = cpu.sample();
            pulse.memory = stats::memory();
            pulse.uptime = stats::uptime_minutes();
        }
        if beat.is_multiple_of(10) {
            pulse.network = network::read();
            pulse.bluetooth = network::bluetooth();
            pulse.battery = stats::battery();
            pulse.brightness = brightness::read();
        }

        let changed = match LATEST.lock() {
            Ok(mut latest) if latest.as_ref() != Some(&pulse) => {
                *latest = Some(pulse.clone());
                true
            }
            _ => false,
        };
        if changed {
            let _ = app.emit("pulse", &pulse);
        }

        beat += 1;
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("glint-pulse".into()).spawn(move || run(app));
}
