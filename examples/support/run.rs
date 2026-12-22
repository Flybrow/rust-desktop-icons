use super::{chord, click, clip, point, poll, rect, scale, wait, windows, work};
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf, process::Child, thread, time::Duration};
use windows::Win32::{
    Foundation::{HWND, RECT},
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::SetForegroundWindow},
};

fn alone() -> bool {
    env::var_os("E2E_SHEET").is_some()
}

pub type Fails = Vec<String>;
pub const CELL: i32 = 104;

pub fn sleep(ms: u64) {
    thread::sleep(Duration::from_millis(ms));
}

pub fn check(f: &mut Fails, ok: bool, what: &str) {
    super::verdict(ok, what, f);
}

pub struct Run {
    pub root: PathBuf,
    pub data: PathBuf,
    pub dumps: PathBuf,
    pub env: Vec<(String, String)>,
    pub child: Option<Child>,
}

impl Run {
    pub fn new(tag: &str, cfg: Value, files: &[(&str, &str)], env: &[(&str, &str)]) -> Run {
        let root = std::env::temp_dir().join(format!("rdi-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (data, dumps) = (root.join("RustDesktopIcons"), root.join("dumps"));
        fs::create_dir_all(&dumps).unwrap();
        for (path, text) in files {
            let p = data.join("fences").join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        fs::create_dir_all(&data).unwrap();
        let mut all = json!({"lang": "en", "auto_update": false, "auto_sort": false, "keep_on_desktop": false, "cloud_asked": true,
            "version": env!("CARGO_PKG_VERSION"), "peek_key": null, "search_key": null});
        all.as_object_mut().unwrap().extend(cfg.as_object().unwrap().clone());
        fs::write(data.join("config.json"), serde_json::to_vec_pretty(&all).unwrap()).unwrap();
        let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Run { root, data, dumps, env, child: None }
    }

    pub fn start(&mut self) -> u32 {
        let dumps = self.dumps.to_string_lossy().into_owned();
        let mut env: Vec<(&str, &str)> = self.env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        env.push(("RDI_DUMP", &dumps));
        if alone() {
            env.push(("RDI_TOP", "1"));
        }
        let child = super::app(&self.root, &env, &[]);
        let pid = child.id();
        self.child = Some(child);
        wait(10, || !super::fences(pid).is_empty());
        sleep(1500);
        pid
    }

    pub fn pid(&self) -> u32 {
        self.child.as_ref().map_or(0, |c| c.id())
    }

    pub fn cfg(&self, id: u64) -> Value {
        super::fence_cfg(&self.data, id)
    }

    pub fn hwnd(&self, id: u64) -> HWND {
        let f = self.cfg(id);
        let (x, y) = (f["x"].as_i64().unwrap_or(0) as i32, f["y"].as_i64().unwrap_or(0) as i32);
        let near = |h: &HWND| {
            let r = rect(*h);
            (r.left - x).abs() < scale(30) && (r.top - y).abs() < scale(50)
        };
        poll(3, || windows(self.pid(), "RustDesktopIcons.Fence").into_iter().find(near)).unwrap_or_default()
    }

    pub fn quit(&mut self) {
        if let Some(mut c) = self.child.take() {
            super::quit(&mut c);
            if env::var_os("RDI_PERF").is_some() {
                super::perf::log(&self.data);
            }
        }
    }

    pub fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    pub fn ran(&self, name: &str) -> bool {
        self.root.join(format!("{name}.ran")).exists()
    }

    pub fn script(&self, path: &str, name: &str) {
        let p = self.data.join("fences").join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, format!("@echo x> \"{}\"\r\n", self.root.join(format!("{name}.ran")).display())).unwrap();
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.kill();
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub fn fence(id: u64, (x, y): (i32, i32), (w, h): (i32, i32), tabs: Value, extra: Value) -> Value {
    let a = work();
    let mut f = json!({"id": id, "x": a.left + scale(x), "y": a.top + scale(y), "w": scale(w), "h": scale(h), "auto_height": false,
        "custom": ["AutoHeight"], "tabs": tabs});
    f.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    f
}

pub fn cell(h: HWND, i: i32, top: i32) -> (i32, i32) {
    let r = rect(h);
    let cols = ((r.right - r.left - scale(14)) / scale(CELL)).max(1);
    (r.left + scale(56) + (i % cols) * scale(CELL), r.top + top + scale(40) + (i / cols) * scale(CELL))
}

pub fn icon(h: HWND, i: i32) -> (i32, i32) {
    cell(h, i, scale(super::bar_h()))
}

pub fn away() {
    let w = work();
    point((w.right - scale(12), w.bottom - scale(12)));
    sleep(700);
}

pub fn focus(h: HWND) {
    let _ = unsafe { SetForegroundWindow(h) };
    sleep(300);
}

pub fn shown(h: HWND) -> Vec<String> {
    let r = rect(h);
    click((r.right - scale(18), r.bottom - scale(18)));
    sleep(300);
    clip::clear();
    chord(&[VK_CONTROL, VK_A]);
    chord(&[VK_CONTROL, VK_C]);
    sleep(300);
    clip::names()
}

pub fn keyed(label: &str) -> bool {
    chord(&[VK_SHIFT, VK_F10]);
    if !super::menu::open() {
        return false;
    }
    let on = || super::menu::lit().iter().any(|(_, t)| t.starts_with(label));
    let found = (0..40).any(|_| {
        chord(&[VK_DOWN]);
        on()
    });
    match found {
        true => chord(&[VK_RETURN]),
        false => super::menu::close(),
    }
    sleep(500);
    found
}

pub fn height(r: RECT) -> i32 {
    r.bottom - r.top
}

pub type Scene = (&'static str, fn(&mut Fails));

pub fn scenes(suite: &str, all: &[Scene]) {
    super::aware();
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let only: Vec<String> = env::args().skip_while(|a| a != "--only").nth(1).map_or(vec![], |s| s.split(',').map(String::from).collect());
    let mut fails = vec![];
    if alone() {
        super::sheet();
        sleep(500);
    }
    for (name, scene) in all.iter().filter(|s| only.is_empty() || only.iter().any(|o| o == s.0)) {
        println!("--- {name}");
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene(&mut fails))).is_err() {
            check(&mut fails, false, &format!("scene {name} stopped"));
        }
        super::menu::close();
    }
    if fails.is_empty() {
        println!("{suite} E2E OK");
    } else {
        println!("{} check(s) failed", fails.len());
        std::process::exit(1);
    }
}
