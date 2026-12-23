//! Access only the Spotify desktop session. Never fall back to the system default player.
use crate::{fail, Command, Item, Player, Repeat, Reply, Result};
use std::sync::Arc;
use windows::Media::MediaPlaybackAutoRepeatMode as Auto;
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Security::Cryptography::CryptographicBuffer,
    Storage::Streams::{Buffer, InputStreamOptions},
};

#[derive(Default)]
pub struct Local {
    manager: Option<Manager>,
    cached: Option<(String, Option<Arc<[u8]>>)>,
}
fn is_spotify(source: &str) -> bool {
    let id = source.to_ascii_lowercase();
    id == "spotify.exe"
        || id == "spotify"
        || id.ends_with("\\spotify.exe")
        || id.starts_with("spotifyab.spotifymusic_")
}
fn thumbnail(props: &Properties) -> Result<Arc<[u8]>> {
    let stream = props.Thumbnail()?.OpenReadAsync()?.join()?;
    let len = stream.Size()?;
    if len == 0 || len > 4 * 1024 * 1024 {
        return Err(fail("Kapak boyutu geçersiz."));
    }
    let buf = Buffer::Create(len as u32)?;
    let data = stream
        .ReadAsync(&buf, len as u32, InputStreamOptions::None)?
        .join()?;
    let mut bytes = windows::core::Array::new();
    CryptographicBuffer::CopyToByteArray(&data, &mut bytes)?;
    Ok(Arc::from(bytes.as_slice()))
}
fn millis(ticks: i64) -> u32 {
    (ticks / 10_000).clamp(0, u32::MAX as i64) as u32
}

impl Local {
    pub fn handle(&mut self, cmd: &Command) -> Result<Reply> {
        if self.manager.is_none() {
            self.manager = Some(Manager::RequestAsync()?.join()?)
        }
        let sessions = self.manager.as_ref().unwrap().GetSessions()?;
        for i in 0..sessions.Size()? {
            let session = sessions.GetAt(i)?;
            if !is_spotify(&session.SourceAppUserModelId()?.to_string()) {
                continue;
            }
            let ok = match cmd {
                Command::Toggle => session.TryTogglePlayPauseAsync()?.join()?,
                Command::Pause => session.TryPauseAsync()?.join()?,
                Command::ResumeAt(ms) => {
                    let seek = session
                        .TryChangePlaybackPositionAsync(i64::from(*ms) * 10_000)
                        .and_then(|op| op.join());
                    let resumed = session.TryPlayAsync()?.join()?;
                    seek? && resumed
                }
                Command::Next => session.TrySkipNextAsync()?.join()?,
                Command::Previous => session.TrySkipPreviousAsync()?.join()?,
                Command::Shuffle(on) => session.TryChangeShuffleActiveAsync(*on)?.join()?,
                Command::Repeat(mode) => session
                    .TryChangeAutoRepeatModeAsync(match mode {
                        Repeat::Off => Auto::None,
                        Repeat::Context => Auto::List,
                        Repeat::Track => Auto::Track,
                    })?
                    .join()?,
                Command::Seek(ms) => session
                    .TryChangePlaybackPositionAsync(i64::from(*ms) * 10_000)?
                    .join()?,
                Command::Poll => {
                    let props = session.TryGetMediaPropertiesAsync()?.join()?;
                    let timeline = session.GetTimelineProperties()?;
                    let info = session.GetPlaybackInfo()?;
                    let playing = info.PlaybackStatus()? == Status::Playing;
                    let mut position = millis(timeline.Position()?.Duration);
                    // The system reports a position at LastUpdatedTime, not always at query time.
                    if playing {
                        let ticks = timeline.LastUpdatedTime()?.UniversalTime;
                        let elapsed = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default();
                        let now = (elapsed.as_nanos() / 100) as i64 + 116_444_736_000_000_000;
                        if ticks > 0 {
                            position = position.saturating_add(millis(now.saturating_sub(ticks)))
                        }
                    }
                    let mut item = Item {
                        title: props.Title()?.to_string(),
                        artist: props.Artist()?.to_string(),
                        album: props.AlbumTitle()?.to_string(),
                        duration: millis(timeline.EndTime()?.Duration),
                        ..Default::default()
                    };
                    if item.title.is_empty() {
                        continue;
                    }
                    item.art = format!("{}\n{}\n{}", item.title, item.artist, item.album);
                    if self.cached.as_ref().map(|p| &p.0) != Some(&item.art) {
                        self.cached = Some((item.art.clone(), thumbnail(&props).ok()))
                    }
                    return Ok(Reply::Player(Some(Player {
                        context: String::new(),
                        context_name: String::new(),
                        shuffle: info
                            .IsShuffleActive()
                            .and_then(|v| v.Value())
                            .unwrap_or(false),
                        repeat: match info.AutoRepeatMode().and_then(|v| v.Value()) {
                            Ok(Auto::Track) => Repeat::Track,
                            Ok(Auto::List) => Repeat::Context,
                            _ => Repeat::Off,
                        },
                        item,
                        playing,
                        position,
                        device: "Bu bilgisayar".into(),
                        volume: None,
                        cover: self.cached.as_ref().and_then(|p| p.1.clone()),
                    })));
                }
                _ => return Err(fail("Bu özellik için hesabını bağla.")),
            };
            return if ok {
                Ok(Reply::Refresh)
            } else {
                Err(fail("Spotify bu komutu kabul etmedi."))
            };
        }
        self.cached = None;
        if matches!(cmd, Command::Poll) {
            Ok(Reply::Player(None))
        } else {
            Err(fail("Önce Spotify'da bir şarkı başlat."))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_unrelated_sessions() {
        assert!(is_spotify("Spotify.exe"));
        assert!(is_spotify("SpotifyAB.SpotifyMusic_abc!Spotify"));
        assert!(!is_spotify("notspotify.exe"));
        assert!(!is_spotify("chrome.exe"));
        assert_eq!(millis(-1), 0);
        assert_eq!(millis(15000000), 1500);
    }
}
