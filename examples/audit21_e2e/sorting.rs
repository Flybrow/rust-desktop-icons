use super::{
    desktop::{REAL, safe},
    meanwhile::{age, tab},
    *,
};
use std::{
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant, SystemTime},
};
use support::{MESSAGE, answer, desk, dump, menu::pick, wheel};

pub struct Desk(String, Vec<PathBuf>);

impl Desk {
    pub fn new(tag: &str) -> Desk {
        Desk(format!("rdie2e-{tag}-{}", std::process::id()), vec![])
    }

    pub fn at(&mut self, name: &str) -> PathBuf {
        let p = desk::desktop().join(format!("{}-{name}", self.0));
        self.1.push(p.clone());
        p
    }

    pub fn file(&mut self, name: &str, text: &str) -> PathBuf {
        let p = self.at(name);
        fs::write(&p, text).unwrap();
        past(&p);
        p
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        for p in &self.1 {
            let _ = fs::remove_file(p);
            let _ = fs::remove_dir_all(p);
        }
    }
}

fn past(p: &Path) {
    let t = SystemTime::now() - Duration::from_secs(120);
    let f = fs::File::options().write(true).custom_flags(0x0200_0000).open(p).unwrap();
    f.set_times(fs::FileTimes::new().set_modified(t)).unwrap();
}

fn sorting(tag: &str, rules: Value, fences: Value) -> Run {
    Run::new(tag, json!({"auto_sort": true, "short": {"on": true}, "name_rules": rules, "fences": fences}), &[], &REAL)
}

pub fn what_may_not_leave(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mut d = Desk::new("sieve");
    let proj = d.at("proj.xxx");
    let rules = json!([{"pattern": "*.zzz; *.yyy", "fence": 1, "tab": 1}, {"pattern": "*.xxx", "fence": 2, "tab": 2}]);
    let sifted = json!([{"id": 1, "title": "Sifted", "filter": "*.yyy"}]);
    let shown = json!([{"id": 3, "title": "Project", "portal": proj}]);
    let fences = json!([
        fence(1, (700, 60), (300, 200), sifted, json!({})),
        fence(2, (700, 300), (300, 200), tab(2, "Plain"), json!({})),
        fence(3, (1040, 60), (200, 200), shown, json!({}))
    ]);
    let mut r = sorting("sieve", rules, fences);
    let pid = r.start();
    sleep(3000);
    let (kept, sorted) = (d.file("note.zzz", "x"), d.file("ok.yyy", "x"));
    let (empty, online) = (d.file("empty.xxx", ""), d.file("cloud.xxx", "x"));
    let _ = std::process::Command::new("attrib").arg("+o").arg(&online).status();
    fs::create_dir_all(&proj).unwrap();
    fs::write(proj.join("main.txt"), "x").unwrap();
    let busy = d.at("busy.xxx");
    fs::create_dir_all(&busy).unwrap();
    fs::write(busy.join("open.txt"), "x").unwrap();
    let open = fs::File::options().read(true).share_mode(1).open(busy.join("open.txt")).unwrap();
    let moved = wait(30, || !sorted.exists());
    sleep(8000);
    let quiet = windows(pid, MESSAGE).is_empty();
    answer(pid, &[VK_RETURN]);
    let mut stays = |ok: bool, what: &str| check(f, moved && ok, &format!("{what} (another file sorted {moved})"));
    stays(kept.exists(), "a file the filter of its tab would hide stays on the Desktop");
    stays(proj.exists(), "a folder shown by a portal is not taken away from it");
    stays(empty.exists(), "an empty file a program is about to fill is left to it");
    stays(online.exists(), "a file that is only online is not downloaded to be sorted");
    drop(open);
    fs::write(&empty, "now written").unwrap();
    past(&empty);
    let done = wait(75, || !empty.exists() && !busy.exists());
    stays(quiet && done, &format!("a folder with an open file waits quietly, then is sorted with the written file ({quiet} {done})"));
    r.quit();
}

