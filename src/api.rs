//! Spotify Web API. Network work and credentials stay on a dedicated worker.
use crate::{auth, fail, Command, Item, Page, Player, Reply, Result, View};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::HSTRING,
    Data::Json::JsonObject as Json,
    Foundation::Uri,
    Security::Cryptography::CryptographicBuffer,
    Storage::Streams::UnicodeEncoding,
    Web::Http::{Filters::*, HttpClient, HttpMethod, HttpRequestMessage, HttpStringContent},
};

pub const LIMIT: u32 = 10;
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const API: &str = "https://api.spotify.com/v1";

#[derive(Default)]
pub struct Web {
    client: Option<HttpClient>,
    id: String,
    access: String,
    refresh: String,
    expires: Option<Instant>,
    cooldown: Option<Instant>,
    playing: bool,
    cover: Option<(String, Arc<[u8]>)>,
}
fn string(obj: &Json, key: &str) -> String {
    obj.GetNamedString(&key.into())
        .unwrap_or_default()
        .to_string()
}
fn number(obj: &Json, key: &str) -> u32 {
    obj.GetNamedNumber(&key.into()).unwrap_or_default() as u32
}
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn track(obj: &Json) -> Option<Item> {
    let id = string(obj, "id");
    if !valid_id(&id) || string(obj, "type") != "track" {
        return None;
    }
    let artists = obj.GetNamedArray(&"artists".into()).ok()?;
    let artist = (0..artists.Size().ok()?)
        .filter_map(|n| artists.GetObjectAt(n).ok())
        .map(|a| string(&a, "name"))
        .collect::<Vec<_>>()
        .join(", ");
    let album = obj.GetNamedObject(&"album".into()).ok()?;
    let art = album
        .GetNamedArray(&"images".into())
        .and_then(|a| a.GetObjectAt(0))
        .map(|img| string(&img, "url"))
        .unwrap_or_default();
    Some(Item {
        title: string(obj, "name"),
        artist,
        album: string(&album, "name"),
        duration: number(obj, "duration_ms"),
        uri: format!("spotify:track:{id}"),
        art,
    })
}
fn page(obj: &Json, view: &View) -> Result<Page> {
    let data = if matches!(view, View::Search(_)) {
        obj.GetNamedObject(&"tracks".into())?
    } else {
        obj.clone()
    };
    let list = data.GetNamedArray(&"items".into())?;
    let mut items = Vec::new();
    for n in 0..list.Size()? {
        let Ok(row) = list.GetObjectAt(n) else {
            continue;
        };
        if matches!(view, View::Lists) {
            let id = string(&row, "id");
            if valid_id(&id) {
                let owner = row
                    .GetNamedObject(&"owner".into())
                    .map(|o| string(&o, "display_name"))
                    .unwrap_or_default();
                items.push(Item {
                    title: string(&row, "name"),
                    artist: owner,
                    uri: id,
                    ..Default::default()
                });
            }
        } else {
            let inner = row
                .GetNamedObject(&"item".into())
                .or_else(|_| row.GetNamedObject(&"track".into()))
                .unwrap_or(row);
            if let Some(song) = track(&inner) {
                items.push(song)
            }
        }
    }
    Ok(Page {
        items,
        more: !string(&data, "next").is_empty(),
    })
}
fn route(view: &View, offset: u32) -> Result<String> {
    let suffix = format!("limit={LIMIT}&offset={offset}");
    Ok(match view {
        View::Search(q) => format!("/search?type=track&q={}&{suffix}", auth::encode(q)?),
        View::Liked => format!("/me/tracks?{suffix}"),
        View::Lists => format!("/me/playlists?{suffix}"),
        View::Playlist(id, _) if valid_id(id) => format!("/playlists/{id}/items?{suffix}"),
        _ => return Err(fail("Geçersiz liste.")),
    })
}
impl Web {
    pub(crate) fn client(&mut self) -> Result<&HttpClient> {
        if self.client.is_none() {
            let filter = HttpBaseProtocolFilter::new()?;
            filter.SetAllowAutoRedirect(false)?;
            filter.SetAllowUI(false)?;
            filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
            filter
                .CacheControl()?
                .SetReadBehavior(HttpCacheReadBehavior::NoCache)?;
            filter
                .CacheControl()?
                .SetWriteBehavior(HttpCacheWriteBehavior::NoCache)?;
            self.client = Some(HttpClient::Create(&filter)?);
        }
        Ok(self.client.as_ref().unwrap())
    }

