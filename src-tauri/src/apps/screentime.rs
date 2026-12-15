//! How long each app was in front, per day.
//!
//! The app watcher already knows which app has focus every time it looks. It hands the
//! time since its last look to whichever app that was. A week of totals is kept in
//! `screentime.json`; nothing finer than "this app, this many minutes, that day".
//!
//! Only runs while the screen time widget is on the dock.

use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

use crate::config;
use crate::util::today;

const KEEP_DAYS: usize = 7;
/// Without a key press or mouse move for this long, nobody is looking.
const AWAY_AFTER_MS: u32 = 3 * 60 * 1000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Usage {
    name: String,
    icon: String,
    millis: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Day {
    date: String,
    apps: HashMap<String, Usage>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Book {
    /// oldest first
    days: Vec<Day>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppTime {
    key: String,
    name: String,
    icon: String,
    seconds: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    date: String,
    seconds: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    today: u64,
    apps: Vec<AppTime>,
    week: Vec<DayTotal>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);
static UNSAVED: AtomicBool = AtomicBool::new(false);

fn load() -> Book {
    fs::read_to_string(config::file("screentime.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

impl Book {
    fn today(&mut self) -> &mut Day {
        let date = today();
        if self.days.last().map(|day| day.date.as_str()) != Some(date.as_str()) {
            self.days.push(Day { date, apps: HashMap::new() });
            let extra = self.days.len().saturating_sub(KEEP_DAYS);
            self.days.drain(..extra);
        }
        self.days.last_mut().expect("just pushed")
    }
}

fn away() -> bool {
    let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut last).as_bool() {
            return false;
        }
        GetTickCount().wrapping_sub(last.dwTime) > AWAY_AFTER_MS
    }
}

/// `watching` is for fullscreen video: no input for a long time, and still in use.
pub fn credit(key: &str, name: &str, icon: &str, millis: u64, watching: bool) {
    if millis == 0 || (!watching && away()) {
        return;
    }
    let Ok(mut book) = BOOK.lock() else { return };
    let day = book.get_or_insert_with(load).today();
    let usage = day.apps.entry(key.to_string()).or_default();
    usage.millis += millis;
    if usage.name != name {
        usage.name = name.to_string();
        usage.icon = icon.to_string();
    }
    UNSAVED.store(true, Ordering::SeqCst);
}

pub fn save() {
    if !UNSAVED.swap(false, Ordering::SeqCst) {
        return;
    }
    let Ok(book) = BOOK.lock() else { return };
    let Some(book) = book.as_ref() else { return };
    if let Ok(json) = serde_json::to_string(book) {
        let _ = fs::create_dir_all(config::dir());
        let tmp = config::file("screentime.json.tmp");
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, config::file("screentime.json"));
        }
    }
}

fn total(day: &Day) -> u64 {
    day.apps.values().map(|usage| usage.millis).sum::<u64>() / 1000
}

pub fn report() -> Report {
    let Ok(mut book) = BOOK.lock() else { return Report { today: 0, apps: Vec::new(), week: Vec::new() } };
    let book = book.get_or_insert_with(load);
    let today = book.today().clone();

    let mut apps: Vec<AppTime> = today
        .apps
        .iter()
        .map(|(key, usage)| AppTime {
            key: key.clone(),
            name: usage.name.clone(),
            icon: usage.icon.clone(),
            seconds: usage.millis / 1000,
        })
        .filter(|app| app.seconds >= 60)
        .collect();
    apps.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.name.cmp(&b.name)));
    apps.truncate(8);

    Report {
        today: total(&today),
        apps,
        week: book.days.iter().map(|day| DayTotal { date: day.date.clone(), seconds: total(day) }).collect(),
    }
}

/// Forget everything, on disk too.
pub fn reset() {
    if let Ok(mut book) = BOOK.lock() {
        *book = Some(Book::default());
    }
    UNSAVED.store(false, Ordering::SeqCst);
    let _ = fs::remove_file(config::file("screentime.json"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_week_is_kept() {
        let mut book = Book::default();
        for day in 1..=9 {
            book.days.push(Day { date: format!("2020-01-{day:02}"), apps: HashMap::new() });
        }
        // today is not one of those, so asking for it adds a tenth and trims
        book.today();
        assert_eq!(book.days.len(), KEEP_DAYS);
        assert_eq!(book.days.last().unwrap().date, today());
        assert_eq!(book.days[0].date, "2020-01-04");
    }
}
