use super::*;

const SALT: &str = "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ";
const RFC7616: &str = r#"realm="http-auth@example.org", qop="auth, auth-int", nonce="7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v", opaque="FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS""#;

fn auth(user: &str, pass: &str, offers: &[&str]) -> (Auth, bool) {
    let mut a = Auth::new(Some((user.into(), pass.into())));
    let again = a.learn(offers.iter().copied());
    (a, again)
}

fn part<'a>(field: &'a str, name: &str) -> &'a str {
    let from = field.find(&format!("{name}=")).unwrap() + name.len() + 1;
    field[from..].split([',', '\r']).next().unwrap().trim_matches('"')
}

#[test]
fn the_example_of_rfc_2617_gives_its_answer() {
    let offer = r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#;
    let (mut a, again) = auth("Mufasa", "Circle Of Life", &[offer]);
    assert!(again);
    let f = a.signed("GET", "/dir/index.html", "0a4f113b");
    assert_eq!(part(&f, "response"), "6629fae49393a05397450978507c4ef1");
    assert_eq!((part(&f, "nc"), part(&f, "qop"), part(&f, "opaque")), ("00000001", "auth", "5ccc069c403ebaf9f0171e9517f40e41"));
    assert!(f.starts_with("Authorization: Digest username=\"Mufasa\", ") && f.ends_with("\r\n"));
    assert_eq!(part(&a.signed("GET", "/dir/index.html", "0a4f113b"), "nc"), "00000002", "each request counts");
}

#[test]
fn the_examples_of_rfc_7616_give_their_answers() {
    for (name, response) in
        [("MD5", "8ca523f5e9506fed4657c9700eebdbec"), ("SHA-256", "753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1")]
    {
        let (mut a, _) = auth("Mufasa", "Circle of Life", &[&format!("Digest {RFC7616}, algorithm={name}")]);
        let f = a.signed("GET", "/dir/index.html", SALT);
        assert_eq!((part(&f, "response"), part(&f, "algorithm")), (response, name));
    }
}

#[test]
fn a_camera_without_qop_gets_the_old_answer() {
    let (mut a, _) = auth("admin", "12345", &[r#"Digest realm="IP Camera(12345)", nonce="a1b2", stale="FALSE""#]);
    let f = a.field("DESCRIBE", "rtsp://192.168.1.64:554/Streaming/Channels/101");
    let secret = digest(false, b"admin:IP Camera(12345):12345");
    let asked = digest(false, b"DESCRIBE:rtsp://192.168.1.64:554/Streaming/Channels/101");
    assert_eq!(part(&f, "response"), digest(false, format!("{secret}:a1b2:{asked}").as_bytes()));
    assert!(!f.contains("qop") && !f.contains("cnonce") && !f.contains("algorithm"));
}

#[test]
fn digest_comes_before_basic_and_the_order_of_the_camera_is_kept() {
    let basic = r#"Basic realm="cam""#;
    let (mut a, _) =
        auth("u", "p", &[basic, r#"Digest realm="r", nonce="n", algorithm="SHA-256""#, r#"Digest realm="r", nonce="n", algorithm="MD5""#]);
    assert_eq!(part(&a.field("GET", "/"), "algorithm"), "SHA-256");
    let (mut a, _) =
        auth("u", "p", &[r#"Digest realm="r", nonce="n", algorithm=SHA-512-256, Basic realm="cam", Digest realm="r,2", nonce="m""#]);
    assert_eq!(part(&a.field("GET", "/"), "nonce"), "m", "an unknown algorithm is passed over, even when all are on one line");
    let (mut a, _) = auth("Aladdin", "open sesame", &[basic]);
    assert_eq!(a.field("GET", "/"), "Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n");
    assert!(!auth("u", "p", &["Bearer", r#"Digest realm="r", nonce="n", qop="auth-int""#]).1, "nothing we know");
}

#[test]
fn a_refused_login_is_not_tried_again_but_an_old_nonce_is() {
    let first = r#"Digest realm="r", nonce="1""#;
    let (mut a, _) = auth("u", "p", &[first]);
    a.field("DESCRIBE", "x");
    assert!(!a.learn([r#"Digest realm="r", nonce="2""#].into_iter()), "a new nonce does not make a wrong password right");
    let (mut a, _) = auth("u", "p", &[first]);
    a.field("DESCRIBE", "x");
    assert!(a.learn([r#"Digest realm="r", nonce="2", stale=TRUE"#].into_iter()));
    assert_eq!(part(&a.field("DESCRIBE", "x"), "nonce"), "2");
    a.accepted();
    a.field("GET_PARAMETER", "x");
    let next = r#"Digest realm="r", nonce="3""#;
    assert!(a.learn([next].into_iter()), "a login that worked before only needs the new nonce");
    a.field("GET_PARAMETER", "x");
    assert!(!a.learn([next].into_iter()), "once");
}

#[test]
fn without_a_login_nothing_is_sent() {
    let mut a = Auth::new(None);
    assert!(!a.learn([r#"Basic realm="cam""#].into_iter()));
    assert_eq!(a.field("GET", "/"), "");
    let (mut a, _) = auth("o\"k", "p", &[r#"Digest realm="r", nonce="1""#]);
    assert!(!auth("u", "p", &[]).1);
    assert!(a.field("GET", "/").contains(r#"username="o\"k""#));
}

#[test]
fn a_session_algorithm_mixes_in_both_nonces() {
    let (mut a, _) = auth("u", "p", &[r#"Digest realm="r", nonce="n", algorithm=MD5-sess, qop=auth"#]);
    let f = a.signed("GET", "/", "salt");
    let secret = digest(false, format!("{}:n:salt", digest(false, b"u:r:p")).as_bytes());
    assert_eq!(part(&f, "response"), digest(false, format!("{secret}:n:00000001:salt:auth:{}", digest(false, b"GET:/")).as_bytes()));
}
