//! Keeps the dock's list of apps in step with the desktop.
//!
//! One thread looks at the open windows a few times a second and whenever something
//! asks it to (a foreground change, a pin, a click on the dock). It only speaks up when
//! the resulting list is actually different from the last one it sent.

use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use super::windows::{self, AppWindow};
use super::{catalog, screentime, DockApp, WindowInfo, APPS_FOLDER};
use crate::shell::thumbs;
use crate::config::{self, Pin};
use crate::shell::sentinel;
use crate::util::Com;
use crate::dock;

static WAKE: OnceLock<Mutex<mpsc::Sender<()>>> = OnceLock::new();
static LATEST: Mutex<Vec<DockApp>> = Mutex::new(Vec::new());

/// Look again now instead of at the next tick.
pub fn nudge() {
    if let Some(wake) = WAKE.get() {
        if let Ok(wake) = wake.lock() {
            let _ = wake.send(());
        }
    }
}

pub fn latest() -> Vec<DockApp> {
    LATEST.lock().map(|apps| apps.clone()).unwrap_or_default()
}

/// The dock icon a window belongs to.
pub fn key_of(hwnd: isize) -> Option<String> {
    let id = hwnd.to_string();
    let apps = LATEST.lock().ok()?;
    apps.iter().find(|app| app.windows.iter().any(|window| window.id == id)).map(|app| app.key.clone())
}

/// The window the user is working in. While the dock itself has focus that is whatever
/// had it just before.
fn front_window(open: &[AppWindow]) -> isize {
    let front = windows::foreground();
    if open.iter().any(|w| w.hwnd == front) {
        return front;
    }
    let before = sentinel::last_foreign_window();
    if open.iter().any(|w| w.hwnd == before && !w.minimized) {
        return before;
    }
    0
}

fn unpinned(key: &str, first: &AppWindow) -> (String, String) {
    if let Some(known) = catalog::lookup(key) {
        return (known.name, known.icon);
    }
    match &first.app_id {
        Some(id) => (first.title.clone(), format!("{APPS_FOLDER}{id}")),
        None => (windows::display_name(&first.exe), first.exe.clone()),
    }
}

fn assemble(pins: &[Pin], open: &[AppWindow], front: isize, order: &mut Vec<String>) -> Vec<DockApp> {
    let mut groups: HashMap<String, Vec<&AppWindow>> = HashMap::new();
    for window in open {
        groups.entry(window.key()).or_default().push(window);
    }

    // Running apps keep the position they first showed up in. Following z-order instead
    // would make icons jump around every time the user switches windows.
    order.retain(|key| groups.contains_key(key));
    for window in open {
        let key = window.key();
        if !order.contains(&key) {
            order.push(key);
        }
    }

    let describe = |group: &[&AppWindow]| -> Vec<WindowInfo> {
        let mut infos: Vec<WindowInfo> = group
            .iter()
            .map(|w| WindowInfo {
                id: w.hwnd.to_string(),
                title: w.title.clone(),
                minimized: w.minimized,
                active: w.hwnd == front,
            })
            .collect();
        infos.sort_by(|a, b| a.id.cmp(&b.id));
        infos
    };

    let mut apps = Vec::with_capacity(pins.len() + order.len());
    for pin in pins {
        let windows = groups.get(&pin.key).map(|g| describe(g)).unwrap_or_default();
        apps.push(DockApp {
            key: pin.key.clone(),
            name: pin.name.clone(),
            icon: pin.icon.clone(),
            launch: pin.launch.clone(),
            pinned: true,
            active: windows.iter().any(|w| w.active),
            windows,
        });
    }
    for key in order.iter() {
        if pins.iter().any(|pin| &pin.key == key) {
            continue;
        }
        let Some(group) = groups.get(key) else { continue };
        let (name, icon) = unpinned(key, group[0]);
        let windows = describe(group);
        apps.push(DockApp {
            key: key.clone(),
            name,
            launch: icon.clone(),
            icon,
            pinned: false,
            active: windows.iter().any(|w| w.active),
            windows,
        });
    }
    apps
}

