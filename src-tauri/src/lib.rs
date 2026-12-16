mod apps;
mod config;
mod dock;
mod ipc;
mod mirrors;
mod shell;
mod startbutton;
mod system;
mod updates;
mod util;

use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;

use config::{Glass, Settings};
use shell::sentinel::Signal;
use shell::{autostart, backdrop, guard, lens, sentinel, taskbar, thumbs, tray, winkey};

pub const GUARD_FLAG: &str = guard::FLAG;

pub const RESTORE_FLAG: &str = "--restore";

pub fn run_guard(pid: u32) {
    guard::run(pid);
}

/// Stops a running dock the polite way and makes sure the desktop is back to normal.
/// Installers end processes outright, which would skip all of that.
pub fn restore() {
    sentinel::ask_to_quit(Duration::from_secs(5));
    shell::workarea::remove_leftovers();
    shell::motion::give_back();
    taskbar::repair_leftovers();
}

/// Two docks fighting over one taskbar is not a state worth supporting.
fn already_running() -> bool {
    unsafe {
        match CreateMutexW(None, true, w!("Local\\GlintDock")) {
            // the handle is leaked on purpose, it has to live as long as the process
            Ok(_) => GetLastError() == ERROR_ALREADY_EXISTS,
            Err(_) => false,
        }
    }
}

fn seed_pins() {
    if config::get().seeded {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    util::post_to_shell_thread(move || {
        let _ = tx.send(apps::catalog::taskbar_pins());
    });
    let pins = rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
    config::update(|settings| {
        if settings.pins.is_empty() {
            settings.pins = pins;
        }
        settings.seeded = true;
    });
}

fn set_minimise_animation(on: bool) {
    if on {
        shell::motion::take_over();
    } else {
        shell::motion::give_back();
        thumbs::forget_places();
    }
}

/// The Windows taskbar shows its own icons for as long as it is there.
fn relays_tray(settings: &Settings) -> bool {
    settings.uses("tray") && settings.replace_taskbar
}

/// With the Windows taskbar still in use, Start keeps its key.
fn takes_windows_key(settings: &Settings) -> bool {
    settings.win_key && settings.replace_taskbar
}

pub(crate) fn announce_settings(app: &AppHandle, settings: &Settings) {
    let _ = app.emit("settings", settings);
}

/// Carries out whatever a settings change implies outside the front end.
pub(crate) fn apply_settings(app: &AppHandle, before: &Settings, after: &Settings) {
    if before.replace_taskbar != after.replace_taskbar {
        if after.replace_taskbar {
            taskbar::take_over();
        } else {
            taskbar::give_back();
        }
        // the dock sits on the screen edge or on top of the taskbar, depending
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || dock::place(&handle));
    }
    if before.autostart != after.autostart {
        autostart::set(after.autostart);
    }
    if before.glass != after.glass || before.tint != after.tint {
        backdrop::set_look(after.glass != Glass::Solid, after.tint);
    }
    if before.glass != after.glass {
        set_liquid(app, after.glass == Glass::Liquid);
    }
    if before.pins != after.pins || before.hide_on_fullscreen != after.hide_on_fullscreen {
        apps::watcher::nudge();
    }
    system::clipboard::set_enabled(after.uses("clipboard"));
    winkey::set_enabled(takes_windows_key(after));
    tray::set_enabled(relays_tray(after));
    if before.minimize_animation != after.minimize_animation {
        set_minimise_animation(after.minimize_animation);
    }
    if before.all_monitors != after.all_monitors {
        mirrors::sync(app);
    }
    if before.previews && !after.previews {
        thumbs::previews(Vec::new());
    }
    announce_settings(app, after);
}

/// Liquid glass reads the screen, and the dock has to be out of that picture first.
fn set_liquid(app: &AppHandle, on: bool) {
    let on = on && lens::able();
    if on && !dock::hide_from_capture(app, true) {
        dock::hide_from_capture(app, false);
        return;
    }
    lens::set_enabled(on);
    if !on {
        dock::hide_from_capture(app, false);
    }
}

pub(crate) fn open_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // Building a window from the main thread while it is busy handling a command or a
    // menu click deadlocks on Windows, so do it from a thread of its own.
    let app = app.clone();
    std::thread::spawn(move || {
        let built = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("index.html?view=settings".into()))
            .title("Glint settings")
            .inner_size(860.0, 620.0)
            .min_inner_size(720.0, 520.0)
            .decorations(false)
            .center()
            .build();
        match built {
            Ok(window) => {
                let _ = app.run_on_main_thread(move || {
                    if let Ok(hwnd) = window.hwnd() {
                        shell::ignore_menu_key(hwnd);
                    }
                });
            }
            Err(err) => config::log(&format!("settings window: {err}")),
        }
    });
}

/// Everything that has to be undone before the program goes away.
pub(crate) fn leave_desktop() {
    apps::screentime::save();
    taskbar::leaving();
    shell::release_desktop();
}

pub(crate) fn quit(app: &AppHandle) {
    leave_desktop();
    app.exit(0);
}

