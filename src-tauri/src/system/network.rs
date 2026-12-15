//! What the machine is connected to, and the Bluetooth radio.

use serde::Serialize;
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    /// "wifi", "wired" or "none"
    pub kind: &'static str,
    pub name: String,
    /// 0 to 5, only meaningful for Wi-Fi
    pub bars: u8,
    pub online: bool,
}

impl Default for Network {
    fn default() -> Self {
        Network { kind: "none", name: String::new(), bars: 0, online: false }
    }
}

pub fn read() -> Network {
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return Network::default();
    };
    let wifi = profile.IsWlanConnectionProfile().unwrap_or(false);
    let bars = profile.GetSignalBars().and_then(|bars| bars.Value()).unwrap_or(0);
    let online = profile
        .GetNetworkConnectivityLevel()
        .map(|level| level == NetworkConnectivityLevel::InternetAccess)
        .unwrap_or(false);
    Network {
        kind: if wifi { "wifi" } else { "wired" },
        name: profile.ProfileName().map(|name| name.to_string()).unwrap_or_default(),
        bars: if wifi { bars.min(5) } else { 0 },
        online,
    }
}

fn bluetooth_radio() -> Option<Radio> {
    let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
    radios.into_iter().find(|radio| radio.Kind().ok() == Some(RadioKind::Bluetooth))
}

/// `None` when there is no Bluetooth adapter.
pub fn bluetooth() -> Option<bool> {
    let radio = bluetooth_radio()?;
    Some(radio.State().ok()? == RadioState::On)
}

pub fn set_bluetooth(on: bool) {
    if let Some(radio) = bluetooth_radio() {
        let wanted = if on { RadioState::On } else { RadioState::Off };
        if let Ok(pending) = radio.SetStateAsync(wanted) {
            let _ = pending.join();
        }
    }
}