fn run(app: AppHandle, wake: mpsc::Receiver<()>) {
    // window property stores are COM objects
    let _com = Com::multithreaded();
    let mut order: Vec<String> = Vec::new();
    let mut covered = false;
    let mut looked = Instant::now();
    let mut saved = Instant::now();

    loop {
        let settings = config::get();
        let open = windows::list();
        let apps = assemble(&settings.pins, &open, front_window(&open), &mut order);

        let changed = match LATEST.lock() {
            Ok(mut latest) if *latest != apps => {
                *latest = apps.clone();
                true
            }
            _ => false,
        };
        if changed {
            let _ = app.emit("apps", &apps);
        }

        if settings.minimize_animation {
            thumbs::note_places(open.iter().map(|w| w.hwnd));
        }

        // step aside for games, videos and presentations
        let front = windows::foreground();
        let now_covered = settings.hide_on_fullscreen
            && open.iter().any(|w| w.hwnd == front)
            && windows::covers_screen(front);
        if now_covered != covered {
            covered = now_covered;
            dock::set_obscured(&app, covered);
        }
        if settings.all_monitors {
            crate::mirrors::step(&app, if now_covered { windows::screen_of(front) } else { None });
        }

        // Capped, so a laptop that slept for a night does not book eight hours.
        let since = looked.elapsed().min(Duration::from_secs(2));
        looked = Instant::now();
        if settings.uses("screentime") {
            if let Some(active) = apps.iter().find(|app| app.active) {
                let fullscreen = windows::covers_screen(front);
                screentime::credit(&active.key, &active.name, &active.icon, since.as_millis() as u64, fullscreen);
            }
            if saved.elapsed() > Duration::from_secs(60) {
                saved = Instant::now();
                screentime::save();
            }
        }

        match wake.recv_timeout(Duration::from_millis(400)) {
            Ok(()) => {
                // a burst of foreground events is one change, not twenty
                std::thread::sleep(Duration::from_millis(30));
                while wake.try_recv().is_ok() {}
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel();
    if WAKE.set(Mutex::new(tx)).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("glint-apps".into()).spawn(move || run(app, rx));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(hwnd: isize, exe: &str) -> AppWindow {
        AppWindow { hwnd, title: format!("window {hwnd}"), exe: exe.into(), app_id: None, minimized: false }
    }

    fn pin(key: &str) -> Pin {
        Pin { key: key.into(), name: key.into(), icon: key.into(), launch: key.into() }
    }

    #[test]
    fn pins_come_first_and_collect_their_windows() {
        let open = vec![window(1, "C:\\b.exe"), window(2, "C:\\A.exe"), window(3, "C:\\a.exe")];
        let mut order = Vec::new();
        let apps = assemble(&[pin("c:\\a.exe")], &open, 3, &mut order);

        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].key, "c:\\a.exe");
        assert!(apps[0].pinned && apps[0].active);
        assert_eq!(apps[0].windows.len(), 2);
        assert_eq!(apps[1].key, "c:\\b.exe");
        assert!(!apps[1].pinned && !apps[1].active);
    }

    #[test]
    fn running_apps_keep_their_place_when_focus_moves() {
        let mut order = Vec::new();
        let first = vec![window(1, "C:\\a.exe"), window(2, "C:\\b.exe")];
        assemble(&[], &first, 1, &mut order);

        // b comes to the front, so the window list is now b, a
        let second = vec![window(2, "C:\\b.exe"), window(1, "C:\\a.exe")];
        let apps = assemble(&[], &second, 2, &mut order);
        let keys: Vec<_> = apps.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(keys, ["c:\\a.exe", "c:\\b.exe"]);
    }

    #[test]
    fn a_closed_app_leaves_and_a_pinned_one_stays() {
        let mut order = Vec::new();
        assemble(&[pin("c:\\a.exe")], &[window(1, "C:\\a.exe"), window(2, "C:\\b.exe")], 0, &mut order);
        let apps = assemble(&[pin("c:\\a.exe")], &[], 0, &mut order);
        assert_eq!(apps.len(), 1);
        assert!(apps[0].windows.is_empty());
    }
}
