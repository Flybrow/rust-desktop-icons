const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let v = (0..3).fold(0, |v, i| v << 8 | *c.get(i).unwrap_or(&0) as u32);
        out.extend((0..4).map(|i| if i > c.len() { '=' } else { DIGITS[(v >> (18 - 6 * i) & 63) as usize] as char }));
    }
    out
}

pub fn unbase64(text: &str) -> Vec<u8> {
    let (mut out, mut v, mut bits) = (vec![], 0u32, 0);
    for d in text.bytes().map_while(|b| DIGITS.iter().position(|d| *d == b)) {
        (v, bits) = (v << 6 | d as u32, bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((v >> bits) as u8);
        }
    }
    out
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Vec<u8> {
    text.as_bytes().as_chunks().0.iter().map_while(|[a, b]| byte(*a, *b)).collect()
}

fn byte(a: u8, b: u8) -> Option<u8> {
    let digit = |c: u8| (c as char).to_digit(16);
    Some((digit(a)? << 4 | digit(b)?) as u8)
}

pub fn unescape(text: &str) -> String {
    let (b, mut out, mut i) = (text.as_bytes(), vec![], 0);
    while i < b.len() {
        let coded = (b[i] == b'%' && i + 2 < b.len()).then(|| byte(b[i + 1], b[i + 2])).flatten();
        out.push(coded.unwrap_or(b[i]));
        i += if coded.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| text.into())
}

fn percent(text: &str, plain: impl Fn(u8) -> bool) -> String {
    text.bytes().map(|b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn escape(address: &str) -> String {
    percent(address, |b| (0x21..0x7f).contains(&b) && !b"\"<>".contains(&b))
}

pub fn escape_part(text: &str) -> String {
    percent(text, |b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_goes_both_ways() {
        for (plain, coded) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")]
        {
            assert_eq!(base64(plain.as_bytes()), coded);
            assert_eq!(unbase64(coded), plain.as_bytes());
        }
        assert_eq!(unbase64("Zm9v*rest"), b"foo", "a wrong character ends the text");
    }

    #[test]
    fn hexadecimal_goes_both_ways() {
        assert_eq!(hex(&[0x11, 0x90, 0xff]), "1190ff");
        assert_eq!(unhex("1190FF"), [0x11, 0x90, 0xff]);
        assert_eq!(unhex("11zz90"), [0x11]);
        assert_eq!(unhex("119"), [0x11], "half a byte at the end is left out");
    }

    #[test]
    fn percent_codes_are_read_and_broken_ones_kept() {
        assert_eq!(unescape("p%40ss%3Aword"), "p@ss:word");
        assert_eq!(unescape("100%"), "100%");
        assert_eq!(unescape("%zz%4"), "%zz%4");
        assert_eq!(unescape("%ff"), "%ff", "not a text: kept as it was written");
        assert_eq!(unescape("%é%20"), "%é ");
        assert_eq!(unescape("b%+1"), "b%+1", "a sign is not a digit");
    }

    #[test]
    fn an_address_never_carries_spaces_or_line_breaks() {
        assert_eq!(escape("/a b\r\nX: é"), "/a%20b%0D%0AX:%20%C3%A9");
        assert_eq!(escape("/cam/realmonitor?channel=1&subtype=0"), "/cam/realmonitor?channel=1&subtype=0");
        assert_eq!(escape_part("a-b/c@d:é"), "a-b%2Fc%40d%3A%C3%A9");
    }
}