    fn request(&mut self, method: &str, url: &str, body: Option<&str>) -> Result<Option<Json>> {
        if self.cooldown.is_some_and(|until| Instant::now() < until) {
            return Err(fail("Spotify istek sınırı. Biraz bekle."));
        }
        let uri = Uri::CreateUri(&url.into())?;
        let req = HttpRequestMessage::Create(&HttpMethod::Create(&method.into())?, &uri)?;
        if url != TOKEN {
            if !url.starts_with("https://api.spotify.com/v1/") {
                return Err(fail("Geçersiz adres."));
            }
            req.Headers()?.Append(
                &"Authorization".into(),
                &format!("Bearer {}", self.access).into(),
            )?;
        }
        if let Some(data) = body {
            let mime = if url == TOKEN {
                "application/x-www-form-urlencoded"
            } else {
                "application/json"
            };
            req.SetContent(
                &HttpStringContent::CreateFromStringWithEncodingAndMediaType(
                    &data.into(),
                    UnicodeEncoding::Utf8,
                    &mime.into(),
                )?,
            )?;
        }
        let response = self
            .client()?
            .SendRequestAsync(&req)?
            .join()
            .map_err(|_| fail("Spotify'a ulaşılamadı. İnternet bağlantını kontrol et."))?;
        match response.StatusCode()?.0 {
            204 => Ok(None),
            200..=299 => {
                let data = response.Content()?.ReadAsStringAsync()?.join()?;
                if data.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(Json::Parse(&data)?))
                }
            }
            401 => {
                self.expires = None;
                Err(fail("Oturum yenilenemedi. Hesabını yeniden bağla."))
            }
            403 => Err(fail(
                "Erişim reddedildi. Premium ve uygulama izinlerini kontrol et.",
            )),
            404 => Err(fail(
                "İçerik veya cihaz bulunamadı. Spotify'da bir şarkı başlat.",
            )),
            429 => {
                let seconds = response
                    .Headers()?
                    .Lookup(&"Retry-After".into())
                    .ok()
                    .and_then(|s| s.to_string().parse::<u32>().ok())
                    .unwrap_or(30)
                    .max(1);
                self.cooldown = Some(Instant::now() + Duration::from_secs(seconds.into()));
                Err(fail("Spotify istek sınırı. Biraz bekle."))
            }
            _ if url == TOKEN => Err(fail(
                "Giriş başarısız. Client ID ve yönlendirme adresini kontrol et.",
            )),
            _ => Err(fail("Spotify isteği tamamlanamadı.")),
        }
    }

    fn exchange(&mut self, form: &str) -> Result<()> {
        let json = self
            .request("POST", TOKEN, Some(form))?
            .ok_or_else(|| fail("Giriş yanıtı alınamadı."))?;
        let access = string(&json, "access_token");
        if access.is_empty() {
            return Err(fail("Giriş başarısız."));
        }
        self.access = access;
        let refresh = string(&json, "refresh_token");
        if !refresh.is_empty() {
            self.refresh = refresh
        }
        let seconds = number(&json, "expires_in").saturating_sub(60);
        self.expires = Some(Instant::now() + Duration::from_secs(seconds.into()));
        Ok(())
    }

    fn api(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<Option<Json>> {
        if self.expires.is_none_or(|until| Instant::now() >= until) {
            if self.refresh.is_empty() {
                return Err(fail("Hesabını tekrar bağla."));
            }
            let form = format!(
                "grant_type=refresh_token&client_id={}&refresh_token={}",
                self.id,
                auth::encode(&self.refresh)?
            );
            self.exchange(&form)?;
        }
        self.request(method, &format!("{API}{path}"), body)
    }

    pub(crate) fn image(&mut self, url: &str) -> Result<Arc<[u8]>> {
        if !url.starts_with("https://i.scdn.co/image/") {
            return Err(fail("Kapak bulunamadı."));
        }
        if let Some((src, cover)) = &self.cover {
            if src == url {
                return Ok(cover.clone());
            }
        }
        let buf = self
            .client()?
            .GetBufferAsync(&Uri::CreateUri(&HSTRING::from(url))?)?
            .join()?;
        if buf.Length()? > 4 * 1024 * 1024 {
            return Err(fail("Kapak çok büyük."));
        }
        let mut data = windows::core::Array::new();
        CryptographicBuffer::CopyToByteArray(&buf, &mut data)?;
        let bytes: Arc<[u8]> = Arc::from(data.as_slice());
        self.cover = Some((url.into(), bytes.clone()));
        Ok(bytes)
    }

    fn poll(&mut self) -> Result<Option<Player>> {
        let Some(obj) = self.api("GET", "/me/player", None)? else {
            return Ok(None);
        };
        let Some(item) = obj
            .GetNamedObject(&"item".into())
            .ok()
            .and_then(|v| track(&v))
        else {
            return Ok(None);
        };
        let device = obj.GetNamedObject(&"device".into())?;
        let volume = if device
            .GetNamedBoolean(&"supports_volume".into())
            .unwrap_or(false)
        {
            device
                .GetNamedNumber(&"volume_percent".into())
                .ok()
                .map(|v| v as u32)
        } else {
            None
        };
        let cover = self.image(&item.art).ok();
        let playing = obj.GetNamedBoolean(&"is_playing".into())?;
        Ok(Some(Player {
            item,
            position: number(&obj, "progress_ms"),
            volume,
            device: string(&device, "name"),
            playing,
            cover,
        }))
    }

    pub fn handle(&mut self, cmd: &Command, cancel: &AtomicBool) -> Result<Reply> {
        match cmd {
            Command::Login(id) => {
                let form = auth::authorize(id, cancel)?;
                if cancel.load(Ordering::Relaxed) {
                    return Err(fail("Giriş iptal edildi."));
                }
                self.exchange(&form)?;
                self.id = id.clone();
                return Ok(Reply::Connected);
            }
            Command::Logout => {
                *self = Self::default();
                return Ok(Reply::Disconnected);
            }
            Command::Poll => {
                let player = self.poll()?;
                self.playing = player.as_ref().is_some_and(|p| p.playing);
                return Ok(Reply::Player(player));
            }
            Command::Browse(view, offset) => {
                let data = self
                    .api("GET", &route(view, *offset)?, None)?
                    .ok_or_else(|| fail("Liste alınamadı."))?;
                return Ok(Reply::Page(page(&data, view)?));
            }
            Command::Toggle => {
                self.api(
                    "PUT",
                    if self.playing {
                        "/me/player/pause"
                    } else {
                        "/me/player/play"
                    },
                    None,
                )?;
                self.playing = !self.playing;
            }
            Command::Next => {
                self.api("POST", "/me/player/next", None)?;
            }
            Command::Previous => {
                self.api("POST", "/me/player/previous", None)?;
            }
            Command::Seek(ms) => {
                self.api("PUT", &format!("/me/player/seek?position_ms={ms}"), None)?;
            }
            Command::Volume(vol) => {
                self.api(
                    "PUT",
                    &format!("/me/player/volume?volume_percent={}", vol.min(&100)),
                    None,
                )?;
            }
            Command::Play(uri) => {
                if !uri.strip_prefix("spotify:track:").is_some_and(valid_id) {
                    return Err(fail("Geçersiz şarkı."));
                }
                self.api(
                    "PUT",
                    "/me/player/play",
                    Some(&format!(r#"{{"uris":["{uri}"]}}"#)),
                )?;
                self.playing = true;
            }
        }
        Ok(Reply::Refresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SONG: &str = r#"{"type":"track","name":"Kıyı","id":"123xyz","artists":[{"name":"A"},{"name":"B"}],"album":{"name":"Ada"},"duration_ms":201000}"#;
    #[test]
    fn search_and_paging() {
        let view = View::Search("A & B".into());
        assert_eq!(
            route(&view, 10).unwrap(),
            "/search?type=track&q=A%20%26%20B&limit=10&offset=10"
        );
        let data =
            Json::Parse(&format!(r#"{{"tracks":{{"items":[{SONG},null],"next":"url"}}}}"#).into())
                .unwrap();
        let p = page(&data, &view).unwrap();
        assert!(p.more);
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.items[0].artist, "A, B");
        assert_eq!(p.items[0].uri, "spotify:track:123xyz");
    }
    #[test]
    fn playlist_and_saved_items() {
        for key in ["track", "item"] {
            let data = Json::Parse(
                &format!(r#"{{"items":[{{"{key}":{SONG}}},{{"item":null}}],"next":null}}"#).into(),
            )
            .unwrap();
            let p = page(&data, &View::Liked).unwrap();
            assert_eq!(p.items.len(), 1);
            assert_eq!(p.items[0].title, "Kıyı");
            assert!(!p.more);
        }
    }
    #[test]
    fn rejects_non_ids() {
        assert!(route(&View::Playlist("../me".into(), String::new()), 0).is_err());
        assert!(!valid_id("id\""));
        assert!(!valid_id(""));
    }
}
