//! The commands the front end can call. Kept thin: each one hands over to the module
//! that knows how to do the work.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::apps::{self, catalog, icons, screentime, watcher, windows, DockApp};
use crate::config::{self, Pin, Settings};
use crate::shell::{backdrop, lens, sentinel, workarea};
use crate::system::{self, audio, brightness, clipboard, drives, media, network, power, Pulse};
use crate::shell::{thumbs, tray};
use crate::startbutton;
use crate::util::{on_shell_thread, post_to_shell_thread};
use crate::dock;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct About {
    version: &'static str,
    author: &'static str,
    repository: &'static str,
    data_folder: String,
    /// Whether this system can blur what is behind the dock.
    blur: bool,
    /// Whether it can do liquid glass, which needs the dock kept out of screen captures.
    liquid: bool,
}

#[tauri::command]
pub fn about() -> About {
    About {
        version: env!("CARGO_PKG_VERSION"),
        author: "DRV0iD (NiMAA)",
        repository: env!("CARGO_PKG_REPOSITORY"),
        data_folder: config::dir().to_string_lossy().into_owned(),
        blur: backdrop::available(),
        liquid: lens::able(),
    }
}

#[tauri::command]
pub fn settings() -> Settings {
    config::get()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, changes: Value) -> Result<Settings, String> {
    let before = config::get();
    let after = config::patch(changes)?;
    crate::apply_settings(&app, &before, &after);
    Ok(after)
}

// Not async on purpose: synchronous commands run on the main thread, which is the
// thread that owns the backdrop window.
#[tauri::command]
pub fn set_shape(glass: Vec<[f64; 5]>, hot: Vec<[f64; 4]>) {
    dock::set_shape(&glass, &hot);
}

/// The picture behind the glass for liquid mode, as raw bytes. See `lens::picture`.
#[tauri::command(async)]
pub fn lens_frame(after: u32) -> tauri::ipc::Response {
    tauri::ipc::Response::new(lens::picture(after, dock::origin()))
}

