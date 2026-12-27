//! Spotify Soloist JSON commands and read-only projection of its playback state.
use crate::{fail, Command, Item, Player, Repeat, Result};
use std::{
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    core::HSTRING,
    Data::Json::JsonObject as Json,
    Foundation::{TypedEventHandler, Uri},
    Networking::Sockets::{
        MessageWebSocket, MessageWebSocketMessageReceivedEventArgs, SocketMessageType,
    },
    Storage::Streams::DataWriter,
};

pub struct Socket {
    inner: MessageWebSocket,
    pub events: mpsc::Receiver<HSTRING>,
}
impl Socket {
    pub fn connect(endpoint: &str) -> Result<Self> {
        let inner = MessageWebSocket::new()?;
        inner.Control()?.SetMessageType(SocketMessageType::Utf8)?;
        inner.Control()?.SetMaxMessageSize(2 * 1024 * 1024)?;
        let (tx, events) = mpsc::sync_channel(64);
        let receiver = TypedEventHandler::<
            MessageWebSocket,
            MessageWebSocketMessageReceivedEventArgs,
        >::new(move |_, args| {
            let reader = args.ok()?.GetDataReader()?;
            let line = reader.ReadString(reader.UnconsumedBufferLength()?)?;
            let _ = tx.try_send(line);
            Ok(())
        });
        inner.MessageReceived(&receiver)?;
        inner
            .ConnectAsync(&Uri::CreateUri(&endpoint.into())?)?
            .join()?;
        Ok(Self { inner, events })
    }
    pub fn send(&self, body: &str) -> Result<()> {
        let stream = DataWriter::CreateDataWriter(&self.inner.OutputStream()?)?;
        stream.WriteString(&body.into())?;
        stream.StoreAsync()?.join()?;
        stream.DetachStream()?;
        Ok(())
    }
}
impl Drop for Socket {
    fn drop(&mut self) {
        let _ = self.inner.Close();
    }
}

pub const AUTH: &str = r#"{"type":"command","command":"get_auth_state"}"#;
pub const STATE: &str = r#"{"type":"command","command":"get_state"}"#;
pub const ACTIVATE: &str = r#"{"type":"command","command":"activate"}"#;

