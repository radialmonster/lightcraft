//! Reads of files named by a user, a sidecar or a library: the OPENED file must be a regular file within a byte
//! cap, and no more than the cap is ever read. (A size taken from the pathname, then a second open and a read to EOF,
//! lets a link, a FIFO, a device or a file that grows in between turn into an unbounded read.)

/// Most bytes of a photo, video or other media file read into memory.
pub(crate) const MAX_MEDIA_BYTES: u64 = 8 << 30;

// One implementation for the whole workspace (catalog, preview cache, lens and place databases read through it too).
pub(crate) use lightcraft_fsread::{open_for_read, open_regular, read_open, read_regular};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn a_regular_file_within_the_cap_is_read_and_others_are_refused() {
        let dir = std::env::temp_dir().join(format!("read-file-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let f = dir.join("a");
        std::fs::write(&f, b"abcd").unwrap();
        assert_eq!(read_regular(&f, 4).unwrap(), b"abcd");
        assert!(read_regular(&f, 3).is_err());
        assert!(read_regular(&dir, 100).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/dev/zero", dir.join("z")).unwrap();
            assert!(read_regular(dir.join("z"), 1 << 20).is_err());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A FIFO with no writer is refused, not waited on forever in `open`.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_fifo_without_a_writer_is_refused_without_blocking() {
        let dir = std::env::temp_dir().join(format!("read-file-fifo-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let fifo = dir.join("pipe");
        // (no unsafe code in this crate: the coreutils tool makes the FIFO)
        if !std::process::Command::new("mkfifo").arg(&fifo).status().is_ok_and(|s| s.success()) {
            eprintln!("skipped: no mkfifo");
            return;
        }
        let err = read_regular(&fifo, 1 << 20).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "{err}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// A FIFO with no writer named like a photo, handed to `refused`: it must give up at once (not wait for a writer).
#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
pub(crate) fn assert_refuses_fifo(tag: &str, file_name: &str, refused: fn(&std::path::Path) -> bool) {
    use std::os::unix::fs::OpenOptionsExt;
    let dir = std::env::temp_dir().join(format!("lc-fifo-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let fifo = dir.join(file_name);
    assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    let (tx, rx) = std::sync::mpsc::channel();
    let path = fifo.clone();
    std::thread::spawn(move || {
        let _ = tx.send(refused(&path));
    });
    let result = rx.recv_timeout(std::time::Duration::from_secs(5));
    if result.is_err() {
        // release the blocked open on a regression without waiting for a reader ourselves
        let _ = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&fifo);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(result, Ok(true), "{tag}: a FIFO without a writer must be refused, not waited on");
}

/// Readers of library originals open through [`open_regular`]: a photo replaced by a FIFO is an error, not a hang.
#[cfg(all(test, unix))]
mod original_fifo_tests {
    use super::assert_refuses_fifo;

    #[test]
    fn content_hash_of_a_fifo_original_is_refused() {
        assert_refuses_fifo("hash", "IMG_1.jpg", |p| crate::cmd::missing::file_hash(&p.to_string_lossy()).is_none());
    }

    #[test]
    fn preview_window_of_a_fifo_original_is_refused() {
        assert_refuses_fifo("window", "IMG_1.nef", |p| crate::files::preview_window(&p.to_string_lossy(), 256).is_err());
    }

    #[test]
    fn focus_point_of_a_fifo_original_is_refused() {
        assert_refuses_fifo("focus", "IMG_1.nef", |p| crate::focus_scan::read_focus(&p.to_string_lossy()).is_err());
    }
}