#[tauri::command]
pub fn update_status() -> crate::updates::Status {
    crate::updates::status()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> crate::updates::Status {
    crate::updates::check(&app).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    crate::updates::install(&app).await
}

/// From the page of a dock on another screen: how large its bar is, in CSS pixels.
#[tauri::command]
pub fn mirror_size(window: tauri::WebviewWindow, width: f64, height: f64, fill: bool) {
    crate::mirrors::resized(&window, width, height, fill);
}

#[tauri::command]
pub fn dock_ready(app: AppHandle) {
    dock::reveal(&app);
}

/// How much of the bottom edge the dock wants kept free of maximised windows, in
/// CSS pixels.
#[tauri::command]
pub fn reserve(height: f64) {
    let settings = config::get();
    let wanted = if settings.reserve_space && !settings.auto_hide { dock::to_physical(height) } else { 0 };
    workarea::request(wanted);
}

#[tauri::command]
pub fn focus_dock(app: AppHandle) {
    dock::focus(&app);
}

#[tauri::command]
pub fn release_focus(app: AppHandle) {
    dock::release_focus(&app);
}

#[tauri::command]
pub fn apps() -> Vec<DockApp> {
    watcher::latest()
}

#[tauri::command]
pub fn pulse() -> Pulse {
    system::latest()
}

#[tauri::command]
pub async fn icon(source: String) -> Option<String> {
    on_shell_thread(move || icons::data_url(&source)).await.flatten()
}

#[tauri::command]
pub async fn installed_apps(refresh: bool) -> Vec<catalog::Installed> {
    on_shell_thread(move || catalog::installed(refresh)).await.unwrap_or_default()
}

#[tauri::command]
pub fn launch(target: String) {
    post_to_shell_thread(move || apps::launch(&target));
}

/// A click on a dock icon. Starts the app if it is not running, brings it forward if it
/// is, and tucks it away if it was already in front. `fresh` forces a new instance.
#[tauri::command]
pub fn app_clicked(key: String, fresh: bool) {
    let open = windows::list();
    let mine: Vec<&windows::AppWindow> = open.iter().filter(|w| w.key() == key).collect();

    if mine.is_empty() || fresh {
        if let Some(app) = watcher::latest().into_iter().find(|app| app.key == key) {
            post_to_shell_thread(move || apps::launch(&app.launch));
        }
        return;
    }

    // The dock has focus by now, so "in front" means in front before the click.
    let front = sentinel::last_foreign_window();
    match mine.iter().position(|w| w.hwnd == front && !w.minimized) {
        Some(_) if mine.len() == 1 => windows::minimize(front),
        Some(_) => {
            // several windows: step through them in a stable order
            let mut handles: Vec<isize> = mine.iter().map(|w| w.hwnd).collect();
            handles.sort();
            let at = handles.iter().position(|h| *h == front).unwrap_or(0);
            windows::activate(handles[(at + 1) % handles.len()]);
        }
        // `list` is front to back, so the first one is the most recently used
        None => windows::activate(mine[0].hwnd),
    }
    watcher::nudge();
}

#[tauri::command]
pub fn window_action(id: String, action: String) -> Result<(), String> {
    let hwnd: isize = id.parse().map_err(|_| "bad window id".to_string())?;
    if !windows::exists(hwnd) {
        return Err("that window is gone".into());
    }
    match action.as_str() {
        "focus" => windows::activate(hwnd),
        "minimize" => windows::minimize(hwnd),
        "close" => windows::close(hwnd),
        other => return Err(format!("unknown window action: {other}")),
    }
    watcher::nudge();
    Ok(())
}

fn pins_changed(app: &AppHandle, after: Settings) {
    crate::announce_settings(app, &after);
    watcher::nudge();
}

#[tauri::command]
pub fn pin(app: AppHandle, key: String, name: String, icon: String, launch: String) {
    let after = config::update(|settings| {
        if !settings.pins.iter().any(|pin| pin.key == key) {
            settings.pins.push(Pin { key, name, icon, launch });
        }
    });
    pins_changed(&app, after);
}

#[tauri::command]
pub fn unpin(app: AppHandle, key: String) {
    let after = config::update(|settings| settings.pins.retain(|pin| pin.key != key));
    pins_changed(&app, after);
}

#[tauri::command]
pub fn move_pin(app: AppHandle, key: String, to: usize) {
    let after = config::update(|settings| {
        if let Some(from) = settings.pins.iter().position(|pin| pin.key == key) {
            let pin = settings.pins.remove(from);
            let to = to.min(settings.pins.len());
            settings.pins.insert(to, pin);
        }
    });
    pins_changed(&app, after);
}

#[tauri::command]
pub async fn set_volume(percent: u8) {
    on_shell_thread(move || audio::set_level(percent.min(100) as f32 / 100.0)).await;
}

#[tauri::command]
pub async fn set_muted(muted: bool) {
    on_shell_thread(move || audio::set_muted(muted)).await;
}

#[tauri::command]
pub async fn set_brightness(percent: u32) {
    on_shell_thread(move || brightness::set(percent)).await;
}

#[tauri::command]
pub async fn set_bluetooth(on: bool) {
    on_shell_thread(move || network::set_bluetooth(on)).await;
}

#[tauri::command]
pub async fn media_control(action: String) {
    on_shell_thread(move || media::control(&action)).await;
}

#[tauri::command]
pub fn media_cover() -> Option<String> {
    media::cover()
}

#[tauri::command]
pub fn power_action(action: String) -> Result<(), String> {
    power::run(&action)
}

#[derive(Deserialize)]
pub struct Hole {
    /// a window id, as the app list gives it
    id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Puts live pictures of windows into the given rectangles of the dock window.
/// An empty list takes them away.
#[tauri::command]
pub fn show_previews(holes: Vec<Hole>) {
    if !holes.is_empty() && !config::get().previews {
        return;
    }
    // only windows the dock itself lists, whatever the page asks for
    let known: Vec<String> = watcher::latest().into_iter().flat_map(|app| app.windows).map(|window| window.id).collect();
    let shots = holes
        .into_iter()
        .filter(|hole| known.contains(&hole.id))
        .filter_map(|hole| {
            let source = hole.id.parse::<isize>().ok()?;
            let hole = dock::to_screen(hole.x, hole.y, hole.width, hole.height)?;
            Some(thumbs::Shot { source, hole })
        })
        .collect();
    thumbs::previews(shots);
}

/// `[key, x, y, width, height]` for every icon on the dock, in CSS pixels.
#[tauri::command]
pub fn set_icon_spots(spots: Vec<(String, f64, f64, f64, f64)>) {
    let spots = spots
        .into_iter()
        .filter_map(|(key, x, y, width, height)| Some((key, dock::to_screen(x, y, width, height)?)))
        .collect();
    dock::set_spots(spots);
}

#[derive(Serialize)]
pub struct Tray {
    /// False while the Windows taskbar is in charge of its own icons.
    active: bool,
    icons: Vec<tray::Shown>,
}

#[tauri::command]
pub fn tray_icons() -> Tray {
    Tray { active: tray::active(), icons: tray::list() }
}

#[tauri::command]
pub fn tray_press(id: u32, button: String) {
    let press = match button.as_str() {
        "right" => tray::Press::Right,
        "double" => tray::Press::Double,
        _ => tray::Press::Left,
    };
    tray::press(id, press);
}

#[tauri::command]
pub async fn start_image() -> Option<String> {
    tauri::async_runtime::spawn_blocking(startbutton::picture).await.ok().flatten()
}

/// Opens the file picker. The settings come back unchanged if nothing was picked.
#[tauri::command]
pub async fn choose_start_image(app: AppHandle) -> Result<Settings, String> {
    let picked = tauri::async_runtime::spawn_blocking(startbutton::choose).await.map_err(|err| err.to_string())??;
    let Some(name) = picked else { return Ok(config::get()) };
    let after = config::update(|settings| settings.start_image = Some(name));
    crate::announce_settings(&app, &after);
    Ok(after)
}

#[tauri::command]
pub fn clear_start_image(app: AppHandle) -> Settings {
    let after = config::update(|settings| settings.start_image = None);
    startbutton::forget();
    crate::announce_settings(&app, &after);
    after
}

#[tauri::command]
pub fn clipboard_items() -> Vec<clipboard::Item> {
    clipboard::items()
}

#[tauri::command]
pub fn clipboard_paste(id: u32) {
    clipboard::paste(id);
}

#[tauri::command]
pub fn clipboard_remove(id: u32) -> Vec<clipboard::Item> {
    clipboard::remove(id);
    clipboard::items()
}

#[tauri::command]
pub fn clipboard_clear() {
    clipboard::clear();
}

#[tauri::command]
pub async fn drives() -> Vec<drives::Drive> {
    on_shell_thread(drives::list).await.unwrap_or_default()
}

#[tauri::command]
pub async fn eject_drive(letter: String) -> Result<Vec<drives::Drive>, String> {
    on_shell_thread(move || drives::eject(&letter).map(|()| drives::list()))
        .await
        .unwrap_or_else(|| Err("could not reach the shell thread".into()))
}

#[tauri::command]
pub fn screen_time() -> screentime::Report {
    screentime::report()
}

#[tauri::command]
pub fn reset_screen_time() -> screentime::Report {
    screentime::reset();
    screentime::report()
}

/// The front end names a page, it never gets to pass a URI of its own.
#[tauri::command]
pub fn open_page(page: String) -> Result<(), String> {
    let target = match page.as_str() {
        "wifi" => "ms-settings:network-wifi",
        "network" => "ms-settings:network-status",
        "bluetooth" => "ms-settings:bluetooth",
        "sound" => "ms-settings:sound",
        "display" => "ms-settings:display",
        "nightlight" => "ms-settings:nightlight",
        "datetime" => "ms-settings:dateandtime",
        "snip" => "ms-screenclip:",
        "taskmanager" => "taskmgr.exe",
        "project" => env!("CARGO_PKG_REPOSITORY"),
        "data" => {
            let folder = config::dir().to_string_lossy().into_owned();
            post_to_shell_thread(move || apps::launch(&folder));
            return Ok(());
        }
        other => return Err(format!("unknown page: {other}")),
    };
    post_to_shell_thread(move || apps::launch(target));
    Ok(())
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    crate::open_settings(&app);
}

#[tauri::command]
pub fn close_settings(app: AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.close();
    }
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    crate::quit(&app);
}