pub fn playable(input: &str) -> Option<String> {
    let input = input.trim();
    let (kind, id) = if let Some(rest) = input.strip_prefix("spotify:") {
        rest.split_once(':')?
    } else {
        let path = input
            .strip_prefix("https://open.spotify.com/")?
            .split(['?', '#'])
            .next()?
            .trim_end_matches('/');
        let path = if path.starts_with("intl-") {
            path.split_once('/')?.1
        } else {
            path
        };
        path.split_once('/')?
    };
    if !matches!(kind, "album" | "track" | "episode" | "playlist")
        || id.len() != 22
        || !id.bytes().all(|v| v.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(format!("spotify:{kind}:{id}"))
}
pub fn repeat_commands(mode: Repeat) -> [String; 2] {
    let (clear, set) = if mode == Repeat::Track {
        ("context", "track")
    } else {
        ("track", "context")
    };
    [(clear, false), (set, mode != Repeat::Off)].map(|(kind, enabled)| {
        format!(r#"{{"type":"command","command":"set_repeat_{kind}","enabled":{enabled}}}"#)
    })
}
pub fn command(cmd: &Command, playing: bool) -> Result<String> {
    let (name, fields) = match cmd {
        Command::Queue => ("get_queue", r#","limit":20"#.to_owned()),
        Command::Enqueue(uri)
            if uri
                .strip_prefix("spotify:track:")
                .is_some_and(crate::api::valid_id) =>
        {
            ("add_to_queue", format!(r#","uri":"{uri}""#))
        }
        Command::Toggle => (if playing { "pause" } else { "play" }, String::new()),
        Command::Pause => ("pause", String::new()),
        Command::ResumeAt(_) => ("play", String::new()),
        Command::Previous => ("skip_prev", String::new()),
        Command::Next => ("skip_next", String::new()),
        Command::Shuffle(on) => ("set_shuffle", format!(r#","enabled":{on}"#)),
        Command::Seek(ms) => ("seek", format!(r#","position_ms":{ms}"#)),
        Command::Volume(v) => ("set_volume", format!(r#","volume":{}"#, (*v).min(100))),
        Command::Play(input) => {
            let uri =
                playable(input).ok_or_else(|| fail("Bu Spotify bağlantısı desteklenmiyor."))?;
            ("play", format!(r#","uri":"{uri}""#))
        }
        _ => return Err(fail("Desteklenmeyen oynatma komutu.")),
    };
    Ok(format!(
        r#"{{"type":"command","command":"{name}"{fields}}}"#
    ))
}

fn nested(o: &Json, path: &str) -> Option<Json> {
    path.split('.')
        .try_fold(o.clone(), |obj, key| obj.GetNamedObject(&key.into()).ok())
}
fn text(o: &Json, key: &str) -> String {
    o.GetNamedString(&key.into())
        .unwrap_or_default()
        .to_string()
}
fn name(entity: &Json) -> Option<String> {
    Some(text(&nested(entity, "decorations.identity")?, "name"))
}
fn song(json: &Json) -> Option<Player> {
    let entity = nested(json, "item")?;
    let uri = text(&entity, "uri");
    let title = name(&entity)?;
    if title.is_empty() {
        return None;
    }
    let details = nested(&entity, "decorations")?;
    let artists = details
        .GetNamedArray(&"creators".into())
        .ok()
        .map(|rows| {
            (0..rows.Size().unwrap_or(0))
                .filter_map(|n| {
                    let artist = nested(&rows.GetObjectAt(n).ok()?, "entity")?;
                    let id = text(&artist, "uri")
                        .strip_prefix("spotify:artist:")
                        .unwrap_or_default()
                        .to_owned();
                    Some((id, name(&artist)?))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let artist = artists
        .iter()
        .map(|(_, n)| n.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let parent = nested(&details, "parent.entity");
    let album = parent.as_ref().and_then(name).unwrap_or_default();
    let album_id = parent
        .as_ref()
        .map(|a| {
            text(a, "uri")
                .strip_prefix("spotify:album:")
                .unwrap_or_default()
                .to_owned()
        })
        .unwrap_or_default();
    let art = nested(&details, "visual_identity")
        .and_then(|vis| vis.GetNamedArray(&"cover".into()).ok())
        .and_then(|rows| {
            (0..rows.Size().ok()?)
                .filter_map(|i| rows.GetObjectAt(i).ok())
                .filter(|img| text(img, "url").starts_with("https://i.scdn.co/image/"))
                .enumerate()
                .max_by_key(|(i, img)| {
                    (
                        img.GetNamedNumber(&"width".into()).unwrap_or(0.) as u32,
                        std::cmp::Reverse(*i),
                    )
                })
                .map(|(_, img)| img)
        })
        .map(|img| text(&img, "url"))
        .unwrap_or_default();
    let duration = nested(&details, "playback")
        .and_then(|p| p.GetNamedNumber(&"duration_ms".into()).ok())
        .unwrap_or(0.) as u32;
    let playing = text(json, "status") == "playing";
    let position = nested(json, "position")
        .map(|p| {
            let anchor = p.GetNamedNumber(&"position_ms".into()).unwrap_or(0.);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as f64;
            let stamp = p.GetNamedNumber(&"timestamp_ms".into()).unwrap_or(now);
            let speed = if playing {
                p.GetNamedNumber(&"speed".into()).unwrap_or(1.)
            } else {
                0.
            };
            (anchor
                + if stamp > 0. {
                    (now - stamp).max(0.) * speed
                } else {
                    0.
                }) as u32
        })
        .unwrap_or(0)
        .min(duration);
    let volume = json
        .GetNamedNumber(&"volume".into())
        .ok()
        .map(|v| v.clamp(0., 100.) as u32);
    let options = nested(json, "options");
    Some(Player {
        context: nested(json, "context")
            .map(|o| text(&o, "uri"))
            .filter(|uri| !uri.is_empty())
            .or_else(|| nested(json, "context.entity").map(|o| text(&o, "uri")))
            .unwrap_or_default(),
        context_name: nested(json, "context")
            .and_then(|o| name(&o))
            .unwrap_or_default(),
        shuffle: options
            .as_ref()
            .and_then(|o| o.GetNamedBoolean(&"shuffle".into()).ok())
            .unwrap_or(false),
        repeat: options
            .map(|o| Repeat::parse(&text(&o, "repeat")))
            .unwrap_or_default(),
        item: Item {
            title,
            artist,
            album,
            art,
            uri,
            duration,
            artists,
            album_id,
            unavailable: false,
        },
        position,
        playing,
        volume,
        device: "Spotirust".into(),
        cover: None,
    })
}

pub enum Update {
    Queued,
    QueueRejected,
    QueueUnavailable,
    /// Upcoming songs, how many come before Spotify's own picks and which
    /// of them were added to the queue one by one.
    Queue(Vec<Item>, usize, Vec<String>),
    Auth(bool, bool),
    Playback(Option<Box<Player>>, bool),
    Changed,
    Rejected,
    Ignore,
}
/// A result can arrive for a command that Soloist did not carry out.
fn refused(data: &Json) -> bool {
    ["success", "ok"]
        .iter()
        .any(|k| data.GetNamedBoolean(&(*k).into()) == Ok(false))
        || !text(data, "error").is_empty()
        || data.GetNamedObject(&"error".into()).is_ok()
        || matches!(
            text(data, "status").as_str(),
            "error" | "failed" | "rejected"
        )
}
pub fn parse(line: &HSTRING) -> Result<Update> {
    let data = Json::Parse(line)?;
    let active = || data.GetNamedBoolean(&"is_active".into()).unwrap_or(false);
    Ok(match text(&data, "type").as_str() {
        kind @ ("command_result" | "error")
            if matches!(
                text(&data, "command").as_str(),
                "add_to_queue" | "get_queue"
            ) =>
        {
            let failed = kind == "error" || refused(&data);
            match (text(&data, "command") == "add_to_queue", failed) {
                (true, false) => Update::Queued,
                (true, true) => Update::QueueRejected,
                (false, true) => Update::QueueUnavailable,
                (false, false) => Update::Ignore,
            }
        }
        "queue_changed" => {
            let upcoming = data.GetNamedArray(&"upcoming".into())?;
            let mut items = Vec::new();
            let mut own = None;
            let mut queued = Vec::new();
            for i in 0..upcoming.Size()? {
                if let Ok(row) = upcoming.GetObjectAt(i) {
                    if let Some(player) = song(&row) {
                        if text(&row, "source") == "autoplay" {
                            own.get_or_insert(items.len());
                        }
                        if text(&row, "source") == "queue" {
                            queued.push(player.item.uri.clone());
                        }
                        items.push(player.item);
                    }
                }
            }
            let own = own.unwrap_or(items.len());
            Update::Queue(items, own, queued)
        }
        "auth_state" => Update::Auth(data.GetNamedBoolean(&"logged_in".into())?, active()),
        "playback_state" => Update::Playback(song(&data).map(Box::new), active()),
        "track_changed" | "playback_changed" | "volume_changed" | "device_changed"
        | "position_sync" => Update::Changed,
        "error" => Update::Rejected,
        _ => Update::Ignore,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_shared_links_without_tracking_parameters() {
        let id = "0123456789abcdefghijAB";
        for k in ["playlist", "album", "track", "episode"] {
            let expected = format!("spotify:{k}:{id}");
            assert_eq!(
                playable(&format!(
                    "https://open.spotify.com/intl-tr/{k}/{id}?si=test"
                )),
                Some(expected.clone())
            );
            assert_eq!(playable(&expected), Some(expected.clone()));
            assert!(playable(&format!("https://other.example/{k}/{id}")).is_none());
        }
        assert!(playable("spotify:track:bad\"").is_none());
        assert!(playable("spotify:album:short").is_none());
    }
    #[test]
    fn command_shape_and_bounds() {
        for (cmd, key, val) in [
            (Command::Volume(130), "volume", 100.),
            (Command::Seek(7000), "position_ms", 7000.),
        ] {
            let json = Json::Parse(&command(&cmd, false).unwrap().into()).unwrap();
            assert_eq!(json.GetNamedNumber(&key.into()).unwrap(), val);
        }
        assert!(command(&Command::Toggle, true)
            .unwrap()
            .contains("\"pause\""));
        assert!(command(&Command::Play("bad".into()), false).is_err());
    }
    #[test]
    fn soloist_queue_commands_and_upcoming_items() {
        assert!(command(&Command::Enqueue("spotify:album:abc".into()), false).is_err());
        let cmd = command(&Command::Enqueue("spotify:track:abc".into()), true).unwrap();
        assert_eq!(
            cmd,
            r#"{"type":"command","command":"add_to_queue","uri":"spotify:track:abc"}"#
        );
        assert_eq!(
            command(&Command::Queue, false).unwrap(),
            r#"{"type":"command","command":"get_queue","limit":20}"#
        );
        let msg = r#"{"type":"queue_changed","previous":[{}],"upcoming":[
            {"source":"queue","item":{"uri":"spotify:track:a","decorations":{"identity":{"name":"Ada"}}}},
            {"source":"autoplay","item":{"uri":"spotify:track:b","decorations":{"identity":{"name":"Deniz"}}}}
        ]}"#;
        let Update::Queue(items, 1, queued) = parse(&msg.into()).unwrap() else {
            panic!()
        };
        assert_eq!(queued, ["spotify:track:a"]);
        assert_eq!(items[0].title, "Ada");
        assert_eq!(items[1].title, "Deniz");
        let result = |extra: &str| {
            parse(&format!(r#"{{"type":"command_result","command":"add_to_queue"{extra}}}"#).into())
                .unwrap()
        };
        assert!(matches!(result(""), Update::Queued));
        assert!(matches!(result(r#","success":true"#), Update::Queued));
        for extra in [
            r#","success":false"#,
            r#","error":"no active playback""#,
            r#","error":{"code":1}"#,
            r#","status":"failed""#,
        ] {
            assert!(matches!(result(extra), Update::QueueRejected), "{extra}");
        }
        assert!(matches!(
            parse(&r#"{"type":"error","command":"get_queue"}"#.into()),
            Ok(Update::QueueUnavailable)
        ));
    }
    #[test]
    fn playback_modes() {
        assert_eq!(Repeat::Off.next(), Repeat::Context);
        assert_eq!(Repeat::Context.next(), Repeat::Track);
        assert_eq!(Repeat::Track.next(), Repeat::Off);
        assert_eq!(
            command(&Command::Shuffle(true), true).unwrap(),
            r#"{"type":"command","command":"set_shuffle","enabled":true}"#
        );
        for (mode, first, second, enabled) in [
            (Repeat::Off, "set_repeat_track", "set_repeat_context", false),
            (
                Repeat::Track,
                "set_repeat_context",
                "set_repeat_track",
                true,
            ),
            (
                Repeat::Context,
                "set_repeat_track",
                "set_repeat_context",
                true,
            ),
        ] {
            let [a, b] = repeat_commands(mode).map(|s| Json::Parse(&s.into()).unwrap());
            assert_eq!(text(&a, "command"), first);
            assert!(!a.GetNamedBoolean(&"enabled".into()).unwrap());
            assert_eq!(text(&b, "command"), second);
            assert_eq!(b.GetNamedBoolean(&"enabled".into()).unwrap(), enabled);
        }
    }
    #[test]
    fn projects_nested_metadata() {
        let data = r#"{"type":"playback_state","is_active":true,"status":"paused","item":{"uri":"spotify:track:0123456789abcdefghijAB","decorations":{"identity":{"name":"Kıyı"},"creators":[{"entity":{"decorations":{"identity":{"name":"A"}}}}],"parent":{"entity":{"decorations":{"identity":{"name":"Ada"}}}},"playback":{"duration_ms":200000}}},"position":{"position_ms":12345},"volume":45}"#;
        let data = data.replace(
            r#""volume":45"#,
            r#""volume":45,"options":{"shuffle":true,"repeat":"track"}"#,
        );
        let Update::Playback(Some(p), true) = parse(&data.as_str().into()).unwrap() else {
            panic!()
        };
        assert!(p.shuffle);
        assert_eq!(p.repeat, Repeat::Track);
        assert_eq!(p.item.title, "Kıyı");
        assert_eq!(p.item.artist, "A");
        assert_eq!(p.item.album, "Ada");
        let with_ids = data
            .replace(
                r#""creators":[{"entity":{"decorations""#,
                r#""creators":[{"entity":{"uri":"spotify:artist:abc","decorations""#,
            )
            .replace(
                r#""parent":{"entity":{"decorations""#,
                r#""parent":{"entity":{"uri":"spotify:album:rec","decorations""#,
            );
        let Update::Playback(Some(linked), true) = parse(&with_ids.into()).unwrap() else {
            panic!()
        };
        assert_eq!(linked.item.album_id, "rec");
        assert_eq!(linked.item.artists[0].0, "abc");
        assert_eq!(p.position, 12345);
        assert_eq!(p.volume, Some(45));
        assert!(!p.playing);
    }
    // Minimal local RFC 6455 test peer. It only accepts the two short frames below.
    fn serve_fixture(listener: std::net::TcpListener) {
        use std::io::{BufRead, BufReader, Read, Write};
        use windows::Security::Cryptography::{
            Core::HashAlgorithmProvider, CryptographicBuffer as Crypto,
        };
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let headers = BufReader::new(&stream)
            .lines()
            .map(|l| l.unwrap())
            .take_while(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let key = headers
            .iter()
            .find_map(|s| {
                let (name, value) = s.split_once(':')?;
                name.eq_ignore_ascii_case("Sec-WebSocket-Key")
                    .then(|| value.trim())
            })
            .unwrap();
        let nonce = format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
        let bytes = Crypto::CreateFromByteArray(nonce.as_bytes()).unwrap();
        let digest = HashAlgorithmProvider::OpenAlgorithm(&"SHA1".into())
            .unwrap()
            .HashData(&bytes)
            .unwrap();
        let accept = Crypto::EncodeToBase64String(&digest).unwrap();
        write!(stream,"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n").unwrap();
        fn reply(s: &mut std::net::TcpStream, json: &str) {
            let size = json.len();
            if size < 126 {
                s.write_all(&[129, size as u8]).unwrap()
            } else {
                s.write_all(&[129, 126, (size >> 8) as u8, size as u8])
                    .unwrap()
            }
            s.write_all(json.as_bytes()).unwrap()
        }
        reply(
            &mut stream,
            r#"{"type":"auth_state","logged_in":true,"is_active":false}"#,
        );
        for expected in [ACTIVATE, STATE] {
            let mut header = [0u8; 6];
            stream.read_exact(&mut header).unwrap();
            assert_eq!(header[0], 129);
            assert_eq!(header[1], 128 + expected.len() as u8);
            let mut data = vec![0u8; expected.len()];
            stream.read_exact(&mut data).unwrap();
            for (i, b) in data.iter_mut().enumerate() {
                *b ^= header[2 + i % 4]
            }
            assert_eq!(data, expected.as_bytes());
            reply(
                &mut stream,
                r#"{"type":"playback_state","is_active":true,"status":"playing","volume":43,"item":{"decorations":{"identity":{"name":"Kıyı"}}}}"#,
            )
        }
        let mut closing = [0u8; 2];
        let _ = stream.read(&mut closing);
    }
    #[test]
    fn socket_loopback() {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || serve_fixture(listener));
        let init = unsafe { crate::RoInitialize(crate::RO_INIT_MULTITHREADED) }.is_ok();
        {
            let socket = Socket::connect(&format!("ws://127.0.0.1:{port}/")).unwrap();
            let recv = || {
                parse(
                    &socket
                        .events
                        .recv_timeout(std::time::Duration::from_secs(4))
                        .unwrap(),
                )
                .unwrap()
            };
            assert!(matches!(recv(), Update::Auth(true, false)));
            for message in [ACTIVATE, STATE] {
                socket.send(message).unwrap();
                let Update::Playback(Some(p), true) = recv() else {
                    panic!()
                };
                assert_eq!(p.item.title, "Kıyı");
                assert!(p.playing)
            }
        }
        server.join().unwrap();
        if init {
            unsafe { crate::RoUninitialize() }
        }
    }
    #[test]
    fn pairing_and_idle_events() {
        assert!(matches!(
            parse(&r#"{"type":"auth_state","logged_in":false}"#.into()).unwrap(),
            Update::Auth(false, false)
        ));
        assert!(matches!(
            parse(&r#"{"type":"playback_state","status":"idle","item":{}}"#.into()).unwrap(),
            Update::Playback(None, false)
        ));
        assert!(matches!(
            parse(&r#"{"type":"position_sync"}"#.into()).unwrap(),
            Update::Changed
        ));
    }
}
