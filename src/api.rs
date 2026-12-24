//! Spotify Web API. Network work and credentials stay on a dedicated worker.
use crate::Kind;
use crate::{auth, fail, Command, Item, Page, Player, Repeat, Reply, Result, View};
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
/// Search allows 10 rows per request, the song lists allow 50.
pub fn page_size(view: &View) -> u32 {
    match view {
        View::Playlist(_) | View::Liked => 50,
        _ => LIMIT,
    }
}
const REMOVED: &str = "Spotify’dan kaldırılmış şarkı";
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const API: &str = "https://api.spotify.com/v1";

#[derive(Default)]
struct Session {
    id: String,
    refresh: String,
    name: String,
    recent: Vec<String>,
}
impl Session {
    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut lines = std::str::from_utf8(bytes).ok()?.split('\n');
        let id = lines.next()?;
        let refresh = lines.next()?;
        let name = lines.next()?;
        let recent = match lines.next() {
            None => Vec::new(),
            Some(row) => row
                .strip_prefix("recent:")?
                .split(',')
                .map(str::to_owned)
                .collect(),
        };
        if !auth::valid_client(id)
            || recent.len() > 8
            || recent.iter().any(|id| !valid_id(id))
            || refresh.is_empty()
            || refresh.chars().any(|c| c.is_whitespace() || c.is_control())
            || lines.next().is_some()
        {
            return None;
        }
        Some(Self {
            id: id.into(),
            refresh: refresh.into(),
            name: name.into(),
            recent,
        })
    }
    fn encode(&self) -> Vec<u8> {
        let mut data = format!("{}\n{}\n{}", self.id, self.refresh, self.name);
        if !self.recent.is_empty() {
            data.push_str("\nrecent:");
            data.push_str(&self.recent.join(","));
        }
        data.into_bytes()
    }
}

