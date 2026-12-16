//! Looking for a newer Glint and putting it in place.
//!
//! The check reads `latest.json` from the newest release on GitHub, at most once a day
//! and only while the setting is on. It never installs anything by itself. A newer
//! version is reported to the pages, and when the person asks for it the installer is
//! downloaded, checked against the public key in tauri.conf.json and run.

use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

use crate::config;

const DAY: u64 = 24 * 60 * 60;
/// Where the time of the last check is kept, in the settings folder.
const STAMP: &str = "update-check";

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// Nobody has looked yet.
    Idle,
    Checking,
    Current,
    Available { version: String },
    Downloading { percent: Option<u8> },
    /// The server did not answer, or what came back was not what it should be.
    Failed,
}

static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
static FOUND: Mutex<Option<Update>> = Mutex::new(None);

pub fn status() -> Status {
    STATUS.lock().map(|status| status.clone()).unwrap_or(Status::Idle)
}

fn tell(app: &AppHandle, status: Status) {
    if let Ok(mut now) = STATUS.lock() {
        *now = status.clone();
    }
    let _ = app.emit("update", &status);
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0)
}

/// A day has passed since `last`, or the clock was set back in the meantime.
fn due(last: Option<u64>, now: u64) -> bool {
    match last {
        Some(last) => now < last || now - last >= DAY,
        None => true,
    }
}

fn last_check() -> Option<u64> {
    std::fs::read_to_string(config::file(STAMP)).ok()?.trim().parse().ok()
}

/// For trying the download without replacing anything: with `GLINT_UPDATE_DRY` set, a
/// debug build stops after the signature has been checked.
fn dry_run() -> bool {
    cfg!(debug_assertions) && std::env::var_os("GLINT_UPDATE_DRY").is_some()
}

/// For trying a release before it is published: a debug build reads `latest.json` from
/// the address in `GLINT_UPDATE_FROM` instead of from GitHub.
fn updater(app: &AppHandle) -> tauri_plugin_updater::Result<Updater> {
    let builder = app.updater_builder();
    #[cfg(debug_assertions)]
    if let Some(from) = std::env::var("GLINT_UPDATE_FROM").ok().and_then(|from| from.parse().ok()) {
        return builder.endpoints(vec![from])?.build();
    }
    builder.build()
}

pub async fn check(app: &AppHandle) -> Status {
    if matches!(status(), Status::Checking | Status::Downloading { .. }) {
        return status();
    }
    tell(app, Status::Checking);
    let _ = std::fs::write(config::file(STAMP), now().to_string());

    let answer = match updater(app) {
        Ok(updater) => updater.check().await,
        Err(err) => Err(err),
    };
    let found = match answer {
        Ok(Some(update)) => {
            let version = update.version.clone();
            if let Ok(mut found) = FOUND.lock() {
                *found = Some(update);
            }
            Status::Available { version }
        }
        Ok(None) => Status::Current,
        Err(err) => {
            config::log(&format!("update check: {err}"));
            Status::Failed
        }
    };
    tell(app, found.clone());
    found
}

/// Downloads the version `check` found and runs its installer. Does not come back when
/// that works: the installer needs this program gone.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update = FOUND.lock().ok().and_then(|found| found.clone()).ok_or("no update was found")?;
    if matches!(status(), Status::Downloading { .. }) {
        return Ok(());
    }
    tell(app, Status::Downloading { percent: None });

    let mut have: u64 = 0;
    let mut shown = None;
    let page = app.clone();
    let download = update.download(
        move |piece, whole| {
            have += piece as u64;
            let percent = whole.filter(|whole| *whole > 0).map(|whole| (have * 100 / whole).min(100) as u8);
            if percent != shown {
                shown = percent;
                tell(&page, Status::Downloading { percent });
            }
        },
        || {},
    );
    // a signature that does not match the key ends up here as well
    let installer = match download.await {
        Ok(installer) => installer,
        Err(err) => {
            config::log(&format!("update download: {err}"));
            tell(app, Status::Failed);
            return Err(err.to_string());
        }
    };

    if dry_run() {
        config::log(&format!("update {} downloaded and verified, {} bytes; dry run, not installing", update.version, installer.len()));
        tell(app, Status::Available { version: update.version.clone() });
        return Ok(());
    }

    // The plugin ends this process the moment the installer is running, so the taskbar
    // and the rest of the desktop have to be handed back before that.
    crate::leave_desktop();
    if let Err(err) = update.install(installer) {
        config::log(&format!("update install: {err}"));
        // the desktop is already given back; a fresh start takes it again
        app.restart();
    }
    Ok(())
}

/// Looks once a day while the setting is on.
pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("glint-updates".into()).spawn(move || {
        // nobody is waiting for this while the dock is still coming up
        std::thread::sleep(Duration::from_secs(90));
        loop {
            if config::get().check_updates && due(last_check(), now()) {
                tauri::async_runtime::block_on(check(&app));
            }
            std::thread::sleep(Duration::from_secs(30 * 60));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_due_once_a_day() {
        assert!(due(None, 1_000_000));
        assert!(!due(Some(1_000_000), 1_000_000 + DAY - 1));
        assert!(due(Some(1_000_000), 1_000_000 + DAY));
    }

    #[test]
    fn a_clock_set_back_does_not_block_the_check_for_good() {
        assert!(due(Some(2_000_000), 1_000_000));
    }

    #[test]
    fn the_page_gets_the_state_by_name() {
        let available = serde_json::to_value(Status::Available { version: "0.3.0".into() }).unwrap();
        assert_eq!(available, serde_json::json!({ "state": "available", "version": "0.3.0" }));
        let busy = serde_json::to_value(Status::Downloading { percent: None }).unwrap();
        assert_eq!(busy, serde_json::json!({ "state": "downloading", "percent": null }));
    }
}
