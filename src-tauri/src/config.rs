//! Settings on disk: `%APPDATA%\glint\settings.json`, plus the log file next to it.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Pill,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Glass {
    Blur,
    /// Blur that also bends the picture at the edges. See shell/lens.rs for the cost.
    Liquid,
    Solid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    /// What running windows are matched against: lowercase exe path, or AppUserModelID.
    pub key: String,
    pub name: String,
    /// Anything the shell can draw an icon for.
    pub icon: String,
    /// Anything the shell can open.
    pub launch: String,
}

/// Where the weather widget looks. Chosen in settings, never guessed from the network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    #[serde(default)]
    pub region: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// Everything that can sit on the dock next to the apps.
pub const WIDGETS: [&str; 10] =
    ["search", "media", "stats", "weather", "clipboard", "drives", "screentime", "tray", "status", "clock"];

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|id| id.to_string()).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub layout: Layout,
    pub icon_size: u32,
    pub magnify: bool,
    pub glass: Glass,
    /// How dark the glass is, 0 to 1.
    pub tint: f32,
    pub accent: String,
    pub replace_taskbar: bool,
    pub reserve_space: bool,
    pub auto_hide: bool,
    pub hide_on_fullscreen: bool,
    pub clock_24h: bool,
    pub show_seconds: bool,
    pub autostart: bool,
    /// Widgets in the order they appear, one list per layout.
    pub pill_widgets: Vec<String>,
    pub bar_widgets: Vec<String>,
    pub weather_place: Option<Place>,
    pub fahrenheit: bool,
    /// Tapping the Windows key opens the launcher instead of Start.
    pub win_key: bool,
    /// Live window previews when the mouse rests on a dock icon.
    pub previews: bool,
    /// Windows fly into their dock icon when minimised.
    pub minimize_animation: bool,
    /// File name of the picture on the start button, inside the settings folder.
    pub start_image: Option<String>,
    /// Ask GitHub once a day whether there is a newer version.
    pub check_updates: bool,
    /// A smaller dock on every other monitor. Experimental.
    pub all_monitors: bool,
    /// A language the interface knows, or "system" to follow Windows.
    pub language: String,
    pub pins: Vec<Pin>,
    /// False until the first start has imported the taskbar pins.
    pub seeded: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            layout: Layout::Pill,
            icon_size: 44,
            magnify: true,
            glass: Glass::Blur,
            tint: 0.55,
            accent: "#ffc857".into(),
            replace_taskbar: true,
            reserve_space: true,
            auto_hide: false,
            hide_on_fullscreen: true,
            clock_24h: true,
            show_seconds: false,
            autostart: false,
            pill_widgets: names(&["media", "tray", "status", "clock"]),
            bar_widgets: names(&["search", "media", "stats", "tray", "status", "clock"]),
            weather_place: None,
            fahrenheit: false,
            win_key: true,
            previews: true,
            minimize_animation: false,
            start_image: None,
            check_updates: true,
            all_monitors: false,
            language: "system".into(),
            pins: Vec::new(),
            seeded: false,
        }
    }
}

impl Settings {
    fn tidy(&mut self) {
        self.icon_size = self.icon_size.clamp(32, 64);
        self.tint = self.tint.clamp(0.0, 1.0);
        let hex = self.accent.trim_start_matches('#');
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            self.accent = Settings::default().accent;
        }
        // one entry per app, first one wins
        let mut seen = std::collections::HashSet::new();
        self.pins.retain(|pin| !pin.key.is_empty() && seen.insert(pin.key.clone()));

        for list in [&mut self.pill_widgets, &mut self.bar_widgets] {
            let mut seen = std::collections::HashSet::new();
            list.retain(|id| WIDGETS.contains(&id.as_str()) && seen.insert(id.clone()));
        }
        if self.start_image.as_deref().is_some_and(|name| !crate::startbutton::is_ours(name)) {
            self.start_image = None;
        }
        // the front end decides which ones exist; this only keeps nonsense out of the file
        let tag = self.language.as_str();
        if tag != "system" && !((2..=3).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_lowercase())) {
            self.language = "system".into();
        }
        if let Some(place) = &self.weather_place {
            let sane = place.latitude.abs() <= 90.0 && place.longitude.abs() <= 180.0 && !place.name.trim().is_empty();
            if !sane {
                self.weather_place = None;
            }
        }
    }

    /// True when the widget is on the dock in either layout. Background work for a
    /// widget follows this, so switching layouts does not stop and restart it.
    pub fn uses(&self, widget: &str) -> bool {
        self.pill_widgets.iter().chain(&self.bar_widgets).any(|id| id == widget)
    }
}

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("glint")
}

