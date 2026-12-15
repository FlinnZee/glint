//! Whatever is playing, through the same system media session that feeds the volume
//! flyout and the lock screen. Works for Spotify, browsers, and most players without
//! knowing anything about them.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use base64::Engine;
use serde::Serialize;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Sessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Changes whenever the cover does. The picture itself is fetched separately.
    pub art: String,
}

/// Cover of the current track as a data URL.
static COVER: Mutex<Option<String>> = Mutex::new(None);

/// Anything bigger than this is not a thumbnail and is not worth shipping to the UI.
const LARGEST_COVER: u64 = 4 * 1024 * 1024;

pub struct Reader {
    sessions: Option<Sessions>,
    /// Title and artist the stored cover belongs to.
    cover_of: String,
    cover_id: String,
}

fn current(sessions: &Sessions) -> Option<Session> {
    sessions.GetCurrentSession().ok()
}

fn load_cover(source: &IRandomAccessStreamReference) -> Option<String> {
    let stream = source.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > LARGEST_COVER {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size as u32).ok()?.join().ok()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes).ok()?;

    let kind = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "png" } else { "jpeg" };
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:image/{kind};base64,{encoded}"))
}

impl Reader {
    pub fn new() -> Reader {
        let sessions = Sessions::RequestAsync().ok().and_then(|pending| pending.join().ok());
        Reader { sessions, cover_of: String::new(), cover_id: String::new() }
    }

    pub fn read(&mut self) -> Option<Media> {
        let session = current(self.sessions.as_ref()?)?;
        let details = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = details.Title().map(|t| t.to_string()).unwrap_or_default();
        let artist = details.Artist().map(|a| a.to_string()).unwrap_or_default();
        if title.is_empty() && artist.is_empty() {
            return None;
        }
        let playing = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .map(|status| status == Status::Playing)
            .unwrap_or(false);

        // Players often publish the title first and the cover a moment later, so keep
        // trying for as long as the track has none.
        let track = format!("{title}\n{artist}");
        if track != self.cover_of || self.cover_id.is_empty() {
            let cover = details.Thumbnail().ok().and_then(|thumb| load_cover(&thumb));
            self.cover_id = match &cover {
                Some(url) => {
                    let mut hasher = DefaultHasher::new();
                    url.hash(&mut hasher);
                    format!("{:x}", hasher.finish())
                }
                None => String::new(),
            };
            self.cover_of = track;
            if let Ok(mut stored) = COVER.lock() {
                *stored = cover;
            }
        }

        Some(Media { title, artist, playing, art: self.cover_id.clone() })
    }
}

pub fn cover() -> Option<String> {
    COVER.lock().ok()?.clone()
}

pub fn control(action: &str) {
    let Some(sessions) = Sessions::RequestAsync().ok().and_then(|pending| pending.join().ok()) else {
        return;
    };
    let Some(session) = current(&sessions) else { return };
    let sent = match action {
        "toggle" => session.TryTogglePlayPauseAsync(),
        "next" => session.TrySkipNextAsync(),
        "previous" => session.TrySkipPreviousAsync(),
        _ => return,
    };
    if let Ok(pending) = sent {
        let _ = pending.join();
    }
}
