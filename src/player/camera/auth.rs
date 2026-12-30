use crate::domain::codes::{base64, hex};
use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hasher},
};
use windows::Win32::Security::Cryptography::*;

#[derive(Default)]
pub struct Auth {
    login: Option<(String, String)>,
    offer: Option<Offer>,
    used: bool,
    good: bool,
    count: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct Offer {
    scheme: String,
    fields: Vec<(String, String)>,
}

impl Offer {
    fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn is(&self, scheme: &str) -> bool {
        self.scheme.eq_ignore_ascii_case(scheme)
    }

    fn algorithm(&self) -> (&str, bool) {
        let a = self.get("algorithm").unwrap_or("MD5");
        let cut = a.len().saturating_sub(5);
        match a.get(cut..) {
            Some(s) if s.eq_ignore_ascii_case("-sess") => (&a[..cut], true),
            _ => (a, false),
        }
    }

    fn known(&self) -> bool {
        let a = self.algorithm().0;
        let whole = self.get("qop").is_some_and(|q| !q.split(',').any(|q| q.trim().eq_ignore_ascii_case("auth")));
        self.is("Digest") && (a.eq_ignore_ascii_case("MD5") || a.eq_ignore_ascii_case("SHA-256")) && !whole
    }
}

impl Auth {
    pub fn new(login: Option<(String, String)>) -> Auth {
        Auth { login, ..Default::default() }
    }

    pub fn learn<'a>(&mut self, fields: impl Iterator<Item = &'a str>) -> bool {
        let offers: Vec<Offer> = fields.flat_map(offers).collect();
        let Some(best) = offers.iter().find(|o| o.known()).or_else(|| offers.iter().find(|o| o.is("Basic"))) else { return false };
        let stale = best.get("stale").is_some_and(|s| s.eq_ignore_ascii_case("true"));
        let again = self.login.is_some() && (!self.used || self.good || stale);
        (self.offer, self.used, self.good, self.count) = (again.then(|| best.clone()), false, false, 0);
        again
    }

    pub fn renew(&mut self) {
        self.good = self.offer.is_some();
    }

    pub fn accepted(&mut self) {
        self.good = self.used;
    }

    pub fn field(&mut self, method: &str, uri: &str) -> String {
        let salt = RandomState::new().build_hasher().finish();
        self.signed(method, uri, &format!("{salt:016x}"))
    }

    fn signed(&mut self, method: &str, uri: &str, salt: &str) -> String {
        let (Some((user, pass)), Some(o)) = (&self.login, &self.offer) else { return String::new() };
        self.used = true;
        if o.is("Basic") {
            return format!("Authorization: Basic {}\r\n", base64(format!("{user}:{pass}").as_bytes()));
        }
        self.count += 1;
        let (algorithm, session) = o.algorithm();
        let hash = |s: String| digest(algorithm.eq_ignore_ascii_case("SHA-256"), s.as_bytes());
        let (realm, nonce, count) = (o.get("realm").unwrap_or_default(), o.get("nonce").unwrap_or_default(), format!("{:08x}", self.count));
        let secret = hash(format!("{user}:{realm}:{pass}"));
        let secret = if session { hash(format!("{secret}:{nonce}:{salt}")) } else { secret };
        let asked = hash(format!("{method}:{uri}"));
        let qop = o.get("qop").is_some();
        let answer = if qop { format!("{secret}:{nonce}:{count}:{salt}:auth:{asked}") } else { format!("{secret}:{nonce}:{asked}") };
        let name = user.replace('\\', "\\\\").replace('"', "\\\"");
        let mut out = format!(
            "Authorization: Digest username=\"{name}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", response=\"{}\"",
            hash(answer)
        );
        if let Some(a) = o.get("algorithm") {
            out += &format!(", algorithm={a}");
        }
        if let Some(q) = o.get("opaque") {
            out += &format!(", opaque=\"{q}\"");
        }
        if qop {
            out += &format!(", qop=auth, nc={count}");
        }
        if qop || session {
            out += &format!(", cnonce=\"{salt}\"");
        }
        out + "\r\n"
    }
}

fn digest(sha: bool, bytes: &[u8]) -> String {
    let (kind, mut out) = if sha { (BCRYPT_SHA256_ALG_HANDLE, vec![0; 32]) } else { (BCRYPT_MD5_ALG_HANDLE, vec![0; 16]) };
    let _ = unsafe { BCryptHash(kind, None, bytes, &mut out) };
    hex(&out)
}

fn offers(text: &str) -> Vec<Offer> {
    let (mut out, mut quoted, mut from) = (Vec::<Offer>::new(), false, 0);
    let mut parts = vec![];
    for (i, c) in text.char_indices() {
        match c {
            '"' if !text[..i].ends_with('\\') => quoted = !quoted,
            ',' if !quoted => {
                parts.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    for p in parts.into_iter().map(str::trim).filter(|p| !p.is_empty()) {
        let key = p.split('=').next().unwrap_or_default().trim_end();
        let field = match key.split_once(' ') {
            Some((scheme, _)) => {
                out.push(Offer { scheme: scheme.into(), fields: vec![] });
                p[scheme.len()..].trim_start()
            }
            None if !p.contains('=') => {
                out.push(Offer { scheme: p.into(), fields: vec![] });
                continue;
            }
            None => p,
        };
        if let (Some(o), Some((k, v))) = (out.last_mut(), field.split_once('=')) {
            let v = v.trim();
            let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
            o.fields.push((k.trim().into(), v.into()));
        }
    }
    out
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
