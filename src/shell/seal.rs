use crate::domain::{
    codes::{hex, unhex},
    media::link::Login,
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    },
    core::Result,
};

const SALT: &[u8] = b"Rust Desktop Icons camera";

fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }
}

fn turned(
    bytes: &[u8],
    f: impl FnOnce(&CRYPT_INTEGER_BLOB, &CRYPT_INTEGER_BLOB, &mut CRYPT_INTEGER_BLOB) -> Result<()>,
) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    f(&blob(bytes), &blob(SALT), &mut out).ok()?;
    let done = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe { LocalFree(Some(HLOCAL(out.pbData as _))) };
    Some(done)
}

pub fn sealed((user, pass): &Login) -> String {
    let text = format!("{user}\n{pass}");
    let kept = turned(text.as_bytes(), |i, s, o| unsafe { CryptProtectData(i, None, Some(s), None, None, CRYPTPROTECT_UI_FORBIDDEN, o) });
    hex(&kept.unwrap_or_default())
}

pub fn opened(kept: &str) -> Option<Login> {
    let bytes = Some(unhex(kept)).filter(|b| !b.is_empty())?;
    let text = turned(&bytes, |i, s, o| unsafe { CryptUnprotectData(i, None, Some(s), None, None, CRYPTPROTECT_UI_FORBIDDEN, o) })?;
    let text = String::from_utf8(text).ok()?;
    text.split_once('\n').map(|(u, p)| (u.into(), p.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_login_is_never_kept_in_clear() {
        let login = ("admin".to_string(), "p@ss:é".to_string());
        let kept = sealed(&login);
        assert!(kept.len() > 100 && kept.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(opened(&kept), Some(login));
        for bad in ["", "zz", "a", "é", "00", &kept[..kept.len() - 2]] {
            assert_eq!(opened(bad), None, "{bad}");
        }
    }
}