pub fn beside_a_chatty_file(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mut d = Desk::new("chatty");
    let log = d.file("live.log", "x");
    let rules = json!([{"pattern": "*.zzz", "fence": 1, "tab": 1}]);
    let mut r = sorting("chatty", rules, json!([fence(1, (700, 60), (300, 200), tab(1, "Zone"), json!({}))]));
    r.start();
    sleep(3000);
    let writer = thread::spawn(move || {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(45) {
            fs::write(&log, format!("{:?}", t.elapsed())).unwrap();
            sleep(600);
        }
    });
    sleep(3000);
    let new = d.file("new.zzz", "x");
    let sorted = support::waited(36, || !new.exists());
    let writing = !writer.is_finished();
    check(
        f,
        writing && sorted.is_some(),
        &format!("a file is sorted while a program keeps writing another one ({sorted:?} ms, {writing})"),
    );
    let _ = writer.join();
    r.quit();
}

pub fn desktop_late(f: &mut Fails) {
    if !safe() {
        return;
    }
    let mut d = Desk::new("latedesk");
    let (desk, gone) = (desk::desktop(), env::temp_dir().join(format!("rdi-a21-latedesk-{}", std::process::id())));
    let rules = json!([{"pattern": "*.zzz", "fence": 1, "tab": 1}]);
    let mut r = sorting("latedesk", rules, json!([fence(1, (700, 60), (300, 200), tab(1, "Zone"), json!({}))]));
    let hidden = wait(10, || fs::rename(&desk, &gone).is_ok());
    let pid = r.start();
    sleep(5000);
    let quiet = support::dialogs(pid).is_empty();
    let back = wait(10, || fs::rename(&gone, &desk).is_ok());
    answer(pid, &[VK_RETURN]);
    sleep(65_000);
    let new = d.file("new.zzz", "x");
    let sorted = wait(40, || !new.exists());
    check(f, hidden && quiet, &format!("a Desktop that comes late shows no message at the start (hidden {hidden}, quiet {quiet})"));
    check(f, hidden && back && sorted, &format!("files are sorted even if the Desktop came after the app ({hidden} {back} {sorted})"));
    r.quit();
}

pub fn undone_age_rule(f: &mut Fails) {
    let rule = json!([{"id": 1, "title": "Docs", "expire": {"days": 30, "fence": 2, "tab": 2}}]);
    let cfg = json!({"fences": [
        fence(1, (60, 60), (300, 200), rule, json!({})),
        fence(2, (60, 320), (300, 200), tab(2, "Archive"), json!({}))]});
    let mut r = Run::new("agedback", cfg, &[("1/old.txt", "x"), ("1/new.txt", "x")], &[("RDI_AGE_MS", "7000")]);
    age(&r, "1/old.txt");
    r.start();
    let moved = wait(15, || files_of(&r, 2) == ["old.txt"]);
    let h = r.hwnd(1);
    let z = rect(h);
    click((z.right - scale(18), z.bottom - scale(18)));
    sleep(300);
    chord(&[VK_CONTROL, VK_Z]);
    let back = wait(4, || files_of(&r, 1).len() == 2);
    sleep(16_000);
    let stays = files_of(&r, 1).len() == 2;
    age(&r, "1/new.txt");
    let still = wait(15, || files_of(&r, 2) == ["new.txt"]);
    check(
        f,
        moved && back && stays && still,
        &format!("a file brought back from an age rule is not taken away again, others still are ({moved} {back} {stays} {still})"),
    );
    r.quit();
}

fn part(h: HWND, i: i32, n: i32) -> (i32, i32) {
    let r = rect(h);
    (r.left + (r.right - r.left) * (2 * i + 1) / (2 * n), title(h).1)
}