pub fn file(name: &str) -> PathBuf {
    dir().join(name)
}

static SETTINGS: OnceLock<Mutex<Settings>> = OnceLock::new();

fn cell() -> &'static Mutex<Settings> {
    SETTINGS.get_or_init(|| Mutex::new(read().unwrap_or_default()))
}

fn read() -> Option<Settings> {
    let text = fs::read_to_string(file("settings.json")).ok()?;
    let mut settings: Settings = match serde_json::from_str(&text) {
        Ok(settings) => settings,
        Err(err) => {
            // keep the broken file around instead of silently overwriting someone's setup
            let _ = fs::rename(file("settings.json"), file("settings.broken.json"));
            log(&format!("settings.json could not be read ({err}), starting from defaults"));
            return None;
        }
    };
    // 0.1 had a switch for the now-playing chip instead of a list of widgets
    let old: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if old.get("pillWidgets").is_none() && old.get("showMedia") == Some(&Value::Bool(false)) {
        settings.pill_widgets.retain(|id| id != "media");
        settings.bar_widgets.retain(|id| id != "media");
    }
    settings.tidy();
    Some(settings)
}

fn write(settings: &Settings) {
    let _ = fs::create_dir_all(dir());
    match serde_json::to_string_pretty(settings) {
        Ok(json) => {
            // write next to the file and swap, so a crash mid-write cannot leave half a file
            let tmp = file("settings.json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, file("settings.json"));
            }
        }
        Err(err) => log(&format!("could not serialise settings: {err}")),
    }
}

pub fn get() -> Settings {
    cell().lock().map(|s| s.clone()).unwrap_or_default()
}

/// Changes the settings in place and saves them. Returns the result.
pub fn update<F: FnOnce(&mut Settings)>(change: F) -> Settings {
    let mut guard = match cell().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    change(&mut guard);
    guard.tidy();
    write(&guard);
    guard.clone()
}

/// Applies a partial object coming from the settings window, e.g. `{"iconSize": 48}`.
pub fn patch(changes: Value) -> Result<Settings, String> {
    let Value::Object(changes) = changes else {
        return Err("expected an object".into());
    };
    let mut merged = serde_json::to_value(get()).map_err(|e| e.to_string())?;
    if let Value::Object(current) = &mut merged {
        for (key, value) in changes {
            if current.contains_key(&key) {
                current.insert(key, value);
            }
        }
    }
    let next: Settings = serde_json::from_value(merged).map_err(|e| e.to_string())?;
    Ok(update(|settings| *settings = next))
}

const LOG_LIMIT: u64 = 256 * 1024;

pub fn log(message: &str) {
    let path = file("glint.log");
    let _ = fs::create_dir_all(dir());
    if fs::metadata(&path).map(|m| m.len() > LOG_LIMIT).unwrap_or(false) {
        let _ = fs::rename(&path, file("glint.old.log"));
    }
    let now = unsafe { GetLocalTime() };
    let line = format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}  {}\n",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond, message
    );
    if let Ok(mut out) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = out.write_all(line.as_bytes());
    }
    #[cfg(debug_assertions)]
    eprint!("[glint] {line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_keys_are_ignored_and_known_ones_kept() {
        let json = r#"{"iconSize": 52, "somethingOld": true}"#;
        let settings: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(settings.icon_size, 52);
        assert_eq!(settings.layout, Layout::Pill);
    }

    #[test]
    fn tidy_clamps_and_dedupes() {
        let pin = |key: &str| Pin { key: key.into(), name: "x".into(), icon: "x".into(), launch: "x".into() };
        let mut settings = Settings {
            icon_size: 500,
            tint: 3.0,
            accent: "red".into(),
            pins: vec![pin("a"), pin("b"), pin("a"), pin("")],
            ..Settings::default()
        };
        settings.tidy();
        assert_eq!(settings.icon_size, 64);
        assert_eq!(settings.tint, 1.0);
        assert_eq!(settings.accent, "#ffc857");
        assert_eq!(settings.pins.len(), 2);
    }

    #[test]
    fn widget_lists_lose_strangers_and_repeats() {
        let mut settings = Settings {
            pill_widgets: names(&["clock", "toaster", "clock", "weather"]),
            ..Settings::default()
        };
        settings.tidy();
        assert_eq!(settings.pill_widgets, ["clock", "weather"]);
        assert!(settings.uses("weather") && !settings.uses("toaster"));
    }
}
