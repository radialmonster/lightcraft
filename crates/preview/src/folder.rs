//! Whether two user-chosen folders are one folder, or one is inside the other, however each is
//! named (issue #6896).
//!
//! A folder chosen in a dialog or passed by automation can name the folder already in use by
//! another path: a link or junction, another letter case on a drive that ignores it, a `..`
//! spelling, a bind mount or a second mount of the same share. Comparing paths says "two folders",
//! and a move from one to the other then finds every file "already there" (it is the file itself)
//! and deletes it. Ask these before files are moved or deleted between two folders.
//!
//! Engine code (the smart previews folder) uses these; the thumbnail cache's folder can share them.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// `p` with links, `..` and letter case resolved by the file system, also when its last part is not
/// there yet (its parent is resolved then). `None` when neither is there.
fn resolved(p: &Path) -> Option<PathBuf> {
    if let Ok(c) = std::fs::canonicalize(p) {
        return Some(c);
    }
    let (parent, name) = (p.parent()?, p.file_name()?);
    std::fs::canonicalize(parent).ok().map(|c| c.join(name))
}

/// Whether `a` and `b` name the same file or folder: on Unix the same device and inode (which also
/// sees through a bind mount and a letter case the drive ignores), elsewhere the same resolved path.
/// Two paths of which neither is there are the same only when their resolved paths are.
pub fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return x.dev() == y.dev() && x.ino() == y.ino();
        }
    }
    matches!((resolved(a), resolved(b)), (Some(x), Some(y)) if x == y)
}

/// Whether folders `a` and `b` are one folder, however each is named (see the module docs). A
/// second mount of the same share has its own device number, so when the numbers differ a probe
/// file is made in `a` and looked for in `b` (and removed again); a folder `a` that takes no new
/// file is then not known to be `b`.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    if same_file(a, b) {
        return true;
    }
    if !a.is_dir() || !b.is_dir() {
        return false;
    }
    static PROBES: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let name = format!(".lightcraft-same-{}-{nanos}-{}", std::process::id(), PROBES.fetch_add(1, Ordering::Relaxed));
    let probe = a.join(&name);
    if std::fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_err() {
        return false;
    }
    let seen = std::fs::symlink_metadata(b.join(&name)).is_ok();
    let _ = std::fs::remove_file(&probe);
    seen
}

/// Whether folder `inner` is `outer` or inside it, however either is named: each folder from
/// `inner` up (links and `..` resolved) is compared with `outer` by [`same_file`], at most 256
/// levels. No probe files are written, so a second mount of the same share is not seen here.
pub fn within(inner: &Path, outer: &Path) -> bool {
    let start = resolved(inner).unwrap_or_else(|| inner.to_path_buf());
    start.ancestors().take(256).any(|a| same_file(a, outer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lc-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_dotdot_spelling_is_the_same_folder_and_a_sibling_is_not() {
        let root = temp("dotdot");
        let (a, b) = (root.join("a"), root.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let other_name = b.join("..").join("a");
        assert!(same_folder(&a, &other_name) && same_folder(&other_name, &a));
        assert!(!same_folder(&a, &b));
        assert!(within(&a.join("x"), &other_name), "a folder not made yet, inside the other spelling");
        assert!(within(&a, &root) && !within(&root, &a) && !within(&b, &a));
        let leftovers = std::fs::read_dir(&a).unwrap().count();
        assert_eq!(leftovers, 0, "no probe file is left behind");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_the_folder_it_leads_to() {
        let root = temp("link");
        let real = root.join("real");
        std::fs::create_dir_all(real.join("in")).unwrap();
        let link = root.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(same_folder(&real, &link) && same_folder(&link, &real));
        assert!(within(&link.join("in"), &real) && within(&real.join("in"), &link));
        assert!(!within(&real, &link.join("in")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
