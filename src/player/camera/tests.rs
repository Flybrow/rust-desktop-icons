use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    time::Instant,
};

#[derive(Default)]
pub struct Seen {
    pub units: Vec<Vec<u8>>,
    pub pictures: Vec<(Vec<u8>, Instant)>,
    pub enough: usize,
    pub slow: Duration,
    pub voice: Option<Audio>,
    pub sounds: usize,
}

impl Seen {
    fn more(&self) -> Res<()> {
        if self.units.len() + self.pictures.len() == self.enough { Err(Stop::Gone) } else { Ok(()) }
    }
}

impl Sink for Seen {
    fn start(&mut self, _: Option<&Track>) -> Res<()> {
        Ok(())
    }
    fn video(&mut self, unit: &[u8]) -> Res<bool> {
        self.units.push(unit.to_vec());
        std::thread::sleep(self.slow);
        self.more().map(|_| true)
    }
    fn jpeg(&mut self, bytes: Vec<u8>) -> Res<()> {
        self.pictures.push((bytes, Instant::now()));
        std::thread::sleep(self.slow);
        self.more()
    }
    fn voice(&mut self, audio: Audio) {
        self.voice = Some(audio);
    }
    fn audio(&mut self, _: &[u8]) {
        self.sounds += 1;
    }
    fn idle(&mut self) -> Res<()> {
        Ok(())
    }
}

pub fn door(scheme: &str) -> (TcpListener, Url) {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("{scheme}://127.0.0.1:{}/live", door.local_addr().unwrap().port())).unwrap();
    (door, url)
}

pub fn hear(lines: &mut BufReader<TcpStream>) -> String {
    let mut all = String::new();
    while !all.ends_with("\r\n\r\n") && lines.read_line(&mut all).is_ok_and(|n| n > 0) {}
    all
}

pub struct Peer {
    pub out: TcpStream,
    pub lines: BufReader<TcpStream>,
    pub asked: Vec<String>,
    pub seq: u16,
}

impl Peer {
    pub fn meet(door: &TcpListener) -> Peer {
        let out = door.accept().unwrap().0;
        Peer { lines: BufReader::new(out.try_clone().unwrap()), out, asked: vec![], seq: 0 }
    }

    pub fn hear(&mut self) -> String {
        self.asked.push(hear(&mut self.lines));
        self.asked[self.asked.len() - 1].clone()
    }

    pub fn say(&mut self, text: &str) {
        self.out.write_all(text.as_bytes()).unwrap();
    }

    pub fn answer(&mut self, first: &str, fields: &str, body: &str) -> String {
        let r = self.hear();
        let count = r.lines().find(|l| l.starts_with("CSeq")).unwrap_or_default().to_string();
        self.say(&format!("RTSP/1.0 {first}\r\n{count}\r\n{fields}Content-Length: {}\r\n\r\n{body}", body.len()));
        r
    }

    pub fn until_play(&mut self, sdp: &str) {
        self.answer("200 OK", "Public: OPTIONS, DESCRIBE, SETUP, PLAY\r\n", "");
        self.answer("200 OK", "", sdp);
        self.answer("200 OK", "Session: 77\r\nTransport: RTP/AVP/TCP;unicast;interleaved=0-1\r\n", "");
    }

    pub fn packet(&mut self, channel: u8, stamp: u32, body: &[u8]) {
        let p = [&[0x80, 0xe0][..], &self.seq.to_be_bytes(), &stamp.to_be_bytes(), &[0; 4], body].concat();
        self.seq += 1;
        self.out.write_all(&[&[b'$', channel][..], &(p.len() as u16).to_be_bytes(), &p].concat()).unwrap();
    }
}