pub fn tabs_hopped(f: &mut Fails) {
    let tabs = json!([{"id": 1, "title": "Other"}, {"id": 2, "title": "Zone", "sort": "Name", "order": ["c.txt", "a.txt", "b.txt"]}]);
    let mut cfg = json!({"fences": [fence(1, (60, 120), (360, 240), tabs, json!({}))]});
    cfg["short"] = json!({"on": true});
    let files = [("2/a.txt", "x"), ("2/b.txt", "x"), ("2/c.txt", "x"), ("1/z.txt", "x")];
    let mut r = Run::new("hopping", cfg, &files, &[("RDI_SLOW_LOAD", "9000")]);
    r.start();
    let h = r.hwnd(1);
    click(part(h, 1, 2));
    sleep(300);
    click(part(h, 0, 2));
    sleep(300);
    click(part(h, 1, 2));
    sleep(300);
    let z = rect(h);
    support::right_click((z.right - scale(30), z.bottom - scale(30)));
    let asked = menu::open() && pick(&["Sort by", "Custom order"]);
    menu::close();
    sleep(24_000);
    let order = r.cfg(1)["tabs"][1]["order"].clone();
    let names: Vec<&str> =
        order.as_array().map_or(vec![], |a| a.iter().filter_map(Value::as_str).filter(|n| !n.starts_with('|')).collect());
    check(
        f,
        names == ["c.txt", "a.txt", "b.txt"],
        &format!("a tab left and shown again before it was read keeps its own order (asked {asked}, {order})"),
    );
    r.quit();
}

pub fn tab_not_read_yet(f: &mut Fails) {
    let tabs = json!([{"id": 1, "title": "One"}, {"id": 2, "title": "Two"}, {"id": 3, "title": "Three"}]);
    let cfg = json!({"fences": [fence(1, (60, 120), (360, 240), tabs, json!({}))]});
    let files = [("1/a.txt", "x"), ("2/b.txt", "x"), ("3/c.txt", "x")];
    let mut r = Run::new("unread", cfg, &files, &[("RDI_SLOW_LOAD", "5000")]);
    let t = Instant::now();
    r.start();
    let h = r.hwnd(1);
    click(part(h, 1, 3));
    let left = Duration::from_secs(13).saturating_sub(t.elapsed());
    thread::sleep(left);
    let names = support::run::shown(h);
    check(
        f,
        names == ["b.txt"],
        &format!("a tab chosen while the fence is read shows as soon as it is read, not after a new start ({names:?})"),
    );
    r.quit();
}

pub fn scroll_kept(f: &mut Fails) {
    let dir = env::temp_dir().join(format!("rdi-portal-steady-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let names: Vec<String> = (0..60).map(|i| format!("1/n{i:02}.txt")).collect();
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "x")).collect();
    let tabs = json!([{"id": 1, "title": "Zone"}, {"id": 2, "title": "Portal", "portal": dir}]);
    let mut r = Run::new("steady", json!({"fences": [fence(1, (60, 120), (360, 240), tabs, json!({}))]}), &files, &[]);
    r.start();
    let h = r.hwnd(1);
    let z = rect(h);
    let body = (0, scale(support::bar_h() + 8), z.right - z.left, z.bottom - z.top);
    let seen = |r: &Run| dump::region(&r.dumps, 1, body);
    point((z.left + scale(60), z.bottom - scale(30)));
    let top = seen(&r);
    (0..6).for_each(|_| wheel(false));
    away_from(h);
    let before = seen(&r);
    fs::remove_dir_all(&dir).unwrap();
    sleep(3000);
    fs::create_dir_all(&dir).unwrap();
    sleep(33_000);
    let after = seen(&r);
    check(
        f,
        top != before && before == after,
        &format!("the tab in front stays where it was scrolled when the folder of another tab comes back (scrolled {})", top != before),
    );
    r.quit();
    let _ = fs::remove_dir_all(&dir);
}

fn away_from(h: HWND) {
    let z = rect(h);
    point((z.right + scale(200), z.bottom + scale(120)));
    sleep(900);
}
