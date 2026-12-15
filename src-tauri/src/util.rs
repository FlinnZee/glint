use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};

use base64::Engine;
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};
use windows::Win32::System::SystemInformation::GetLocalTime;

/// UTF-16, null terminated, for the W functions.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a UTF-16 buffer up to its first null.
pub fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Straight-alpha RGBA to a PNG the web view can show as an image source.
pub fn png_data_url(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(out);
    Some(format!("data:image/png;base64,{encoded}"))
}

/// The local date as `2026-01-31`.
pub fn today() -> String {
    let now = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", now.wYear, now.wMonth, now.wDay)
}

/// COM for the current thread, released when dropped.
pub struct Com(bool);

impl Com {
    pub fn apartment() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }

    pub fn multithreaded() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

type Job = Box<dyn FnOnce() + Send>;

static SHELL_THREAD: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();

/// The shell's COM objects (icons, the Apps folder, ShellExecute) want a single threaded
/// apartment and do not like being called from whichever pool thread a command lands on.
/// Everything of that kind is queued onto one thread that owns such an apartment.
fn shell_thread() -> &'static Mutex<mpsc::Sender<Job>> {
    SHELL_THREAD.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("glint-shell".into())
            .spawn(move || {
                let _com = Com::apartment();
                for job in rx {
                    job();
                }
            })
            .expect("shell thread");
        Mutex::new(tx)
    })
}

/// Runs `work` on the shell thread and hands the result back without blocking the caller.
pub async fn on_shell_thread<T, F>(work: F) -> Option<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = tokio::sync::oneshot::channel();
    let job: Job = Box::new(move || {
        let _ = tx.send(work());
    });
    shell_thread().lock().ok()?.send(job).ok()?;
    rx.await.ok()
}

/// Same queue, for callers that do not care about the result.
pub fn post_to_shell_thread<F: FnOnce() + Send + 'static>(work: F) {
    if let Ok(tx) = shell_thread().lock() {
        let _ = tx.send(Box::new(work));
    }
}