fn on_signal(app: &AppHandle, signal: Signal) {
    match signal {
        Signal::Restore => {
            config::log("restore requested, quitting");
            quit(app);
        }
        Signal::SessionEnding => {
            apps::screentime::save();
            taskbar::leaving();
            shell::release_desktop();
        }
        Signal::ShellRestarted | Signal::ScreenChanged => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || dock::place(&handle));
            let _ = app.emit("screen", ());
            mirrors::sync(app);
            apps::watcher::nudge();
        }
        Signal::Foreground => apps::watcher::nudge(),
        Signal::Minimised(hwnd) => {
            if !config::get().minimize_animation {
                return;
            }
            let icon = apps::watcher::key_of(hwnd).and_then(|key| dock::spot(&key));
            if let Some(icon) = icon {
                thumbs::fly(hwnd, icon);
            }
        }
        Signal::Drives => {
            // the volume takes a moment to mount after the device shows up
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(900));
                let _ = handle.emit("drives", system::drives::list());
            });
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Restore taskbar and quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &PredefinedMenuItem::separator(app)?, &quit_item])?;

    let mut tray = TrayIconBuilder::with_id("glint")
        .tooltip("Glint")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "settings" => open_settings(app),
            "quit" => quit(app),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn setup(app: &AppHandle) {
    let settings = config::get();

    if let Err(err) = build_tray(app) {
        config::log(&format!("tray icon: {err}"));
    }

    dock::prepare(app);
    backdrop::set_look(settings.glass != Glass::Solid, settings.tint);
    // Try once whether this Windows can leave a window out of the screen's picture.
    // Liquid glass is only offered where it can.
    lens::note_able(dock::hide_from_capture(app, true));
    dock::hide_from_capture(app, false);
    set_liquid(app, settings.glass == Glass::Liquid);

    guard::spawn();
    system::clipboard::set_enabled(settings.uses("clipboard"));
    let handle = app.clone();
    system::clipboard::start(move || {
        let _ = handle.emit("clipboard", system::clipboard::items());
    });
    let handle = app.clone();
    winkey::start(move || {
        let _ = handle.emit("launcher", ());
    });
    winkey::set_enabled(takes_windows_key(&settings));
    tray::set_enabled(relays_tray(&settings));
    // also when it is off: an earlier run may have died with the system animation taken
    set_minimise_animation(settings.minimize_animation);
    let handle = app.clone();
    sentinel::start(move |signal| on_signal(&handle, signal));

    if settings.replace_taskbar {
        taskbar::take_over();
    }
    dock::place(app);
    mirrors::sync(app);
    updates::start(app.clone());
    dock::watch_pointer(app.clone());

    apps::watcher::start(app.clone());
    system::start(app.clone());

    // the first scan of installed apps takes a moment, get it out of the way early so
    // running Store apps have names and the launcher opens instantly
    util::post_to_shell_thread(|| {
        apps::catalog::installed(true);
        apps::watcher::nudge();
    });
}

pub fn run() {
    if already_running() {
        return;
    }

    // An earlier run that was killed, or a power cut: finish its cleanup before
    // touching anything.
    shell::workarea::remove_leftovers();
    if taskbar::repair_leftovers() {
        config::log("previous run left the taskbar hidden, repaired");
    }

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        config::log(&format!("panic: {info}"));
        if std::thread::current().name() == Some("main") {
            shell::release_desktop();
        }
        default_hook(info);
    }));

    seed_pins();

    let app = tauri::Builder::default()
        // The window library would otherwise sign every window up for raw keyboard
        // input, which nothing here reads. Worse, Windows stops calling a process's own
        // keyboard hook while one of its windows has focus and raw input is on, and the
        // Windows key would open Start whenever the launcher is already open.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            ipc::about,
            ipc::settings,
            ipc::update_settings,
            ipc::set_shape,
            ipc::dock_ready,
            ipc::reserve,
            ipc::focus_dock,
            ipc::release_focus,
            ipc::tray_icons,
            ipc::tray_press,
            ipc::show_previews,
            ipc::set_icon_spots,
            ipc::lens_frame,
            ipc::mirror_size,
            ipc::update_status,
            ipc::check_update,
            ipc::install_update,
            ipc::start_image,
            ipc::choose_start_image,
            ipc::clear_start_image,
            ipc::apps,
            ipc::pulse,
            ipc::icon,
            ipc::installed_apps,
            ipc::launch,
            ipc::app_clicked,
            ipc::window_action,
            ipc::pin,
            ipc::unpin,
            ipc::move_pin,
            ipc::set_volume,
            ipc::set_muted,
            ipc::set_brightness,
            ipc::set_bluetooth,
            ipc::media_control,
            ipc::media_cover,
            ipc::power_action,
            ipc::clipboard_items,
            ipc::clipboard_paste,
            ipc::clipboard_remove,
            ipc::clipboard_clear,
            ipc::drives,
            ipc::eject_drive,
            ipc::screen_time,
            ipc::reset_screen_time,
            ipc::open_page,
            ipc::open_settings,
            ipc::close_settings,
            ipc::quit,
        ])
        .setup(|app| {
            setup(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("could not start Glint");

    app.run(|_app, event| {
        if let RunEvent::Exit = event {
            taskbar::leaving();
            shell::release_desktop();
        }
    });
}
