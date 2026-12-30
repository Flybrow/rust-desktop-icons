pub fn utf16(b: &[u8]) -> impl Iterator<Item = u16> {
    b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c))
}

pub fn utf16z(b: &[u8]) -> Option<String> {
    let w: Vec<u16> = utf16(b).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&w).trim().to_string()).filter(|s| !s.is_empty())
}

pub fn decoded(file: &[u8]) -> String {
    match file {
        [0xFF, 0xFE, wide @ ..] => String::from_utf16_lossy(&utf16(wide).collect::<Vec<_>>()),
        [0xEF, 0xBB, 0xBF, text @ ..] | text => String::from_utf8_lossy(text).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_text_file_is_read_whatever_saved_it() {
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain("é=1".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(
            (decoded(&wide), decoded("é=1".as_bytes()), decoded("\u{feff}é=1".as_bytes())),
            ("é=1".into(), "é=1".into(), "é=1".into())
        );
        assert_eq!((decoded(b""), decoded(&[0xFF, 0xFE, 65])), (String::new(), String::new()));
    }

    #[test]
    fn a_registry_text_ends_at_its_first_nul() {
        let name: Vec<u8> = "Travail\0x".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!((utf16z(&name).as_deref(), utf16z(&[0, 0]), utf16z(&[32, 0])), (Some("Travail"), None, None));
    }
}
