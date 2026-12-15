//! Installed apps.
//!
//! The shell keeps a virtual folder, `shell:AppsFolder`, with one entry per thing the
//! Start menu can launch: classic shortcuts and Store apps alike. Reading that folder is
//! a lot less work than walking Start menu directories and package registrations, and it
//! is always in agreement with what the user sees in Start.
//!
//! Everything in here talks to shell COM objects and belongs on the shell thread.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use windows::core::{w, Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, IShellItem2, SHCreateItemFromParsingName,
    SIGDN_NORMALDISPLAY,
};

use super::windows::PKEY_APP_ID;
use super::APPS_FOLDER;
use crate::config::Pin;
use crate::util::wide;

/// System.Link.TargetParsingPath
const PKEY_LINK_TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
    pid: 2,
};

const EXPLORER_ID: &str = "Microsoft.Windows.Explorer";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// Unique per entry. Two shortcuts to the same exe are two entries.
    pub id: String,
    /// What running windows are matched against.
    pub key: String,
    pub name: String,
    pub icon: String,
    pub launch: String,
}

static CACHE: Mutex<Option<(Instant, Vec<Installed>)>> = Mutex::new(None);
const FRESH_FOR: Duration = Duration::from_secs(90);

fn take(text: PWSTR) -> String {
    unsafe {
        let owned = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const core::ffi::c_void));
        owned
    }
}

fn explorer_path() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    format!("{root}\\explorer.exe")
}

fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn describe(item: &IShellItem) -> Option<Installed> {
    unsafe {
        let name = take(item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?);
        if name.trim().is_empty() {
            return None;
        }
        let details: IShellItem2 = item.cast().ok()?;
        let id = take(details.GetString(&PKEY_APP_ID).ok()?);
        if id.is_empty() {
            return None;
        }
        let target = details.GetString(&PKEY_LINK_TARGET).ok().map(take).filter(|t| !t.is_empty());

        // Start menu folders are full of readme files, web links and uninstallers
        if let Some(target) = &target {
            if !matches!(extension(target).as_str(), "exe" | "msc" | "bat" | "cmd" | "") {
                return None;
            }
        }
        let lowered = name.to_lowercase();
        if lowered.starts_with("uninstall") || lowered.ends_with("uninstall") {
            return None;
        }

        let key = match &target {
            Some(target) if extension(target) == "exe" => target.to_lowercase(),
            _ if id == EXPLORER_ID => explorer_path().to_lowercase(),
            _ => id.to_lowercase(),
        };
        let launch = format!("{APPS_FOLDER}{id}");
        Some(Installed { id, key, name, icon: launch.clone(), launch })
    }
}

fn scan() -> Vec<Installed> {
    let mut found = Vec::new();
    unsafe {
        let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:AppsFolder"), None::<&IBindCtx>) else {
            return found;
        };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None::<&IBindCtx>, &BHID_EnumItems) else {
            return found;
        };
        loop {
            let mut slot = [None];
            let mut fetched = 0u32;
            if items.Next(&mut slot, Some(&mut fetched)).is_err() || fetched == 0 {
                break;
            }
            if let Some(entry) = slot[0].take().as_ref().and_then(describe) {
                found.push(entry);
            }
        }
    }
    found.sort_by_key(|entry| entry.name.to_lowercase());
    found.dedup_by(|a, b| a.id == b.id);
    found
}

/// The list the launcher shows. Cached for a while, since apps do not come and go often.
pub fn installed(force: bool) -> Vec<Installed> {
    if !force {
        if let Ok(cache) = CACHE.lock() {
            if let Some((taken, list)) = cache.as_ref() {
                if taken.elapsed() < FRESH_FOR {
                    return list.clone();
                }
            }
        }
    }
    let list = scan();
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), list.clone()));
    }
    list
}

/// Whatever the last scan knew about `key`. Never scans, so it is safe from any thread.
pub fn lookup(key: &str) -> Option<Installed> {
    let cache = CACHE.lock().ok()?;
    let (_, list) = cache.as_ref()?;
    list.iter().find(|entry| entry.key == key).cloned()
}

fn link_target(shortcut: &Path) -> Option<String> {
    let path = wide(&shortcut.to_string_lossy());
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None::<&IBindCtx>).ok()?;
        Some(take(item.GetString(&PKEY_LINK_TARGET).ok()?)).filter(|t| !t.is_empty())
    }
}

/// What the user already has pinned to the Windows taskbar, so the dock does not start
/// out empty. Store apps are pinned through a different mechanism and are not found here.
pub fn taskbar_pins() -> Vec<Pin> {
    let mut pins = Vec::new();

    let explorer = explorer_path();
    pins.push(Pin {
        key: explorer.to_lowercase(),
        name: "File Explorer".into(),
        icon: explorer.clone(),
        launch: explorer,
    });

    let Some(appdata) = std::env::var_os("APPDATA") else { return pins };
    let folder = Path::new(&appdata).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let Ok(entries) = std::fs::read_dir(folder) else { return pins };

    let mut shortcuts: Vec<_> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| extension(&path.to_string_lossy()) == "lnk")
        .collect();
    shortcuts.sort();

    for shortcut in shortcuts {
        let Some(target) = link_target(&shortcut) else { continue };
        if extension(&target) != "exe" || !Path::new(&target).exists() {
            continue;
        }
        let key = target.to_lowercase();
        if pins.iter().any(|pin| pin.key == key) {
            continue;
        }
        let name = shortcut
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| super::windows::display_name(&target));
        pins.push(Pin {
            key,
            name,
            icon: target,
            // through the shortcut, so its arguments and working folder still apply
            launch: shortcut.to_string_lossy().into_owned(),
        });
    }
    pins
}
