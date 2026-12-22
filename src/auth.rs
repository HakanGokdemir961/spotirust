//! Authorization Code + PKCE. The browser handles passwords. Only the refresh session is persisted.
use crate::{fail, open, Result};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows::{
    core::HSTRING,
    Foundation::{Uri, WwwFormUrlDecoder},
    Security::Cryptography::{
        BinaryStringEncoding, Core::HashAlgorithmProvider, CryptographicBuffer as Crypto,
    },
    Storage::Streams::IBuffer,
};

pub const REDIRECT: &str = "http://127.0.0.1:43821/callback";
const SCOPE:&str="ugc-image-upload user-library-read playlist-read-private playlist-read-collaborative user-read-playback-state user-modify-playback-state user-read-recently-played user-library-modify playlist-modify-public playlist-modify-private";

pub fn encode(s: &str) -> Result<String> {
    Ok(Uri::EscapeComponent(&HSTRING::from(s))?.to_string())
}
fn base64url(data: IBuffer) -> Result<String> {
    Ok(Crypto::EncodeToBase64String(&data)?
        .to_string()
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_"))
}
fn challenge(verifier: &str) -> Result<String> {
    let hash = HashAlgorithmProvider::OpenAlgorithm(&"SHA256".into())?;
    let bytes = Crypto::ConvertStringToBinary(&verifier.into(), BinaryStringEncoding::Utf8)?;
    base64url(hash.HashData(&bytes)?)
}
pub fn valid_client(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

// Ignore unrelated loopback requests (including favicons and invalid state).
fn callback(line: &str, state: &str) -> Option<Result<String>> {
    let query = line
        .strip_prefix("GET /callback?")?
        .split_once(" HTTP/1.")?
        .0;
    let args = WwwFormUrlDecoder::CreateWwwFormUrlDecoder(&query.into()).ok()?;
    let get = |k: &str| {
        args.GetFirstValueByName(&k.into())
            .ok()
            .map(|v| v.to_string())
    };
    if get("state").as_deref() != Some(state) {
        return None;
    }
    Some(match get("code") {
        Some(code) if !code.is_empty() && get("error").is_none() => Ok(code),
        _ => Err(fail("Spotify izni verilmedi.")),
    })
}
fn receive(mut stream: TcpStream, state: &str) -> Option<Result<String>> {
    stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .ok()?;
    let mut reader = BufReader::new((&stream).take(16384));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let result = callback(&line, state);
    let (status, message) = match &result {
        Some(Ok(_)) => (
            "200 OK",
            "Yanıt alındı. Bu sekmeyi kapatıp Spotirust'a dönebilirsin.",
        ),
        Some(Err(_)) => (
            "403 Forbidden",
            "İzin verilmedi. Bu sekmeyi kapatabilirsin.",
        ),
        None => ("400 Bad Request", "Geçersiz istek."),
    };
    let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{message}");
    result
}

fn open_login(url: &str) -> Result<()> {
    for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(dir) = std::env::var_os(root) {
            let chrome =
                std::path::PathBuf::from(dir).join(r"Google\Chrome\Application\chrome.exe");
            if chrome.is_absolute()
                && chrome.is_file()
                && std::process::Command::new(chrome).arg(url).spawn().is_ok()
            {
                return Ok(());
            }
        }
    }
    open(url)
}

pub fn authorize(id: &str, cancel: &AtomicBool, prompt: bool) -> Result<String> {
    if !valid_client(id) {
        return Err(fail("32 karakterli Spotify Client ID gir."));
    }
    let listener = TcpListener::bind(("127.0.0.1", 43821))
        .map_err(|_| fail("43821 numaralı port kullanımda."))?;
    listener
        .set_nonblocking(true)
        .map_err(|_| fail("Yerel bağlantı açılamadı."))?;
    let verifier = base64url(Crypto::GenerateRandom(64)?)?;
    let state = base64url(Crypto::GenerateRandom(32)?)?;
    let redirect = encode(REDIRECT)?;
    open_login(&format!("https://accounts.spotify.com/authorize?client_id={id}&response_type=code&show_dialog={prompt}&redirect_uri={redirect}&scope={}&state={state}&code_challenge_method=S256&code_challenge={}",encode(SCOPE)?,challenge(&verifier)?))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(150) && !cancel.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(result) = receive(stream, &state) {
                    let code = encode(&result?)?;
                    return Ok(format!("grant_type=authorization_code&client_id={id}&redirect_uri={redirect}&code_verifier={verifier}&code={code}"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100))
            }
            _ => return Err(fail("Yerel bağlantı kesildi.")),
        }
    }
    Err(fail("Giriş iptal edildi veya süresi doldu."))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
    #[test]
    fn exact_path_and_state() {
        for line in [
            "GET /callback?state=no&code=1 HTTP/1.1",
            "GET /other?state=x&code=2 HTTP/1.1",
            "GET /callback?code=3 HTTP/1.1",
            "POST /callback?state=x HTTP/1.1",
        ] {
            assert!(callback(line, "x").is_none());
        }
        assert!(
            callback("GET /callback?state=x&error=access_denied HTTP/1.1", "x")
                .unwrap()
                .is_err()
        );
        assert_eq!(
            callback("GET /callback?state=x&code=a%2Bb HTTP/1.1", "x")
                .unwrap()
                .unwrap(),
            "a+b"
        );
    }
    #[test]
    fn client_id_and_encoding() {
        assert!(valid_client(&"a".repeat(32)));
        assert!(!valid_client(&"&".repeat(32)));
        assert_eq!(encode("ç &+").unwrap().to_uppercase(), "%C3%A7%20%26%2B");
    }
}
