use super::{tests::tmp, *};

#[test]
fn a_name_with_a_lone_surrogate_moves_intact() {
    use std::os::windows::ffi::OsStringExt;
    let d = tmp("surrogate");
    let name = std::ffi::OsString::from_wide(&[0x61, 0xD800, 0x2E, 0x74]);
    fs::write(d.join(&name), "s").unwrap();
    fs::write(d.join("a\u{FFFD}.t"), "decoy").unwrap();
    let moved = move_into(&d.join(&name), &d.join("to")).unwrap();
    assert_eq!((moved.file_name(), fs::read_to_string(&moved).unwrap().as_str()), (Some(name.as_os_str()), "s"));
    assert_eq!(fs::read_to_string(d.join("a\u{FFFD}.t")).unwrap(), "decoy");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn cross_volume_errors_take_the_copy_path() {
    assert_eq!(io::Error::from_raw_os_error(17).kind(), io::ErrorKind::CrossesDevices);
}

#[test]
fn interrupted_copies_are_dropped_and_real_files_kept() {
    let d = tmp("parts");
    fs::create_dir_all(d.join("big.rdi.part").join("sub")).unwrap();
    fs::write(d.join("big.rdi.part").join("sub").join("f"), "x").unwrap();
    fs::write(d.join("a.txt.rdi.part"), "half").unwrap();
    fs::write(d.join("b.txt.rdi (2).part"), "half").unwrap();
    fs::write(d.join("c.rdi (x).part"), "k").unwrap();
    fs::write(d.join("keep.txt"), "k").unwrap();
    fs::write(d.join("rdi.part.txt"), "k").unwrap();
    assert_eq!(drop_parts(std::slice::from_ref(&d)).len(), 3);
    let left: Vec<String> = fs::read_dir(&d).unwrap().flatten().map(|e| name(&e.path())).collect();
    assert_eq!(left, ["c.rdi (x).part", "keep.txt", "rdi.part.txt"]);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn files_that_arrive_while_a_folder_is_emptied_are_moved_too() {
    let d = tmp("arrive");
    let (dir, desk) = (d.join("1"), d.join("desk"));
    [&dir, &desk].iter().for_each(|p| fs::create_dir_all(p).unwrap());
    fs::write(dir.join("a.txt"), "a").unwrap();
    let mut late = Some(dir.join("late.txt"));
    let (moved, errors) = evacuate_with(&dir, &desk, |_| late.take().into_iter().for_each(|p| fs::write(p, "l").unwrap()));
    assert_eq!((moved.len(), errors.len()), (2, 0));
    assert!(desk.join("late.txt").exists() && !dir.exists(), "nothing stays in a folder no tab shows any more");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("b.txt"), "b").unwrap();
    let mut n = 0;
    let errors = evacuate_with(&dir, &desk, |_| {
        n += 1;
        fs::write(dir.join(format!("n{n}.txt")), "n").unwrap()
    });
    assert_eq!(errors.1, [dir.display().to_string()], "a folder that keeps filling up is reported, never forgotten");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn an_empty_folder_is_removed_too() {
    let d = tmp("empty");
    let (dir, desk) = (d.join("1"), d.join("desk"));
    [&dir, &desk].iter().for_each(|p| fs::create_dir_all(p).unwrap());
    assert_eq!(evacuate(&dir, &desk), (vec![], vec![]));
    assert!(!dir.exists(), "an uninstall leaves no folder behind");
    assert_eq!(evacuate(&dir, &desk), (vec![], vec![]), "a folder that is gone is no failure");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn what_an_archive_drops_is_copied_not_linked() {
    let d = tmp("archive");
    assert!(passing(&d.join("a.txt")) && !passing(std::path::Path::new(r"C:\Windows\explorer.exe")));
    let (src, dir) = (d.join("7zO1"), d.join("fence"));
    fs::create_dir_all(src.join("pack")).unwrap();
    fs::write(src.join("a.txt"), "a").unwrap();
    fs::write(src.join("pack").join("in.txt"), "i").unwrap();
    let (one, two) = (copy_into(&src.join("a.txt"), &dir).unwrap(), copy_into(&src.join("a.txt"), &dir).unwrap());
    let pack = copy_into(&src.join("pack"), &dir).unwrap();
    assert!(copy_into(&src, &src.join("pack")).is_err(), "never into itself");
    fs::remove_dir_all(&src).unwrap();
    assert_eq!((one, two), (dir.join("a.txt"), dir.join("a (2).txt")));
    assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap() + &fs::read_to_string(pack.join("in.txt")).unwrap(), "ai");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 3, "no half copy left");
    let (pack, out) = (d.join("linked"), d.join("out"));
    [&pack, &out].iter().for_each(|p| fs::create_dir_all(p).unwrap());
    fs::write(pack.join("a.txt"), "a").unwrap();
    let made = crate::win::silent("cmd").args(["/c", "mklink", "/j"]).args([&pack.join("join"), &out]).output().unwrap();
    assert!(made.status.success());
    let told = copy_into(&pack, &dir).unwrap_err().to_string();
    assert!(told.contains("join") && !dir.join("linked").exists(), "a copy that would lack something is refused and says why: {told}");
    fs::remove_dir_all(d).unwrap();
}
