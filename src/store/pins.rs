use crate::{domain::short::Command, win::bitmap::Pixels};
use std::{collections::HashSet, fs, io, path::PathBuf};

fn dir() -> PathBuf {
    super::root().join("pins")
}

fn file(c: &Command) -> PathBuf {
    dir().join(format!("{}.px", c.key()))
}

pub(super) fn ours(name: &str) -> bool {
    name.strip_suffix(".px").is_some_and(|k| k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn encode(p: &Pixels) -> Vec<u8> {
    [p.w, p.h].iter().map(|v| v.to_le_bytes()).chain(p.px.iter().map(|v| v.to_le_bytes())).flatten().collect()
}

fn decode(b: &[u8]) -> Option<Pixels> {
    let word = |i: usize| Some(u32::from_le_bytes(b.get(i * 4..i * 4 + 4)?.try_into().ok()?));
    let (w, h) = (word(0)? as i32, word(1)? as i32);
    let fits = (1..=256).contains(&w) && (1..=256).contains(&h) && b.len() == 8 + (w * h) as usize * 4;
    fits.then(|| Pixels { w, h, px: (2..2 + (w * h) as usize).filter_map(word).collect() })
}

pub fn keep_icon(c: &Command, p: &Pixels) -> io::Result<()> {
    fs::create_dir_all(dir())?;
    fs::write(file(c), encode(p))
}

pub fn icon(c: &Command) -> Option<Pixels> {
    decode(&fs::read(file(c)).ok()?)
}

pub fn prune(pins: &[Command]) {
    let keep: HashSet<PathBuf> = pins.iter().map(file).collect();
    for p in fs::read_dir(dir()).into_iter().flatten().flatten().map(|e| e.path()) {
        if ours(&super::name(&p)) && !keep.contains(&p) {
            let _ = fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_icon_files_are_deleted() {
        let c = Command::new("open", &["Open".into()]).unwrap();
        assert!(ours(&crate::store::name(&file(&c))));
        assert!(!["photo.px", "0123456789abcdeg.px", "0123456789abcdef.png"].iter().any(|n| ours(n)));
    }

    #[test]
    fn a_kept_icon_reads_back_and_damage_is_refused() {
        let p = Pixels { w: 2, h: 3, px: vec![0xFF00_0001, 2, 3, 4, 5, 0x8040_2010] };
        let b = encode(&p);
        assert_eq!(b.len(), 8 + 6 * 4);
        assert_eq!(decode(&b), Some(p));
        assert_eq!(decode(&b[..b.len() - 1]), None);
        assert_eq!(decode(&[0; 7]), None);
        assert_eq!(decode(&encode(&Pixels { w: 0, h: 3, px: vec![] })), None);
        assert_eq!(decode(&encode(&Pixels { w: 300, h: 1, px: vec![0; 300] })), None);
    }
}
