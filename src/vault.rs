//! The Windows user's DPAPI key protects the Web API session. Never write plaintext.
use crate::{fail, Result};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};

#[cfg(not(test))]
fn path() -> Result<PathBuf> {
    let dir = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| fail("Yerel profil bulunamadı."))?,
    );
    if !dir.is_absolute() {
        return Err(fail("Yerel profil yolu geçersiz."));
    }
    Ok(dir.join("Spotirust").join("spotify-session.bin"))
}
#[cfg(test)]
fn path() -> Result<PathBuf> {
    Ok(std::env::temp_dir().join(format!(
        "spotirust-test-{}-{:?}.bin",
        std::process::id(),
        std::thread::current().id()
    )))
}

// Only the public OAuth application identifier survives account logout.
pub fn configured_client() -> String {
    std::env::var("SPOTIFY_CLIENT_ID")
        .ok()
        .filter(|id| crate::auth::valid_client(id))
        .or_else(|| {
            let file = path().ok()?.with_extension("client");
            fs::read_to_string(file)
                .ok()
                .filter(|id| crate::auth::valid_client(id))
        })
        .or_else(|| {
            option_env!("SPOTIRUST_CLIENT_ID")
                .filter(|id| crate::auth::valid_client(id))
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

pub fn remember_client(id: &str) {
    if let Ok(file) = path() {
        let file = file.with_extension("client");
        if crate::auth::valid_client(id) && fs::read_to_string(&file).as_deref().ok() != Some(id) {
            let _ = fs::write(file, id);
        }
    }
}

fn transform(data: &mut [u8], protect: bool) -> Result<Vec<u8>> {
    if data.is_empty() || data.len() > 65536 {
        return Err(fail("Oturum verisi geçersiz."));
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // No LOCAL_MACHINE flag. Only the current user's profile can unprotect the blob.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err(fail(
                "Windows oturumu açamadı veya koruyamadı. Hesabını tekrar bağla.",
            ));
        }
        let bytes = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let result = bytes.to_vec();
        bytes.fill(0);
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

pub fn read<T>(decode: impl FnOnce(&[u8]) -> Option<T>) -> Result<Option<T>> {
    let mut data = match fs::read(path()?) {
        Ok(d) => d,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(fail("Kayıtlı oturum okunamadı.")),
    };
    let mut plain = transform(&mut data, false)?;
    let result = decode(&plain);
    plain.fill(0);
    result
        .map(Some)
        .ok_or_else(|| fail("Oturum kaydı bozuk. Hesabını yeniden bağla."))
}
pub fn save(mut data: Vec<u8>) -> Result<()> {
    let encrypted = transform(&mut data, true);
    data.fill(0);
    let encrypted = encrypted?;
    let file = path()?;
    let err = |_| fail("Spotify oturumu kaydedilemedi.");
    fs::create_dir_all(file.parent().unwrap()).map_err(err)?;
    let staging = file.with_extension(format!("{}.tmp", std::process::id()));
    let mut tmp = fs::File::create_new(&staging).map_err(err)?;
    let result = tmp.write_all(&encrypted).and_then(|_| tmp.sync_all());
    drop(tmp);
    if result.and_then(|_| fs::rename(&staging, &file)).is_err() {
        let _ = fs::remove_file(staging);
        return Err(fail("Oturum kaydı güncellenemedi."));
    }
    Ok(())
}
pub fn forget() -> Result<()> {
    match fs::remove_file(path()?) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(fail("Kayıt silinemedi. Dosya izinlerini kontrol et.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_file_detects_tampering() {
        let marker = b"test-credential-never-plaintext";
        save(marker.to_vec()).unwrap();
        let mut bytes = fs::read(path().unwrap()).unwrap();
        assert!(!bytes.windows(marker.len()).any(|w| w == marker));
        assert_eq!(transform(&mut bytes, false).unwrap(), marker);
        let i = bytes.len() / 2;
        bytes[i] ^= 1;
        assert!(transform(&mut bytes, false).is_err());
        forget().unwrap();
        forget().unwrap();
    }
}
