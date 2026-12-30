use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const REFUSED: &str = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"cam\"\r\nContent-Length: 0\r\n\r\n";
const STREAM: &str = "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=frame\r\n\r\n";

pub struct Camera {
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

fn serve(mut c: TcpStream, shots: &[Vec<u8>], login: Option<&str>, stop: &AtomicBool) -> std::io::Result<()> {
    c.set_nonblocking(false)?;
    let heads: Vec<String> = BufReader::new(c.try_clone()?).lines().map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
    let known = |code: &str| heads.iter().any(|l| l.to_ascii_lowercase().starts_with("authorization:") && l.ends_with(code));
    if login.is_some_and(|code| !known(code)) {
        return c.write_all(REFUSED.as_bytes());
    }
    c.write_all(STREAM.as_bytes())?;
    for shot in shots.iter().cycle() {
        if stop.load(Relaxed) {
            break;
        }
        write!(c, "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", shot.len())?;
        c.write_all(shot)?;
        c.write_all(b"\r\n")?;
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

impl Camera {
    pub fn start(port: u16, shots: Vec<Vec<u8>>, login: Option<&'static str>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (off, shots) = (stop.clone(), Arc::new(shots));
        let server = thread::spawn(move || {
            let Ok(l) = TcpListener::bind(("127.0.0.1", port)) else { return };
            let _ = l.set_nonblocking(true);
            while !off.load(Relaxed) {
                if let Ok((c, _)) = l.accept() {
                    let (shots, off) = (shots.clone(), off.clone());
                    thread::spawn(move || _ = serve(c, &shots, login, &off));
                }
                thread::sleep(Duration::from_millis(20));
            }
        });
        Self { stop, server: Some(server) }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        let _ = self.server.take().map(|s| s.join());
    }
}
