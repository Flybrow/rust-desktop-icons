use super::{
    Res, Stop,
    link::{Event, Link},
    url::Url,
};
use std::{
    io::{self, ErrorKind::*, Read, Write},
    net::{Shutdown, TcpStream, ToSocketAddrs},
    os::windows::io::AsRawSocket,
    time::{Duration, Instant},
};
use windows::Win32::Networking::WinSock::*;

const ROOM: usize = 128 << 10;
const CONNECT: Duration = Duration::from_secs(5);
const GOODBYE: Duration = Duration::from_millis(150);

pub struct Line<'a> {
    tcp: TcpStream,
    ready: Event,
    link: &'a Link,
    buf: Box<[u8]>,
    from: usize,
    to: usize,
    pub at: Instant,
    dry: Instant,
}

pub fn late() -> Stop {
    io::Error::from_raw_os_error(WSAETIMEDOUT.0).into()
}

fn closed() -> Stop {
    io::Error::from_raw_os_error(WSAECONNRESET.0).into()
}

impl<'a> Line<'a> {
    pub fn open(url: &Url, link: &'a Link) -> Res<Line<'a>> {
        let mut last = io::Error::from_raw_os_error(WSAHOST_NOT_FOUND.0);
        for a in (url.host.as_str(), url.port).to_socket_addrs()?.take(4) {
            link.check()?;
            match TcpStream::connect_timeout(&a, CONNECT) {
                Ok(tcp) => return Line::over(tcp, link),
                Err(e) if e.kind() == TimedOut => return Err(late()),
                Err(e) => last = e,
            }
        }
        Err(last.into())
    }

    pub fn over(tcp: TcpStream, link: &'a Link) -> Res<Line<'a>> {
        tcp.set_nodelay(true)?;
        let ready = Event::new()?;
        let (socket, often, mut size) = (SOCKET(tcp.as_raw_socket() as usize), 1u32, 0);
        unsafe {
            WSAIoctl(socket, SIO_TCP_SET_ACK_FREQUENCY, Some(&often as *const u32 as _), 4, None, 0, &mut size, None, None);
            if WSAEventSelect(socket, Some(WSAEVENT(ready.raw().0 as isize)), (FD_READ | FD_CLOSE) as i32) != 0 {
                return Err(io::Error::last_os_error().into());
            }
        }
        Ok(Line { tcp, ready, link, buf: vec![0; ROOM].into(), from: 0, to: 0, at: Instant::now(), dry: Instant::now() })
    }

    pub fn have(&self) -> &[u8] {
        &self.buf[self.from..self.to]
    }

    pub fn skip(&mut self, n: usize) {
        self.from = (self.from + n).min(self.to);
    }

    pub fn behind(&self, by: Duration) -> bool {
        self.dry.elapsed() > by
    }

    pub fn more(&mut self, until: Instant) -> Res<bool> {
        if self.from > 0 && (self.from == self.to || self.buf.len() - self.to < ROOM / 2) {
            self.buf.copy_within(self.from..self.to, 0);
            (self.from, self.to) = (0, self.to - self.from);
        }
        if self.to == self.buf.len() {
            return Err(Stop::Lost("too long an answer".into()));
        }
        loop {
            self.link.check()?;
            match self.tcp.read(&mut self.buf[self.to..]) {
                Ok(0) => return Err(closed()),
                Ok(n) => {
                    self.to += n;
                    self.at = Instant::now();
                    return Ok(true);
                }
                Err(e) if e.kind() == WouldBlock && Instant::now() >= until => return Ok(false),
                Err(e) if e.kind() == WouldBlock => {
                    self.link.wait(Some(&self.ready), Some(until));
                    self.dry = Instant::now();
                }
                Err(e) if e.kind() == Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
    }

    pub fn send(&mut self, text: &str) -> Res<()> {
        Ok(self.tcp.write_all(text.as_bytes())?)
    }

    pub fn close(mut self, last: &str) {
        let until = Instant::now() + GOODBYE;
        if self.send(last).is_err() || self.tcp.shutdown(Shutdown::Write).is_err() {
            return;
        }
        while let left = until.saturating_duration_since(Instant::now())
            && !left.is_zero()
        {
            match self.tcp.read(&mut self.buf) {
                Ok(0) => return,
                Err(e) if e.kind() == WouldBlock => self.ready.wait(left),
                Err(_) => return,
                _ => {}
            }
        }
    }
}
