use super::*;
use support::{answer, dialog_text, poll, saved, settings};
use windows::Win32::UI::WindowsAndMessaging::WM_LBUTTONDBLCLK;

pub fn paste(f: &mut Fails) {
    let gone =
        ('D'..='Z').map(|d| std::path::PathBuf::from(format!("{d}:\\Photos"))).find(|p| !p.parent().is_some_and(|d| d.exists())).unwrap();
    let cfg = json!({"fences": [
        fence(1, (80, 120), (340, 240), json!([{"id": 1, "title": "Files"}]), json!({})),
        fence(2, (560, 120), (340, 240), json!([{"id": 2, "title": "Drive", "portal": gone}]), json!({}))]});
    let mut r = Run::new("paste", cfg, &[("1/a.txt", "x")], &[]);
    let pid = r.start();
    let source = r.root.join("clip").join("pasted.txt");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, "text").unwrap();
    let dir = r.data.join("fences").join("1");
    fs::remove_dir_all(&dir).unwrap();
    sleep(1500);
    let paste = |id: u64| {
        let b = rect(r.hwnd(id));
        click((b.right - scale(18), b.bottom - scale(18)));
        sleep(400);
        clip::set_files(&[&source]);
        chord(&[VK_CONTROL, VK_V]);
    };
    paste(1);
    let landed = wait(5, || dir.join("pasted.txt").is_file());
    let folder = dir.is_dir();
    check(f, landed && folder, &format!("a file pasted in a fence whose folder is gone keeps its name (folder {folder}, file {landed})"));
    paste(2);
    let text = dialog_text(pid);
    answer(pid, &[VK_RETURN]);
    check(f, text.contains("Folder unavailable") && !gone.exists(), &format!("pasting in a portal that is unavailable says so ({text:?})"));
    r.quit();
}

pub fn servers(f: &mut Fails) {
    let export = env::temp_dir().join(format!("rdi-a20-export-{}.json", std::process::id()));
    let pick = export.to_string_lossy().into_owned();
    let cfg = json!({"fences": [fence(1, (40, 620), (340, 160), json!([{"id": 1, "title": "Mine"}]), json!({}))]});
    let mut r = Run::new("servers", cfg, &[("1/a.txt", "x")], &[("RDI_PICK", &pick)]);
    let pid = r.start();
    let mut other = saved(&r.data);
    other["machine"] = json!("0".repeat(64));
    other["fences"][0]["tabs"] = json!([{"id": 1, "title": "Far", "portal": "\\\\192.0.2.10\\share"}, {"id": 2, "title": "Near"}]);
    fs::write(&export, serde_json::to_vec(&other).unwrap()).unwrap();
    support::tray(pid, WM_LBUTTONDBLCLK);
    let set = poll(4, || windows(pid, "RustDesktopIcons.Settings").first().copied()).unwrap_or_default();
    focus(set);
    let row = settings::page(set, &r.data, "General") && settings::row(set, &r.data, "Import a configuration", false);
    answer(pid, &[VK_RETURN]);
    sleep(700);
    let text = dialog_text(pid);
    answer(pid, &[VK_ESCAPE]);
    let tabs = || saved(&r.data)["fences"][0]["tabs"].to_string();
    let done = wait(5, || tabs().contains("Near"));
    check(
        f,
        row && text.contains("192.0.2.10") && done && !tabs().contains("192.0.2.10"),
        &format!("an imported configuration names the servers it would contact and drops them when refused ({text:?}, {})", tabs()),
    );
    chord(&[VK_ESCAPE]);
    r.quit();
    let _ = fs::remove_file(&export);
}
