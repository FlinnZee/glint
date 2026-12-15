//! A picture of your own on the start button.
//!
//! The picked file is copied next to the settings, so the dock does not depend on the
//! original staying where it was. Animated GIFs and WebPs keep moving.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use windows::core::w;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
};

use crate::config;

/// The whole picture travels to the front end as one string, so it has to stay small.
const LARGEST: u64 = 4 * 1024 * 1024;
const PREFIX: &str = "start-button-";

/// What the file really is, going by its first bytes and not by its name.
fn kind(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(("gif", "image/gif"))
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("webp", "image/webp"))
    } else if bytes.starts_with(b"BM") {
        Some(("bmp", "image/bmp"))
    } else {
        None
    }
}

/// True for the names this module gives its copies, and nothing else. The name comes
/// back out of the settings file, which anyone can edit.
pub fn is_ours(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(PREFIX) else { return false };
    let Some((stamp, extension)) = rest.split_once('.') else { return false };
    !stamp.is_empty()
        && stamp.bytes().all(|b| b.is_ascii_digit())
        && matches!(extension, "png" | "jpg" | "gif" | "webp" | "bmp")
}

fn remove_copies(except: Option<&str>) {
    let Ok(entries) = fs::read_dir(config::dir()) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_ours(&name) && Some(name.as_str()) != except {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The system's own "Open" window. Blocks until it is closed, so not for the main thread.
fn ask() -> Option<PathBuf> {
    unsafe {
        let initialised = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let picked = (|| {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let kinds = [COMDLG_FILTERSPEC {
                pszName: w!("Pictures"),
                pszSpec: w!("*.png;*.jpg;*.jpeg;*.gif;*.webp;*.bmp"),
            }];
            dialog.SetFileTypes(&kinds).ok()?;
            dialog.SetTitle(w!("Choose a picture for the start button")).ok()?;
            let options = dialog.GetOptions().ok()?;
            dialog.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
            // an error here is the user closing the window without choosing
            dialog.Show(None).ok()?;
            let chosen = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = chosen.to_string().ok();
            CoTaskMemFree(Some(chosen.0 as *const core::ffi::c_void));
            path.map(PathBuf::from)
        })();
        if initialised {
            CoUninitialize();
        }
        picked
    }
}

fn adopt(source: &Path) -> Result<String, String> {
    let size = fs::metadata(source).map_err(|_| "the file could not be read")?.len();
    if size > LARGEST {
        return Err("too big".into());
    }
    let bytes = fs::read(source).map_err(|_| "the file could not be read")?;
    let (extension, _) = kind(&bytes).ok_or("not a picture")?;

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
    // a new name each time, which is also how the front end notices the change
    let name = format!("{PREFIX}{stamp}.{extension}");
    fs::create_dir_all(config::dir()).map_err(|err| err.to_string())?;
    fs::write(config::file(&name), bytes).map_err(|err| err.to_string())?;
    remove_copies(Some(&name));
    Ok(name)
}

/// Lets the user pick a picture. `Ok(None)` when they changed their mind.
pub fn choose() -> Result<Option<String>, String> {
    match ask() {
        Some(path) => adopt(&path).map(Some),
        None => Ok(None),
    }
}

pub fn forget() {
    remove_copies(None);
}

/// The current picture as a data URL.
pub fn picture() -> Option<String> {
    let name = config::get().start_image?;
    if !is_ours(&name) {
        return None;
    }
    let bytes = fs::read(config::file(&name)).ok()?;
    let (_, mime) = kind(&bytes)?;
    Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_file_names_pass() {
        assert!(is_ours("start-button-1700000000.gif"));
        assert!(!is_ours("start-button-.png"));
        assert!(!is_ours("start-button-12.exe"));
        assert!(!is_ours("..\\start-button-12.png"));
        assert!(!is_ours("start-button-12.png\\..\\..\\x.png"));
        assert!(!is_ours("settings.json"));
    }

    #[test]
    fn a_renamed_program_is_not_a_picture() {
        assert!(kind(b"MZ\x90\x00\x03").is_none());
        assert_eq!(kind(b"GIF89a....").map(|found| found.0), Some("gif"));
        assert_eq!(kind(b"RIFF\x10\x00\x00\x00WEBPVP8 ").map(|found| found.0), Some("webp"));
    }
}