#[derive(Default)]
pub struct Web {
    access_denied: Option<bool>,
    granted: Option<String>,
    scope_denied: bool,
    user_id: String,
    #[cfg(test)]
    writes: Vec<(String, String, String)>,
    can_read_recent: bool,
    client: Option<HttpClient>,
    session: Session,
    access: String,
    pub(crate) saved: bool,
    revoked: bool,
    #[cfg(test)]
    responses: std::collections::VecDeque<(i32, String)>,
    expires: Option<Instant>,
    cooldown: Option<Instant>,
    /// Availability lookups pause until then after a failed one.
    market_retry: Option<Instant>,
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
pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}
fn cover_url(url: &str) -> bool {
    let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return false;
    };
    host.bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        && [".scdn.co", ".spotifycdn.com", ".spotifycdn.net"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
}
/// Lists show small covers. The full size would take longer to download and
/// decode than to look at.
fn image_url(row: &Json) -> String {
    sized_image(row, 300)
}
/// The smallest picture that is at least `enough` pixels wide, or the largest.
fn sized_image(row: &Json, enough: u32) -> String {
    let Ok(images) = row.GetNamedArray(&"images".into()) else {
        return String::new();
    };
    (0..images.Size().unwrap_or_default())
        .filter_map(|i| images.GetObjectAt(i).ok().map(|img| (i, img)))
        .filter(|(_, img)| cover_url(&string(img, "url")))
        .max_by_key(|(i, img)| {
            let size = number(img, "width").max(number(img, "height"));
            let rank = if size >= enough {
                u32::MAX - size
            } else {
                size
            };
            (size >= enough, rank, std::cmp::Reverse(*i))
        })
        .map(|(_, img)| string(&img, "url"))
        .unwrap_or_default()
}
fn credits(obj: &Json) -> Vec<(String, String)> {
    let Ok(artists) = obj.GetNamedArray(&"artists".into()) else {
        return vec![];
    };
    (0..artists.Size().unwrap_or_default())
        .filter_map(|i| artists.GetObjectAt(i).ok())
        .map(|a| (string(&a, "id"), string(&a, "name")))
        .filter(|(_, name)| !name.is_empty())
        .collect()
}
/// Spotify may leave this field out.
fn genres(artist: &Json) -> Vec<String> {
    let Ok(list) = artist.GetNamedArray(&"genres".into()) else {
        return vec![];
    };
    (0..list.Size().unwrap_or_default())
        .filter_map(|i| list.GetStringAt(i).ok())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .collect()
}
fn names(artists: &[(String, String)]) -> String {
    artists
        .iter()
        .map(|(_, n)| n.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
fn track(obj: &Json) -> Option<Item> {
    let id = string(obj, "id");
    if !valid_id(&id) || string(obj, "type") != "track" {
        return None;
    }
    let artists = credits(obj);
    let album = obj.GetNamedObject(&"album".into()).ok();
    let art = album.as_ref().map(image_url).unwrap_or_default();
    Some(Item {
        title: string(obj, "name"),
        artist: names(&artists),
        artists,
        album_id: album.as_ref().map(|a| string(a, "id")).unwrap_or_default(),
        album: album.map(|a| string(&a, "name")).unwrap_or_default(),
        duration: number(obj, "duration_ms"),
        unavailable: playable(obj) == Some(false),
        uri: format!("spotify:track:{id}"),
        art,
    })
}
/// `None` when Spotify says nothing about this track's availability.
fn playable(obj: &Json) -> Option<bool> {
    if obj.GetNamedBoolean(&"is_playable".into()) == Ok(false)
        || obj.GetNamedObject(&"restrictions".into()).is_ok()
        // Withdrawn songs can keep their id and lose every other field.
        || obj
            .GetNamedString(&"name".into())
            .is_ok_and(|name| name.is_empty())
    {
        return Some(false);
    }
    obj.GetNamedBoolean(&"is_playable".into()).ok()
}
/// A playlist row that no longer points to a playable Spotify track.
fn missing(row: &Json, inner: Option<&Json>) -> Option<Item> {
    let named = inner
        .map(|t| string(t, "name"))
        .filter(|name| !name.is_empty());
    if let Some(t) = inner {
        let kind = string(t, "type");
        if !kind.is_empty() && kind != "track" {
            return None;
        }
    }
    let flag = |o: &Json| o.GetNamedBoolean(&"is_local".into()) == Ok(true);
    let local = flag(row) || inner.is_some_and(flag);
    let artists = inner.map(credits).unwrap_or_default();
    Some(Item {
        title: named.unwrap_or_else(|| REMOVED.into()),
        artist: if local {
            "Yerel dosya".into()
        } else {
            names(&artists)
        },
        album: inner
            .and_then(|t| t.GetNamedObject(&"album".into()).ok())
            .map(|a| string(&a, "name"))
            .unwrap_or_default(),
        duration: inner.map(|t| number(t, "duration_ms")).unwrap_or_default(),
        unavailable: true,
        ..Default::default()
    })
}
fn content(row: &Json) -> Option<Json> {
    row.GetNamedObject(&"item".into())
        .or_else(|_| row.GetNamedObject(&"track".into()))
        .ok()
}
/// Marks tracks that the same page, read for the listener's market, reports
/// as unavailable. Ids stay those of the playlist: Spotify may substitute
/// others in the market view, and they would not match when removing a song.
fn mark_unavailable(data: &Json, market: &Json, page: &mut Page) {
    let rows = |o: &Json| o.GetNamedArray(&"items".into()).ok();
    let (Some(rows), Some(seen)) = (rows(data), rows(market)) else {
        return;
    };
    if rows.Size() != seen.Size() {
        return;
    }
    let mut next = 0;
    for i in 0..rows.Size().unwrap_or_default() {
        let Some(id) = rows
            .GetObjectAt(i)
            .ok()
            .and_then(|row| content(&row))
            .map(|t| string(&t, "id"))
            .filter(|id| valid_id(id))
        else {
            continue;
        };
        let uri = format!("spotify:track:{id}");
        let Some(at) = page.items[next..].iter().position(|t| t.uri == uri) else {
            continue;
        };
        next += at + 1;
        let gone = seen
            .GetObjectAt(i)
            .is_ok_and(|row| content(&row).is_none_or(|t| playable(&t) == Some(false)));
        page.items[next - 1].unavailable |= gone;
    }
}
fn playlist(row: &Json) -> Option<Item> {
    let id = string(row, "id");
    if !valid_id(&id) {
        return None;
    }
    Some(Item {
        title: string(row, "name"),
        artist: row
            .GetNamedObject(&"owner".into())
            .map(|o| string(&o, "display_name"))
            .unwrap_or_default(),
        art: image_url(row),
        uri: id,
        ..Default::default()
    })
}
fn recent_ids(data: &Json) -> Vec<String> {
    let mut ids = Vec::new();
    if let Ok(items) = data.GetNamedArray(&"items".into()) {
        for i in 0..items.Size().unwrap_or_default() {
            let Ok(context) = items
                .GetObjectAt(i)
                .and_then(|item| item.GetNamedObject(&"context".into()))
            else {
                continue;
            };
            let uri = string(&context, "uri");
            if let Some(id) = uri
                .strip_prefix("spotify:playlist:")
                .filter(|id| valid_id(id))
            {
                if !ids.iter().any(|other| other == id) {
                    ids.push(id.to_owned());
                }
                if ids.len() == 8 {
                    break;
                }
            }
        }
    }
    ids
}
fn catalog(row: &Json, kind: Kind) -> Option<Item> {
    match kind {
        Kind::Track => track(row),
        Kind::Playlist => playlist(row),
        Kind::Artist | Kind::Album => {
            let id = string(row, "id");
            if !valid_id(&id) {
                return None;
            }
            let artists = credits(row);
            Some(Item {
                uri: format!("spotify:{}:{id}", kind.key()),
                title: string(row, "name"),
                artist: if kind == Kind::Artist {
                    "Sanatçı".into()
                } else {
                    names(&artists)
                },
                album: if kind == Kind::Album {
                    string(row, "release_date").chars().take(4).collect()
                } else {
                    String::new()
                },
                art: image_url(row),
                artists,
                ..Default::default()
            })
        }
        Kind::All => None,
    }
}
fn search_page(obj: &Json, kind: Kind) -> Result<Page> {
    let mut items = Vec::new();
    let mut more = false;
    let mut found = false;
    for k in [Kind::Track, Kind::Artist, Kind::Album, Kind::Playlist] {
        if kind != Kind::All && kind != k {
            continue;
        }
        let Ok(data) = obj.GetNamedObject(&format!("{}s", k.key()).as_str().into()) else {
            continue;
        };
        found = true;
        let rows = data.GetNamedArray(&"items".into())?;
        more |= !string(&data, "next").is_empty();
        for i in 0..rows.Size()? {
            if let Ok(row) = rows.GetObjectAt(i) {
                if let Some(item) = catalog(&row, k) {
                    items.push((i, item))
                }
            }
        }
    }
    if !found {
        return Err(fail("Spotify arama sonuçlarını döndürmedi."));
    }
    items.sort_by_key(|(i, _)| *i);
    Ok(Page {
        items: items.into_iter().map(|(_, v)| v).collect(),
        more,
    })
}
fn page(obj: &Json, view: &View) -> Result<Page> {
    if let View::Search(_, kind) = view {
        return search_page(obj, *kind);
    }
    let data = obj;
    let list = data.GetNamedArray(&"items".into())?;
    let mut items = Vec::new();
    for n in 0..list.Size()? {
        let Ok(row) = list.GetObjectAt(n) else {
            continue;
        };
        if matches!(view, View::Lists) {
            items.extend(playlist(&row));
        } else if matches!(view, View::Artist(_)) {
            items.extend(catalog(&row, Kind::Album));
        } else {
            let found = content(&row);
            let listed = matches!(view, View::Playlist(_));
            let inner = found.clone().unwrap_or_else(|| row.clone());
            if let Some(mut song) = track(&inner) {
                if song.title.is_empty() {
                    song.title = REMOVED.into();
                }
                if let View::Album(album) = view {
                    song.album_id = album
                        .uri
                        .strip_prefix("spotify:album:")
                        .unwrap_or_default()
                        .into();
                    song.album.clone_from(&album.title);
                    song.art.clone_from(&album.art);
                }
                if matches!(view, View::Playlist(_)) {
                    if let Ok(album) = inner.GetNamedObject(&"album".into()) {
                        song.art = image_url(&album);
                    }
                }
                items.push(song)
            } else if listed {
                items.extend(missing(&row, found.as_ref()));
            }
        }
    }
    Ok(Page {
        items,
        more: !string(data, "next").is_empty(),
    })
}
fn play_body(uri: &str, list: Option<&str>) -> Result<String> {
    // Spotify starts an artist with the most popular songs.
    if let Some(artist) = list.filter(|_| uri.is_empty()) {
        return if artist.strip_prefix("spotify:artist:").is_some_and(valid_id) {
            Ok(format!(r#"{{"context_uri":"{artist}"}}"#))
        } else {
            Err(fail("Sanatçı bulunamadı."))
        };
    }
    if uri.strip_prefix("spotify:album:").is_some_and(valid_id) {
        return Ok(format!(r#"{{"context_uri":"{uri}"}}"#));
    }
    if let Some(id) = uri
        .strip_prefix("spotify:playlist:")
        .filter(|s| valid_id(s))
    {
        return Ok(format!(r#"{{"context_uri":"spotify:playlist:{id}"}}"#));
    }
    if !uri.strip_prefix("spotify:track:").is_some_and(valid_id) {
        return Err(fail("Geçersiz şarkı."));
    }
    match list {
        Some(context) if context.strip_prefix("spotify:album:").is_some_and(valid_id) => Ok(
            format!(r#"{{"context_uri":"{context}","offset":{{"uri":"{uri}"}}}}"#),
        ),
        Some(id) if valid_id(id) => Ok(format!(
            r#"{{"context_uri":"spotify:playlist:{id}","offset":{{"uri":"{uri}"}}}}"#
        )),
        Some(_) => Err(fail("Geçersiz liste.")),
        None => Ok(format!(r#"{{"uris":["{uri}"]}}"#)),
    }
}
fn route(view: &View, offset: u32) -> Result<String> {
    let suffix = format!("limit={}&offset={offset}", page_size(view));
    Ok(match view {
        View::Search(q, k) => format!("/search?type={}&q={}&{suffix}", k.key(), auth::encode(q)?),
        View::Artist(a) => format!(
            "/artists/{}/albums?{suffix}",
            a.uri
                .strip_prefix("spotify:artist:")
                .filter(|s| valid_id(s))
                .ok_or_else(|| fail("Sanatçı bulunamadı."))?
        ),
        View::Album(a) => format!(
            "/albums/{}/tracks?{suffix}",
            a.uri
                .strip_prefix("spotify:album:")
                .filter(|s| valid_id(s))
                .ok_or_else(|| fail("Albüm bulunamadı."))?
        ),
        View::Liked => format!("/me/tracks?{suffix}"),
        View::Lists => format!("/me/playlists?{suffix}"),
        View::Playlist(item) if valid_id(&item.uri) => {
            format!("/playlists/{}/items?{suffix}", item.uri)
        }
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

    // Player commands acknowledge success with the HTTP status, not a JSON document.
    fn acknowledged(method: &str, url: &str, status: i32) -> bool {
        method != "GET"
            && url.starts_with(&format!("{API}/me/player/"))
            && (200..300).contains(&status)
    }

    fn request(&mut self, method: &str, url: &str, body: Option<&str>) -> Result<Option<Json>> {
        if self.cooldown.is_some_and(|until| Instant::now() < until) {
            return Err(fail("Spotify istek sınırı. Biraz bekle."));
        }
        #[cfg(test)]
        if let Some((status, data)) = self.responses.pop_front() {
            if method != "GET" {
                self.writes
                    .push((method.into(), url.into(), body.unwrap_or_default().into()));
            }
            if Self::acknowledged(method, url, status) {
                return Ok(None);
            }
            return self.parse_response(url, status, &data);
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
            } else if url.ends_with("/images") {
                "image/jpeg"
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
        let status = response.StatusCode()?.0;
        if status == 429 {
            let seconds = response
                .Headers()?
                .Lookup(&"Retry-After".into())
                .ok()
                .and_then(|s| s.to_string().parse::<u32>().ok())
                .unwrap_or(30)
                .max(1);
            self.cooldown = Some(Instant::now() + Duration::from_secs(seconds.into()));
        }
        if status == 204 || Self::acknowledged(method, url, status) {
            return Ok(None);
        }
        let data =
            if (200..300).contains(&status) || status == 403 || (url == TOKEN && status == 400) {
                response.Content()?.ReadAsStringAsync()?.join()?.to_string()
            } else {
                String::new()
            };
        self.parse_response(url, status, &data)
    }

    fn parse_response(&mut self, url: &str, status: i32, data: &str) -> Result<Option<Json>> {
        match status {
            200..=299 if data.is_empty() => Ok(None),
            200..=299 => Ok(Some(Json::Parse(&data.into())?)),
            400 if url == TOKEN => {
                self.revoked = Json::Parse(&data.into())
                    .is_ok_and(|json| string(&json, "error") == "invalid_grant")
                    && !self.session.refresh.is_empty();
                Err(fail(
                    "Spotify oturumu yenilenemedi. Hesap bağlantını kontrol et.",
                ))
            }
            401 => {
                self.expires = None;
                Err(fail("Oturum yenilenemedi. Hesabını yeniden bağla."))
            }
            403 if url == format!("{API}/me")
                || url.starts_with(&format!("{API}/me/playlists?")) =>
            {
                self.access_denied = Some(
                    data.to_ascii_lowercase()
                        .contains("user may not be registered"),
                );
                Err(fail("Spotify kitaplığa erişimi reddetti (403)."))
            }
            403 if url.contains("/me/library?") || url.ends_with("/items") => {
                self.scope_denied =
                    data.to_ascii_lowercase().contains("scope") || self.granted.is_none();
                Err(fail(if url.ends_with("/items") {
                    "Bu listeyi düzenleme iznin yok (403)."
                } else {
                    "Spotify Beğenilenler’e eklemeyi reddetti (403)."
                }))
            }
            403 => Err(fail(
                "Erişim reddedildi. Premium ve uygulama izinlerini kontrol et.",
            )),
            404 if url.starts_with(&format!("{API}/playlists/"))
                && url.ends_with("?fields=id,name,owner,public") =>
            {
                Ok(None)
            }
            404 => Err(fail(
                "İçerik veya cihaz bulunamadı. Spotify'da bir şarkı başlat.",
            )),
            429 => Err(fail("Spotify istek sınırı. Biraz bekle.")),
            _ if url == TOKEN => Err(fail(
                "Giriş başarısız. Client ID ve yönlendirme adresini kontrol et.",
            )),
            _ => Err(fail("Spotify isteği tamamlanamadı.")),
        }
    }

    fn exchange(&mut self, form: &str) -> Result<()> {
        if self.receive_token(form)? {
            self.persist();
        }
        Ok(())
    }

    fn receive_token(&mut self, form: &str) -> Result<bool> {
        let json = self
            .request("POST", TOKEN, Some(form))?
            .ok_or_else(|| fail("Giriş yanıtı alınamadı."))?;
        let access = string(&json, "access_token");
        if access.is_empty() {
            return Err(fail("Giriş başarısız."));
        }
        self.access = access;
        if let Ok(scope) = json.GetNamedString(&"scope".into()) {
            self.granted = Some(scope.to_string());
            self.can_read_recent = scope
                .to_string()
                .split_whitespace()
                .any(|s| s == "user-read-recently-played");
        }
        let refresh = string(&json, "refresh_token");
        let refreshed = !refresh.is_empty();
        if refreshed {
            self.session.refresh = refresh;
        }
        let seconds = number(&json, "expires_in").saturating_sub(60);
        self.expires = Some(Instant::now() + Duration::from_secs(seconds.into()));
        Ok(refreshed)
    }

    fn persist(&mut self) {
        self.saved =
            !self.session.refresh.is_empty() && crate::vault::save(self.session.encode()).is_ok();
    }

    fn connected(&mut self) -> Reply {
        self.user_id.clear();
        let mut photo = String::new();
        if let Ok(Some(profile)) = self.request("GET", &format!("{API}/me"), None) {
            self.user_id = string(&profile, "id");
            photo = image_url(&profile);
            let name = ["display_name", "account_id", "id"]
                .iter()
                .map(|k| string(&profile, k))
                .find(|s| !s.trim().is_empty());
            if let Some(name) = name {
                let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
                if !name.is_empty() && name != self.session.name {
                    self.session.name = name;
                    self.persist();
                }
            }
        }
        Reply::Connected(
            self.session.name.clone(),
            self.session.recent.clone(),
            self.can_read_recent,
            photo,
        )
    }

    fn ensure_access(&mut self) -> Result<()> {
        if self.expires.is_none_or(|until| Instant::now() >= until) {
            if self.session.refresh.is_empty() {
                return Err(fail("Hesabını tekrar bağla."));
            }
            let form = format!(
                "grant_type=refresh_token&client_id={}&refresh_token={}",
                self.session.id,
                auth::encode(&self.session.refresh)?
            );
            self.exchange(&form)?;
        }
        Ok(())
    }

    fn api(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<Option<Json>> {
        self.ensure_access()?;
        let url = format!("{API}{path}");
        let result = self.request(method, &url, body);
        // Only a rejected bearer token clears expires. Never replay on a network error.
        if result.is_err() && self.expires.is_none() && !self.session.refresh.is_empty() {
            self.ensure_access()?;
            return self.request(method, &url, body);
        }
        result
    }

    /// Optional second look at a page. Its failure never affects the list.
    fn market_page(&mut self, path: &str) -> Option<Json> {
        if self.market_retry.is_some_and(|at| Instant::now() < at) {
            return None;
        }
        let url = format!("{API}{path}&market=from_token");
        let denied = (self.access_denied, self.scope_denied);
        let expires = self.expires;
        let result = self.request("GET", &url, None);
        if result.is_err() {
            (self.access_denied, self.scope_denied) = denied;
            self.expires = expires;
            self.market_retry = Some(Instant::now() + Duration::from_secs(300));
        }
        result.ok().flatten()
    }

    pub(crate) fn image(&mut self, url: &str) -> Result<Arc<[u8]>> {
        if !cover_url(url) {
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
        let Some((row, mut item)) = obj
            .GetNamedObject(&"item".into())
            .ok()
            .and_then(|v| track(&v).map(|item| (v, item)))
        else {
            return Ok(None);
        };
        // The current song is also shown large.
        if let Ok(album) = row.GetNamedObject(&"album".into()) {
            item.art = sized_image(&album, u32::MAX);
        }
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
            context_name: String::new(),
            context: obj
                .GetNamedObject(&"context".into())
                .map(|o| string(&o, "uri"))
                .unwrap_or_default(),
            shuffle: obj
                .GetNamedBoolean(&"shuffle_state".into())
                .unwrap_or(false),
            repeat: Repeat::parse(&string(&obj, "repeat_state")),
            item,
            position: number(&obj, "progress_ms"),
            volume,
            device: string(&device, "name"),
            playing,
            cover,
        }))
    }

    pub fn handle(&mut self, cmd: &Command, cancel: &AtomicBool) -> Result<Reply> {
        self.access_denied = None;
        let result = self.execute(cmd, cancel);
        if self.revoked {
            let id = std::mem::take(&mut self.session.id);
            *self = Self::default();
            crate::vault::forget()?;
            return Ok(Reply::Expired(id));
        }
        if let Some(registration) = self.access_denied.take() {
            return Ok(Reply::AccessDenied { registration });
        }
        result
    }

    fn missing(&self, scope: &str) -> bool {
        self.granted
            .as_ref()
            .is_some_and(|s| !s.split_whitespace().any(|v| v == scope))
    }

    fn renew(&mut self, cancel: &AtomicBool) -> Result<()> {
        if self.user_id.is_empty() {
            let me = self
                .api("GET", "/me", None)?
                .ok_or_else(|| fail("Hesap doğrulanamadı."))?;
            self.user_id = string(&me, "id");
        }
        if self.user_id.is_empty() {
            return Err(fail("Hesap doğrulanamadı."));
        }
        let form = auth::authorize(&self.session.id, cancel, true)?;
        let mut candidate = Web::default();
        if !candidate.receive_token(&form)? {
            return Err(fail("Yeni oturum alınamadı."));
        }
        self.accept_renewal(candidate, cancel)
    }

    fn accept_renewal(&mut self, mut candidate: Web, cancel: &AtomicBool) -> Result<()> {
        let me = candidate
            .api("GET", "/me", None)?
            .ok_or_else(|| fail("Hesap doğrulanamadı."))?;
        if self.user_id.is_empty() || string(&me, "id") != self.user_id {
            return Err(fail(
                "Farklı hesap seçildi. Bağlı Spotify hesabınla onayla.",
            ));
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(fail("İzin yenileme iptal edildi."));
        }
        self.access = candidate.access;
        self.expires = candidate.expires;
        self.granted = candidate.granted;
        self.can_read_recent = candidate.can_read_recent;
        self.session.refresh = candidate.session.refresh;
        self.persist();
        Ok(())
    }

    fn save_track(&mut self, track: &crate::SaveTrack) -> Result<Reply> {
        let uri = &track.uri;
        if !uri.strip_prefix("spotify:track:").is_some_and(valid_id) {
            return Err(fail("Yalnızca Spotify şarkıları eklenebilir."));
        }
        self.ensure_access()?;
        if let Some(id) = &track.playlist {
            if !valid_id(id) {
                return Err(fail("Liste kimliği geçersiz."));
            }
            if self.user_id.is_empty() {
                let me = self
                    .api("GET", "/me", None)?
                    .ok_or_else(|| fail("Hesap bulunamadı."))?;
                self.user_id = string(&me, "id");
            }
            let Some(list) = self.api(
                "GET",
                &format!("/playlists/{id}?fields=id,name,owner,public"),
                None,
            )?
            else {
                return self.save_liked(uri);
            };
            let owner = list
                .GetNamedObject(&"owner".into())
                .map(|o| string(&o, "id"))
                .unwrap_or_default();
            if self.user_id.is_empty() || owner.is_empty() || string(&list, "id") != *id {
                return Err(fail("Liste sahibi doğrulanamadı. Şarkı eklenmedi."));
            }
            if owner == self.user_id {
                let public = list.GetNamedBoolean(&"public".into()).ok();
                let private_missing = self.missing("playlist-modify-private");
                let public_missing = self.missing("playlist-modify-public");
                if (public != Some(false) && public_missing)
                    || (public != Some(true) && private_missing)
                {
                    return Ok(Reply::NeedPermission);
                }
                let body = format!(r#"{{"uris":["{uri}"]}}"#);
                self.api("POST", &format!("/playlists/{id}/items"), Some(&body))?;
                return Ok(Reply::Added(Some(string(&list, "name"))));
            }
        }
        self.save_liked(uri)
    }
    fn save_liked(&mut self, uri: &str) -> Result<Reply> {
        if self.missing("user-library-modify") {
            return Ok(Reply::NeedPermission);
        }
        self.api(
            "PUT",
            &format!("/me/library?uris={}", auth::encode(uri)?),
            None,
        )?;
        Ok(Reply::Added(None))
    }

    fn execute(&mut self, cmd: &Command, cancel: &AtomicBool) -> Result<Reply> {
        match cmd {
            Command::RemoveTrack { playlist, uri } => {
                if !valid_id(playlist) || !uri.strip_prefix("spotify:track:").is_some_and(valid_id)
                {
                    return Err(fail("Liste veya şarkı kimliği geçersiz."));
                }
                let body = format!(r#"{{"items":[{{"uri":"{uri}"}}]}}"#);
                self.scope_denied = false;
                let result = self.api(
                    "DELETE",
                    &format!("/playlists/{playlist}/items"),
                    Some(&body),
                );
                if self.scope_denied {
                    return Err(fail(
                        "Liste düzenleme izni eksik. Hesap ekranından izinleri yenile.",
                    ));
                }
                result?;
                return Ok(Reply::Removed);
            }
            Command::Save(track) => {
                self.scope_denied = false;
                let result = self.save_track(track);
                return if self.scope_denied {
                    Ok(Reply::NeedPermission)
                } else {
                    result
                };
            }
            Command::Renew(pending) => {
                self.renew(cancel)?;
                if let Some(track) = pending {
                    return match self.save_track(track)? {
                        Reply::NeedPermission => {
                            Err(fail("Spotify ekleme iznini vermedi. Şarkı eklenmedi."))
                        }
                        other => Ok(other),
                    };
                }
                return Ok(Reply::Renewed);
            }
            Command::Restore => {
                if self.session.refresh.is_empty() {
                    let Some(session) = crate::vault::read(Session::decode)? else {
                        return Ok(Reply::NoAccount);
                    };
                    self.session = session;
                    crate::vault::remember_client(&self.session.id);
                    self.saved = true;
                }
                if self.ensure_access().is_err() {
                    return Ok(Reply::Offline(self.session.name.clone()));
                }
                return Ok(self.connected());
            }
            Command::Login(id) => {
                let form = auth::authorize(id, cancel, false)?;
                if cancel.load(Ordering::Relaxed) {
                    return Err(fail("Giriş iptal edildi."));
                }
                self.session = Session {
                    id: id.clone(),
                    ..Default::default()
                };
                self.saved = false;
                self.granted = None;
                self.exchange(&form)?;
                crate::vault::remember_client(id);
                return Ok(self.connected());
            }
            Command::Logout => {
                crate::vault::forget()?;
                *self = Self::default();
                return Ok(Reply::Disconnected);
            }
            Command::DeleteList(id) => {
                if !valid_id(id) {
                    return Err(fail("Geçersiz liste."));
                }
                self.api(
                    "DELETE",
                    &format!("/me/library?uris=spotify%3Aplaylist%3A{id}"),
                    None,
                )?;
                self.session.recent.retain(|v| v != id);
                self.persist();
                return Ok(Reply::Deleted(id.clone()));
            }
            Command::AddTo(uri, list) => {
                if !valid_id(&list.uri) || !uri.strip_prefix("spotify:track:").is_some_and(valid_id)
                {
                    return Err(fail("Geçersiz parça veya liste."));
                }
                let body = format!(r#"{{"uris":["{uri}"]}}"#);
                self.api(
                    "POST",
                    &format!("/playlists/{}/items", list.uri),
                    Some(&body),
                )?;
                return Ok(Reply::Added(Some(list.title.clone())));
            }
            Command::Enqueue(uri) => {
                if !uri.strip_prefix("spotify:track:").is_some_and(valid_id) {
                    return Err(fail("Sıraya yalnızca Spotify şarkısı eklenebilir."));
                }
                self.api(
                    "POST",
                    &format!("/me/player/queue?uri={}", auth::encode(uri)?),
                    None,
                )?;
                return Ok(Reply::Queued);
            }
            Command::Queue => {
                let Some(data) = self.api("GET", "/me/player/queue", None)? else {
                    return Ok(Reply::Queue(Vec::new()));
                };
                let rows = data.GetNamedArray(&"queue".into())?;
                let mut items = Vec::new();
                for i in 0..rows.Size()? {
                    let Ok(row) = rows.GetObjectAt(i) else {
                        continue;
                    };
                    if let Some(mut item) = track(&row) {
                        if let Ok(album) = row.GetNamedObject(&"album".into()) {
                            item.art = image_url(&album);
                        }
                        items.push(item);
                    } else if !string(&row, "name").is_empty() {
                        items.push(Item {
                            title: string(&row, "name"),
                            uri: string(&row, "uri"),
                            art: image_url(&row),
                            ..Default::default()
                        });
                    }
                }
                return Ok(Reply::Queue(items));
            }
            Command::Poll => {
                let player = self.poll()?;
                self.playing = player.as_ref().is_some_and(|p| p.playing);
                return Ok(Reply::Player(player));
            }
            Command::Remember(id) if valid_id(id) => {
                if self.session.recent.first() != Some(id) {
                    self.session.recent.retain(|v| v != id);
                    self.session.recent.insert(0, id.clone());
                    self.session.recent.truncate(8);
                    self.persist();
                }
                return Ok(Reply::Stored);
            }
            Command::Recent if self.can_read_recent => {
                let data = self
                    .api("GET", "/me/player/recently-played?limit=50", None)
                    .ok()
                    .flatten();
                let mut ids = data.as_ref().map(recent_ids).unwrap_or_default();
                // Only Spotify playback history can supply a target here. The
                // library below also contains cached entries for display.
                let last_played = ids.first().cloned();
                let songs = data
                    .as_ref()
                    .and_then(|d| page(d, &View::Liked).ok())
                    .map(|p| p.items)
                    .unwrap_or_default();
                for id in &self.session.recent {
                    if ids.len() == 8 {
                        break;
                    }
                    if !ids.contains(id) {
                        ids.push(id.clone());
                    }
                }
                if ids != self.session.recent {
                    self.session.recent.clone_from(&ids);
                    self.persist();
                }
                return Ok(Reply::Recent(ids, songs, last_played));
            }
            Command::ArtistInfo(uri, name) => {
                let artist = if let Some(id) = uri
                    .strip_prefix("spotify:artist:")
                    .filter(|id| valid_id(id))
                {
                    self.api("GET", &format!("/artists/{id}"), None)?
                        .and_then(|row| catalog(&row, Kind::Artist))
                        .filter(|a| a.uri == *uri)
                } else if uri.is_empty() && !name.trim().is_empty() {
                    let search = View::Search(name.clone(), Kind::Artist);
                    let data = self
                        .api("GET", &route(&search, 0)?, None)?
                        .ok_or_else(|| fail("Sanatçı bulunamadı."))?;
                    let key = name.trim().to_lowercase();
                    let mut exact = page(&data, &search)?
                        .items
                        .into_iter()
                        .filter(|a| a.title.trim().to_lowercase() == key);
                    let first = exact.next();
                    first.filter(|_| exact.next().is_none())
                } else {
                    None
                };
                return Ok(Reply::ArtistInfo(artist));
            }
            Command::Genres(id) => {
                if !valid_id(id) {
                    return Err(fail("Sanatçı bulunamadı."));
                }
                let row = self.api("GET", &format!("/artists/{id}"), None)?;
                return Ok(Reply::Genres(row.as_ref().map(genres).unwrap_or_default()));
            }
            Command::Similar(query, offset) => {
                let search = View::Search(query.clone(), Kind::Track);
                let data = self
                    .api("GET", &route(&search, *offset)?, None)?
                    .ok_or_else(|| fail("Öneriler alınamadı."))?;
                return Ok(Reply::Page(page(&data, &search)?));
            }
            Command::TrackInfo(id) => {
                if !valid_id(id) {
                    return Err(fail("Geçersiz şarkı."));
                }
                let song = self
                    .api("GET", &format!("/tracks/{id}"), None)?
                    .and_then(|row| track(&row))
                    .ok_or_else(|| fail("Şarkı bilgileri alınamadı."))?;
                return Ok(Reply::TrackInfo(song));
            }
            Command::ReadPlaylist(id) => {
                if !valid_id(id) {
                    return Err(fail("Geçersiz liste."));
                }
                let row = self
                    .api(
                        "GET",
                        &format!("/playlists/{id}?fields=id,name,description,owner,images"),
                        None,
                    )?
                    .ok_or_else(|| fail("Liste bulunamadı."))?;
                let item = playlist(&row)
                    .filter(|i| i.uri == *id)
                    .ok_or_else(|| fail("Liste okunamadı."))?;
                return Ok(Reply::PlaylistRead(
                    crate::PlaylistDraft {
                        id: Some(id.clone()),
                        title: item.title,
                        description: string(&row, "description"),
                        cover: None,
                    },
                    item.art,
                ));
            }
            Command::WritePlaylist(d) => {
                if d.title.trim().is_empty()
                    || d.id.as_ref().is_some_and(|s| !valid_id(s))
                    || d.cover.as_ref().is_some_and(|b| b.len() > 192 * 1024)
                {
                    return Err(fail("Liste adını ve kapağını kontrol et."));
                }
                if (d.cover.is_some() && self.missing("ugc-image-upload"))
                    || self.missing("playlist-modify-private")
                    || self.missing("playlist-modify-public")
                {
                    return Ok(Reply::NeedPermission);
                }
                let quote = |s: &str| -> Result<String> {
                    Ok(
                        windows::Data::Json::JsonValue::CreateStringValue(&s.into())?
                            .Stringify()?
                            .to_string(),
                    )
                };
                let body = format!(
                    r#"{{"name":{},"description":{}{}}}"#,
                    quote(d.title.trim())?,
                    quote(&d.description)?,
                    if d.id.is_none() {
                        r#","public":false"#
                    } else {
                        ""
                    }
                );
                let mut item = if let Some(id) = &d.id {
                    self.api("PUT", &format!("/playlists/{id}"), Some(&body))?;
                    Item {
                        uri: id.clone(),
                        ..Default::default()
                    }
                } else {
                    self.api("POST", "/me/playlists", Some(&body))?
                        .and_then(|r| playlist(&r))
                        .ok_or_else(|| fail("Liste kimliği alınamadı. Kitaplığı kontrol et."))?
                };
                item.title = d.title.trim().to_string();
                let mut ok = true;
                if let Some(bytes) = &d.cover {
                    let data = CryptographicBuffer::EncodeToBase64String(
                        &CryptographicBuffer::CreateFromByteArray(bytes)?,
                    )?
                    .to_string();
                    ok = self
                        .api(
                            "PUT",
                            &format!("/playlists/{}/images", item.uri),
                            Some(&data),
                        )
                        .is_ok();
                }
                return Ok(Reply::PlaylistWritten(item, ok));
            }
            Command::PlaylistInfo(id) if valid_id(id) => {
                let item = self
                    .api(
                        "GET",
                        &format!("/playlists/{id}?fields=id,name,owner,images"),
                        None,
                    )
                    .ok()
                    .flatten()
                    .and_then(|row| playlist(&row))
                    .filter(|item| item.uri == *id);
                return Ok(Reply::PlaylistInfo(item));
            }
            Command::Recent | Command::Remember(_) | Command::PlaylistInfo(_) => {
                return Err(fail("Liste geçmişi kullanılamıyor."))
            }
            Command::Browse(view, offset) => {
                let data = self
                    .api("GET", &route(view, *offset)?, None)?
                    .ok_or_else(|| fail("Liste alınamadı."))?;
                let mut result = page(&data, view)?;
                if matches!(view, View::Playlist(_) | View::Liked) && !result.items.is_empty() {
                    if let Some(market) = self.market_page(&route(view, *offset)?) {
                        mark_unavailable(&data, &market, &mut result);
                    }
                }
                return Ok(Reply::Page(result));
            }
            Command::Pause => {
                self.api("PUT", "/me/player/pause", None)?;
                self.playing = false;
            }
            Command::ResumeAt(ms) => {
                self.api(
                    "PUT",
                    "/me/player/play",
                    Some(&format!(r#"{{"position_ms":{ms}}}"#)),
                )?;
                self.playing = true;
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
            Command::Shuffle(on) => {
                self.api("PUT", &format!("/me/player/shuffle?state={on}"), None)?;
            }
            Command::Repeat(mode) => {
                let state = match mode {
                    Repeat::Off => "off",
                    Repeat::Context => "context",
                    Repeat::Track => "track",
                };
                self.api("PUT", &format!("/me/player/repeat?state={state}"), None)?;
            }
            Command::Play(uri) | Command::PlayInList(_, uri) => {
                let list = if let Command::PlayInList(id, _) = cmd {
                    Some(id.as_str())
                } else {
                    None
                };
                let body = play_body(uri, list)?;
                self.api("PUT", "/me/player/play", Some(&body))?;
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
        let view = View::Search("A & B".into(), Kind::Track);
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
    fn artist_profiles_use_spotify_images_and_skip_ambiguous_names() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        let artist = r#"{"id":"abc","name":"Ada","images":[{"width":160,"url":"https://i.scdn.co/image/portrait"}]}"#;
        web.responses.extend([
            (200, artist.into()),
            (200, format!(r#"{{"artists":{{"items":[{artist}]}}}}"#)),
            (
                200,
                format!(r#"{{"artists":{{"items":[{artist},{{"id":"xyz","name":"Ada"}}]}}}}"#),
            ),
        ]);
        for uri in ["spotify:artist:abc", ""] {
            let reply = web
                .handle(
                    &Command::ArtistInfo(uri.into(), "Ada".into()),
                    &AtomicBool::new(false),
                )
                .unwrap();
            assert!(
                matches!(reply,Reply::ArtistInfo(Some(a)) if a.art.ends_with("/portrait")&&a.uri=="spotify:artist:abc")
            );
        }
        assert!(matches!(
            web.handle(
                &Command::ArtistInfo(String::new(), "Ada".into()),
                &AtomicBool::new(false)
            ),
            Ok(Reply::ArtistInfo(None))
        ));
    }
    #[test]
    fn queue_preserves_order_repeats_and_uses_the_active_device() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        let cancel = AtomicBool::new(false);
        web.responses.extend([(204,String::new()),(200,format!(r#"{{"currently_playing":null,"queue":[{SONG},{{"name":"Bölüm","type":"episode"}},{SONG}]}}"#))]);
        assert!(web
            .handle(&Command::Enqueue("spotify:album:abc".into()), &cancel)
            .is_err());
        assert!(matches!(
            web.handle(&Command::Enqueue("spotify:track:123xyz".into()), &cancel),
            Ok(Reply::Queued)
        ));
        assert_eq!(
            web.writes,
            [(
                "POST".into(),
                format!("{API}/me/player/queue?uri=spotify%3Atrack%3A123xyz"),
                String::new()
            )]
        );
        let Reply::Queue(items) = web.handle(&Command::Queue, &cancel).unwrap() else {
            panic!()
        };
        assert_eq!(
            items.iter().map(|v| v.title.as_str()).collect::<Vec<_>>(),
            ["Kıyı", "Bölüm", "Kıyı"]
        );
    }
    #[test]
    fn resolves_playing_track_links() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        web.responses.push_back((200,r#"{"id":"song","type":"track","name":"Kıyı","album":{"name":"Gece","id":"rec"},"artists":[{"name":"Ada","id":"ada"},{"name":"Mavi","id":"mavi"}]}"#.into()));
        let Reply::TrackInfo(song) = web
            .handle(&Command::TrackInfo("song".into()), &AtomicBool::new(false))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(song.album_id, "rec");
        assert_eq!(song.artists[1].0, "mavi");
        assert!(web.writes.is_empty());
    }
    #[test]
    fn suggestions_read_genres_and_search_songs() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        web.responses.extend([
            (200, r#"{"id":"ada","genres":["indie rock",""]}"#.into()),
            (200, r#"{"id":"ada"}"#.into()),
            (
                200,
                format!(r#"{{"tracks":{{"items":[{SONG}],"next":null}}}}"#),
            ),
        ]);
        let cancel = AtomicBool::new(false);
        for expected in [vec!["indie rock"], vec![]] {
            let reply = web.handle(&Command::Genres("ada".into()), &cancel);
            assert!(matches!(reply, Ok(Reply::Genres(g)) if g == expected));
        }
        let reply = web.handle(
            &Command::Similar("genre:\"indie rock\"".into(), 10),
            &cancel,
        );
        assert!(matches!(reply, Ok(Reply::Page(p)) if p.items[0].title == "Kıyı"));
        assert_eq!(
            route(
                &View::Search("genre:\"indie rock\"".into(), Kind::Track),
                10
            )
            .unwrap(),
            "/search?type=track&q=genre%3A%22indie%20rock%22&limit=10&offset=10"
        );
    }
    #[test]
    fn multi_search_and_artist_discography() {
        assert_eq!(
            play_body("spotify:track:abc", Some("spotify:album:rec")).unwrap(),
            r#"{"context_uri":"spotify:album:rec","offset":{"uri":"spotify:track:abc"}}"#
        );
        let data=Json::Parse(&format!(r#"{{"tracks":{{"items":[{SONG}]}},"artists":{{"items":[{{"id":"art","name":"Ada"}}]}},"albums":{{"items":[{{"id":"rec","name":"Kıyı","release_date":"2025-02-03"}}]}},"playlists":{{"items":[null,{{"id":"mix","name":"Liste"}}],"next":"url"}}}}"#).into()).unwrap();
        let view = View::Search("A&B".into(), Kind::All);
        assert_eq!(
            route(&view, 0).unwrap(),
            "/search?type=track,artist,album,playlist&q=A%26B&limit=10&offset=0"
        );
        let p = page(&data, &view).unwrap();
        assert!(p.more);
        assert_eq!(
            p.items.iter().map(|v| v.uri.as_str()).collect::<Vec<_>>(),
            [
                "spotify:track:123xyz",
                "spotify:artist:art",
                "spotify:album:rec",
                "mix"
            ]
        );
        let artist = View::Artist(p.items[1].clone());
        assert_eq!(
            route(&artist, 10).unwrap(),
            "/artists/art/albums?limit=10&offset=10"
        );
        let disc = page(&data.GetNamedObject(&"albums".into()).unwrap(), &artist).unwrap();
        let album = View::Album(disc.items[0].clone());
        assert_eq!(
            route(&album, 0).unwrap(),
            "/albums/rec/tracks?limit=10&offset=0"
        );
        let tracks=Json::Parse(&r#"{"items":[{"id":"abc","type":"track","name":"Gece","artists":[{"name":"Ada","id":"art"}]}]}"#.into()).unwrap();
        assert_eq!(page(&tracks, &album).unwrap().items[0].album, "Kıyı");
        assert_eq!(
            play_body("spotify:album:rec", None).unwrap(),
            r#"{"context_uri":"spotify:album:rec"}"#
        );
    }
    #[test]
    fn recent_contexts_and_track_thumbnails() {
        let data=Json::Parse(&r#"{"items":[{"context":{"uri":"spotify:playlist:two"}},{"context":null},{"context":{"uri":"spotify:album:abc"}},{"context":{"uri":"spotify:playlist:two"}},{"context":{"uri":"spotify:playlist:one"}}]}"#.into()).unwrap();
        assert_eq!(recent_ids(&data), ["two", "one"]);
        let songs=Json::Parse(&r#"{"items":[{"item":{"id":"abc","type":"track","artists":[],"album":{"images":[{"width":640,"url":"https://i.scdn.co/image/large"},{"width":64,"url":"https://i.scdn.co/image/small"}]}}}]}"#.into()).unwrap();
        let tracks = page(&songs, &View::Playlist(Item::default())).unwrap();
        assert_eq!(tracks.items[0].art, "https://i.scdn.co/image/large");
    }
    #[test]
    fn play_playlist_context() {
        assert_eq!(
            play_body("spotify:track:abc", Some("xyz")).unwrap(),
            r#"{"context_uri":"spotify:playlist:xyz","offset":{"uri":"spotify:track:abc"}}"#
        );
        assert_eq!(
            play_body("spotify:playlist:xyz", None).unwrap(),
            r#"{"context_uri":"spotify:playlist:xyz"}"#
        );
        assert!(play_body("spotify:track:abc", Some("bad/id")).is_err());
        assert_eq!(
            play_body("", Some("spotify:artist:abc")).unwrap(),
            r#"{"context_uri":"spotify:artist:abc"}"#
        );
        for bad in ["spotify:artist:a\"b", "spotify:playlist:abc", "abc"] {
            assert!(play_body("", Some(bad)).is_err());
        }
    }
    #[test]
    fn playlist_covers() {
        let data = Json::Parse(&r#"{"items":[
            {"id":"a","images":[{"url":"https://i.scdn.co/image/big","width":640},{"url":"https://mosaic.scdn.co/300/abc","width":300}]},
            {"id":"b","images":null},{"id":"c","images":[]},
            {"id":"d","images":[{"url":"https://image-cdn-ak.spotifycdn.com/image/custom","width":null}]}
        ]}"#.into()).unwrap();
        let p = page(&data, &View::Lists).unwrap();
        assert_eq!(p.items[0].art, "https://mosaic.scdn.co/300/abc");
        assert!(p.items[1].art.is_empty() && p.items[2].art.is_empty());
        assert!(p.items[3].art.ends_with("/custom"));
        assert!(!cover_url("https://i.scdn.co.example.org/image/a"));
        assert!(!cover_url("https://example.org?.scdn.co/a"));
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
    fn removed_songs_stay_in_playlists_as_unavailable() {
        let view = View::Playlist(Item {
            uri: "list".into(),
            ..Default::default()
        });
        let rows = |tail: &str| {
            format!(
                r#"{{"items":[{{"item":{SONG}}},{{"item":null}},{{"item":{{"type":"track","id":"gone","name":"","artists":[]}}}},
                {{"is_local":true,"item":{{"type":"track","id":null,"name":"Kaset"}}}},{{"item":{{"type":"episode","id":"pod","name":"Bölüm"}}}},
                {{"item":{{"type":"track","id":"old","name":"Eski","artists":[{{"name":"Ada"}}]{tail}}}}}],"next":null}}"#
            )
        };
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        let read = |web: &mut Web| {
            let Ok(Reply::Page(p)) =
                web.handle(&Command::Browse(view.clone(), 0), &AtomicBool::new(false))
            else {
                panic!()
            };
            p.items
                .into_iter()
                .map(|t| (t.title, t.uri, t.unavailable))
                .collect::<Vec<_>>()
        };
        let song = |title: &str, uri: &str, off| (title.to_owned(), uri.to_owned(), off);
        let expected = |old| {
            vec![
                song("Kıyı", "spotify:track:123xyz", false),
                song(REMOVED, "", true),
                song(REMOVED, "spotify:track:gone", true),
                song("Kaset", "", true),
                song("Eski", "spotify:track:old", old),
            ]
        };
        web.responses
            .extend([(200, rows("")), (200, rows(r#","is_playable":false"#))]);
        assert_eq!(read(&mut web), expected(true));
        // A failed availability lookup leaves the list intact and is not repeated.
        web.responses.extend([(200, rows("")), (400, "{}".into())]);
        assert_eq!(read(&mut web), expected(false));
        web.responses.push_back((200, rows("")));
        assert_eq!(read(&mut web), expected(false));
        assert!(web.responses.is_empty());
    }
    #[test]
    fn rejects_non_ids() {
        assert!(route(
            &View::Playlist(Item {
                uri: "../me".into(),
                ..Default::default()
            }),
            0
        )
        .is_err());
        assert!(!valid_id("id\""));
        assert!(!valid_id(""));
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use crate::vault;

    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = vault::forget();
        }
    }
    #[test]
    fn save_track_uses_owner_id_and_never_writes_to_another_users_list() {
        for owner in ["me", "other", ""] {
            let mut web = Web {
                expires: Some(Instant::now() + Duration::from_secs(600)),
                ..Default::default()
            };
            web.responses.extend([
                (200,r#"{"id":"me","display_name":"Same"}"#.into()),
                (200,format!(r#"{{"id":"list","name":"Mix","owner":{{"id":"{owner}","display_name":"Same"}}}}"#)),
                (201,String::new())
            ]);
            let track = crate::SaveTrack {
                uri: "spotify:track:song".into(),
                playlist: Some("list".into()),
            };
            let result = web.save_track(&track);
            match owner {
                "me" => {
                    assert!(matches!(result,Ok(Reply::Added(Some(n))) if n=="Mix"));
                    assert_eq!(
                        web.writes,
                        [(
                            "POST".into(),
                            format!("{API}/playlists/list/items"),
                            r#"{"uris":["spotify:track:song"]}"#.into()
                        )]
                    );
                }
                "other" => {
                    assert!(matches!(result, Ok(Reply::Added(None))));
                    assert_eq!(
                        web.writes,
                        [(
                            "PUT".into(),
                            format!("{API}/me/library?uris=spotify%3Atrack%3Asong"),
                            String::new()
                        )]
                    );
                }
                _ => assert!(result.is_err() && web.writes.is_empty()),
            }
        }
    }

    #[test]
    fn remove_targets_only_the_named_playlist_and_track() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        let remove = |playlist: &str, uri: &str| Command::RemoveTrack {
            playlist: playlist.into(),
            uri: uri.into(),
        };
        let cancel = AtomicBool::new(false);
        assert!(web
            .handle(&remove("abc/other", "spotify:track:song"), &cancel)
            .is_err());
        assert!(web
            .handle(&remove("abc", "spotify:album:fake"), &cancel)
            .is_err());
        web.responses
            .push_back((200, r#"{"snapshot_id":"new"}"#.into()));
        assert!(matches!(
            run(&mut web, remove("abc", "spotify:track:song")),
            Reply::Removed
        ));
        assert_eq!(
            web.writes,
            [(
                "DELETE".into(),
                format!("{API}/playlists/abc/items"),
                r#"{"items":[{"uri":"spotify:track:song"}]}"#.into()
            )]
        );
        web.responses.push_back((403, "Forbidden".into()));
        assert!(web
            .handle(&remove("other", "spotify:track:song"), &cancel)
            .is_err());
        assert_eq!(web.writes.len(), 2);
    }
    #[test]
    fn missing_last_playlist_saves_to_liked() {
        let mut web = Web {
            user_id: "me".into(),
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        web.responses
            .extend([(404, String::new()), (204, String::new())]);
        let track = crate::SaveTrack {
            playlist: Some("gone".into()),
            uri: "spotify:track:abc".into(),
        };
        assert!(matches!(
            run(&mut web, Command::Save(track)),
            Reply::Added(None)
        ));
        assert_eq!(
            web.writes,
            [(
                "PUT".into(),
                format!("{API}/me/library?uris=spotify%3Atrack%3Aabc"),
                String::new()
            )]
        );
    }
    #[test]
    fn no_playlist_saves_to_liked_and_rejects_non_tracks() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        web.responses.push_back((200, String::new()));
        let mut track = crate::SaveTrack {
            uri: "spotify:episode:abc".into(),
            playlist: None,
        };
        assert!(web.save_track(&track).is_err());
        track.uri = "spotify:track:abc".into();
        assert!(matches!(web.save_track(&track), Ok(Reply::Added(None))));
        assert_eq!(web.writes.len(), 1);
    }

    #[test]
    fn renew_only_for_missing_permissions() {
        let mut web = Web::default();
        web.responses.push_back((
            200,
            r#"{"access_token":"test","scope":"user-library-read","expires_in":3600}"#.into(),
        ));
        web.exchange("test").unwrap();
        web.writes.clear();
        let mut track = crate::SaveTrack {
            uri: "spotify:track:song".into(),
            playlist: None,
        };
        assert!(matches!(
            run(&mut web, Command::Save(track.clone())),
            Reply::NeedPermission
        ));
        track.playlist = Some("list".into());
        web.user_id = "me".into();
        web.responses.push_back((
            200,
            r#"{"id":"list","owner":{"id":"me"},"public":false}"#.into(),
        ));
        assert!(matches!(
            run(&mut web, Command::Save(track.clone())),
            Reply::NeedPermission
        ));
        assert!(web.writes.is_empty());
        track.playlist = None;
        web.granted = Some("user-library-modify".into());
        web.responses.push_back((
            403,
            r#"{"error":{"message":"Insufficient client scope"}}"#.into(),
        ));
        assert!(matches!(
            run(&mut web, Command::Save(track.clone())),
            Reply::NeedPermission
        ));
        web.responses
            .push_back((403, r#"{"error":{"message":"Forbidden"}}"#.into()));
        assert!(web
            .handle(&Command::Save(track), &AtomicBool::new(false))
            .is_err());
    }

    #[test]
    fn renewal_checks_account_and_keeps_history() {
        let _cleanup = Cleanup;
        let mut web = Web {
            session: fixture(),
            user_id: "me".into(),
            ..Default::default()
        };
        web.session.recent.push("last".into());
        let candidate = |id: &str| {
            let mut c = Web {
                expires: Some(Instant::now() + Duration::from_secs(600)),
                ..Default::default()
            };
            c.responses.push_back((200, format!(r#"{{"id":"{id}"}}"#)));
            c.session.refresh = "new".into();
            c
        };
        assert!(web
            .accept_renewal(candidate("other"), &AtomicBool::new(false))
            .is_err());
        assert!(web
            .accept_renewal(candidate("me"), &AtomicBool::new(true))
            .is_err());
        assert_eq!(web.session.refresh, fixture().refresh);
        web.accept_renewal(candidate("me"), &AtomicBool::new(false))
            .unwrap();
        let saved = vault::read(Session::decode).unwrap().unwrap();
        assert_eq!(saved.refresh, "new");
        assert_eq!(saved.recent, ["last"]);
    }

    #[test]
    fn unregistered_user_can_retry_without_logout() {
        let mut web = Web {
            session: fixture(),
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        web.responses.extend([
            (403,"Check settings on https://developer.spotify.com/dashboard, the user may not be registered.".into()),
            (200,r#"{"id":"friend","display_name":"Çağrı 🎵"}"#.into()),
            (403,"Forbidden".into()),
            (200,r#"{"items":[{"id":"abc","name":"Mix"}],"next":null}"#.into())
        ]);
        assert!(matches!(
            run(&mut web, Command::Restore),
            Reply::AccessDenied { registration: true }
        ));
        assert_eq!(web.session.refresh, fixture().refresh);
        assert!(matches!(
            run(&mut web, Command::Restore),
            Reply::Connected(..)
        ));
        assert!(matches!(
            run(&mut web, Command::Browse(View::Lists, 0)),
            Reply::AccessDenied {
                registration: false
            }
        ));
        assert!(
            matches!(run(&mut web,Command::Browse(View::Lists,0)),Reply::Page(p) if p.items.len()==1)
        );
    }

    fn fixture() -> Session {
        Session {
            id: "b".repeat(32),
            refresh: "fixture-refresh".into(),
            name: "Çağrı 🎵".into(),
            recent: Vec::new(),
        }
    }
    fn run(web: &mut Web, cmd: Command) -> Reply {
        web.handle(&cmd, &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn selected_playlist_context_and_actions() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        web.responses.push_back((200, "OK".into()));
        web.responses.extend((0..2).map(|_| (204, String::new())));
        run(
            &mut web,
            Command::PlayInList("abc".into(), "spotify:track:xyz".into()),
        );
        assert_eq!(web.writes.len(), 1);
        assert!(web.writes[0].1.ends_with("/me/player/play"));
        assert_eq!(
            web.writes[0].2,
            r#"{"context_uri":"spotify:playlist:abc","offset":{"uri":"spotify:track:xyz"}}"#
        );
        run(
            &mut web,
            Command::AddTo(
                "spotify:track:xyz".into(),
                Item {
                    uri: "target".into(),
                    ..Default::default()
                },
            ),
        );
        assert!(web.writes[1].1.ends_with("/playlists/target/items"));
        run(&mut web, Command::DeleteList("abc".into()));
        assert_eq!(web.writes[2].0, "DELETE");
        assert!(web.writes[2]
            .1
            .ends_with("library?uris=spotify%3Aplaylist%3Aabc"));
    }
    #[test]
    fn create_edit_cover_and_permissions() {
        let mut web = Web {
            expires: Some(Instant::now() + Duration::from_secs(600)),
            ..Default::default()
        };
        let mut d = crate::PlaylistDraft {
            title: "Kıyı \"23\"".into(),
            description: "Gece\nYolu".into(),
            cover: Some(Arc::from([255, 216, 255])),
            id: None,
        };
        web.granted = Some("playlist-modify-public playlist-modify-private".into());
        assert!(matches!(
            run(&mut web, Command::WritePlaylist(d.clone())),
            Reply::NeedPermission
        ));
        assert!(web.writes.is_empty());
        web.granted = None;
        web.responses.push_back((201, r#"{"id":"new1"}"#.into()));
        web.responses.push_back((403, String::new()));
        assert!(
            matches!(run(&mut web,Command::WritePlaylist(d.clone())),Reply::PlaylistWritten(i,false) if i.uri=="new1")
        );
        let body = Json::Parse(&web.writes[0].2.clone().into()).unwrap();
        assert_eq!(string(&body, "name"), d.title);
        assert_eq!(string(&body, "description"), d.description);
        assert!(!body.GetNamedBoolean(&"public".into()).unwrap());
        assert_eq!(web.writes[0].0, "POST");
        assert!(web.writes[0].1.ends_with("/me/playlists"));
        assert!(web.writes[1].1.ends_with("/playlists/new1/images"));
        assert_eq!(web.writes[1].2, "/9j/");
        d.id = Some("new1".into());
        web.responses
            .extend([(200, String::new()), (202, String::new())]);
        assert!(matches!(
            run(&mut web, Command::WritePlaylist(d)),
            Reply::PlaylistWritten(_, true)
        ));
        assert_eq!(web.writes[2].0, "PUT");
        assert!(!web.writes[2].2.contains("public"));
        web.responses.push_back((
            200,
            r#"{"id":"new1","name":"Yeni","description":"Örnek"}"#.into(),
        ));
        assert!(
            matches!(run(&mut web,Command::ReadPlaylist("new1".into())),Reply::PlaylistRead(d,_) if d.description=="Örnek" && d.title=="Yeni")
        );
    }
    #[test]
    fn session_record_validates_fields() {
        let session = fixture();
        let decoded = Session::decode(&session.encode()).unwrap();
        assert_eq!(decoded.name, session.name);
        assert_eq!(decoded.refresh, session.refresh);
        assert_eq!(decoded.id, session.id);
        for data in [
            "bad\ntoken\nname".to_string(),
            format!("{}\n\nuser", session.id),
            format!("{}\ntoken\nx\ny", session.id),
        ] {
            assert!(Session::decode(data.as_bytes()).is_none());
        }
    }

    #[test]
    fn history_import_keeps_old_entries_and_fetches_art() {
        let _cleanup = Cleanup;
        let mut web = Web {
            session: fixture(),
            can_read_recent: true,
            expires: Some(Instant::now() + Duration::from_secs(120)),
            ..Default::default()
        };
        web.session.recent = vec!["old".into()];
        web.responses.push_back((
            200,
            r#"{"items":[{"context":{"uri":"spotify:playlist:new"}}]}"#.into(),
        ));
        web.responses.push_back((
            200,
            r#"{"id":"new","name":"Yeni","images":[{"url":"https://i.scdn.co/image/new"}]}"#.into(),
        ));
        assert!(
            matches!(run(&mut web,Command::Recent),Reply::Recent(ids,_,Some(last)) if ids==["new","old"] && last=="new")
        );
        assert!(
            matches!(run(&mut web,Command::PlaylistInfo("new".into())),Reply::PlaylistInfo(Some(list)) if list.title=="Yeni" && list.art.ends_with("/new"))
        );
        assert_eq!(
            vault::read(Session::decode).unwrap().unwrap().recent,
            ["new", "old"]
        );
    }
    #[test]
    fn playlist_history_survives_restart_and_clears_on_logout() {
        let _cleanup = Cleanup;
        let mut web = Web {
            session: fixture(),
            ..Default::default()
        };
        for i in 0..10 {
            run(&mut web, Command::Remember(i.to_string()));
        }
        run(&mut web, Command::Remember("5".into()));
        let stored = vault::read(Session::decode).unwrap().unwrap();
        assert_eq!(stored.recent, ["5", "9", "8", "7", "6", "4", "3", "2"]);
        run(&mut web, Command::Logout);
        assert!(vault::read(Session::decode).unwrap().is_none());
    }
    #[test]
    fn remember_restart_rotate_and_logout() {
        let _cleanup = Cleanup;
        let mut first = Web::default();
        assert!(matches!(
            run(&mut first, Command::Restore),
            Reply::NoAccount
        ));
        first.session.id = fixture().id;
        first.responses.push_back((
            200,
            r#"{"access_token":"temporary","refresh_token":"fixture-refresh","expires_in":3600}"#
                .into(),
        ));
        first
            .responses
            .push_back((200, r#"{"display_name":"Çağrı 🎵","images":[{"width":64,"url":"https://i.scdn.co/image/small"},{"width":300,"url":"https://i.scdn.co/image/profile"}]}"#.into()));
        first.exchange("test").unwrap();
        assert!(
            matches!(first.connected(),Reply::Connected(n,_,_,photo) if n==fixture().name && photo=="https://i.scdn.co/image/profile")
        );
        assert!(first.saved);
        drop(first);
        let stored = vault::read(Session::decode).unwrap().unwrap();
        assert_eq!(stored.encode(), fixture().encode());
        let mut next = Web::default();
        next.responses
            .push_back((200, r#"{"access_token":"new","expires_in":3600}"#.into()));
        next.responses.push_back((503, String::new()));
        assert!(
            matches!(run(&mut next,Command::Restore),Reply::Connected(n,..) if n==fixture().name)
        );
        assert_eq!(next.session.refresh, fixture().refresh);
        next.expires = None;
        next.responses.push_back((
            200,
            r#"{"access_token":"third","refresh_token":"rotated","expires_in":3600}"#.into(),
        ));
        next.ensure_access().unwrap();
        assert_eq!(
            vault::read(Session::decode).unwrap().unwrap().refresh,
            "rotated"
        );
        assert!(matches!(
            run(&mut next, Command::Logout),
            Reply::Disconnected
        ));
        assert!(matches!(
            run(&mut Web::default(), Command::Restore),
            Reply::NoAccount
        ));
    }

    #[test]
    fn refresh_once_when_spotify_rejects_access_token() {
        let mut web = Web {
            session: fixture(),
            expires: Some(Instant::now() + Duration::from_secs(500)),
            ..Default::default()
        };
        web.responses.extend([
            (401, String::new()),
            (200, r#"{"access_token":"valid","expires_in":3600}"#.into()),
            (204, String::new()),
        ]);
        assert!(web.api("GET", "/me/player", None).unwrap().is_none());
        assert_eq!(web.access, "valid");
        assert!(web.responses.is_empty());
    }

    #[test]
    fn preserve_offline_and_remove_revoked_account() {
        let _cleanup = Cleanup;
        vault::save(fixture().encode()).unwrap();
        let mut web = Web::default();
        web.responses.push_back((503, String::new()));
        assert!(matches!(run(&mut web, Command::Restore), Reply::Offline(_)));
        assert!(vault::read(Session::decode).unwrap().is_some());
        web.responses
            .push_back((400, r#"{"error":"invalid_grant"}"#.into()));
        assert!(matches!(run(&mut web,Command::Restore),Reply::Expired(id) if id==fixture().id));
        assert!(matches!(
            run(&mut Web::default(), Command::Restore),
            Reply::NoAccount
        ));
    }
}
