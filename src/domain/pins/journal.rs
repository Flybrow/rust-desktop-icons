use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub fn line(fence: u64, tab: u64, to: &Path) -> String {
    format!("{fence}\t{tab}\t{}\n", to.display())
}

pub fn replay(text: &str, pinned: &HashSet<String>, exists: impl Fn(&Path) -> bool) -> Vec<(u64, u64, PathBuf)> {
    text.split_inclusive('\n')
        .filter_map(|l| l.strip_suffix('\n'))
        .filter_map(|l| {
            let mut p = l.splitn(3, '\t');
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, PathBuf::from(p.next()?)))
        })
        .filter(|(_, _, to)| exists(to) && !pinned.contains(&super::key(to)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_moved_before_a_crash_are_pinned_at_the_next_start() {
        let text =
            [line(1, 2, Path::new(r"C:\D\a.txt")), line(1, 2, Path::new(r"C:\D\b.txt")), line(3, 4, Path::new(r"C:\D\c.txt"))].concat();
        let pinned = HashSet::from([r"c:\d\b.txt".to_string()]);
        let back = replay(&format!("{text}1\t2\tC:\\D\\a"), &pinned, |p| !p.ends_with("c.txt"));
        assert_eq!(back, [(1, 2, PathBuf::from(r"C:\D\a.txt"))], "already pinned, gone or broken lines are skipped");
    }
}
