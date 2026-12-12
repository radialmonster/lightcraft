//! Reads of files named by a user, a sidecar, a library or a cache: the OPENED file must be a regular file within a
//! byte cap, and no more than the cap is ever read. (A size taken from the pathname, then a second open and a read to
//! EOF, lets a link, a FIFO, a device or a file that grows in between turn into an unbounded read.)
//!
//! [`open_for_read`] is the one open every such read starts with: a plain open of a FIFO waits for a writer before
//! there is a handle to check, so it opens with `O_NONBLOCK` (a regular file is unaffected by the flag). Every crate
//! that opens a file it did not create itself goes through it, so the flag can't be forgotten at one call site.
#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Opens `path` for reading without waiting for a FIFO's writer (the caller checks the handle's metadata and refuses
/// anything but a regular file). A regular file is unaffected by the flag.
pub fn open_for_read(path: impl AsRef<Path>) -> io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    options.open(path)
}

/// [`open_for_read`], then the handle must be a regular file (a FIFO, device or directory is refused).
pub fn open_regular(path: impl AsRef<Path>) -> io::Result<File> {
    let file = open_for_read(path)?;
    if !file.metadata()?.is_file() {
        return Err(not_regular());
    }
    Ok(file)
}

/// The whole of the regular file at `path`, at most `max` bytes.
pub fn read_regular(path: impl AsRef<Path>, max: u64) -> io::Result<Vec<u8>> {
    read_open(open_for_read(path)?, max)
}

/// The whole of an already opened regular file, at most `max` bytes.
pub fn read_open(file: File, max: u64) -> io::Result<Vec<u8>> {
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(not_regular());
    }
    if meta.len() > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{} bytes is more than the {max} allowed", meta.len())));
    }
    let mut bytes = buffer_for(meta.len())?;
    file.take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("more than the {max} bytes allowed")));
    }
    Ok(bytes)
}

fn not_regular() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "not a regular file")
}

/// An empty buffer with room for `len` bytes, or an error when memory can't hold them: a failed allocation is the
/// one file's failure, not an abort of the whole process (a large video on a 32-bit build, say).
fn buffer_for(len: u64) -> io::Result<Vec<u8>> {
    let too_big = || io::Error::new(io::ErrorKind::OutOfMemory, format!("{len} bytes don't fit in memory"));
    let n = usize::try_from(len).map_err(|_| too_big())?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(n).map_err(|_| too_big())?;
    Ok(bytes)
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Runs `f` on a FIFO with no writer; fails (instead of hanging) when `f` waits for one.
    fn on_fifo(tag: &str, f: fn(&Path) -> bool) {
        use std::os::unix::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("lc-fsread-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let fifo = dir.join("pipe");
        assert!(std::process::Command::new("mkfifo").arg(&fifo).status().unwrap().success());
        let (tx, rx) = std::sync::mpsc::channel();
        let path = fifo.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f(&path));
        });
        let r = rx.recv_timeout(std::time::Duration::from_secs(5));
        if r.is_err() {
            // unblock the waiting open so the thread ends
            let _ = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&fifo);
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(r, Ok(true), "{tag}: a FIFO without a writer must be refused, not waited on");
    }

    #[test]
    fn fifo_is_refused_without_waiting() {
        on_fifo("open", |p| open_for_read(p).is_ok_and(|f| f.metadata().is_ok_and(|m| !m.is_file())));
        on_fifo("regular", |p| open_regular(p).is_err());
        on_fifo("read", |p| read_regular(p, 1 << 20).is_err());
    }

    /// A file too big for memory is an error for that file; reserving its buffer must not abort the process (#5483).
    #[test]
    fn a_size_memory_cannot_hold_is_an_error_not_an_abort() {
        let err = buffer_for(u64::MAX).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::OutOfMemory, "{err}");
        assert!(buffer_for(4).unwrap().capacity() >= 4);
    }

    #[test]
    fn regular_file_reads_within_its_cap() {
        let path = std::env::temp_dir().join(format!("lc-fsread-file-{}", std::process::id()));
        std::fs::write(&path, b"hello").unwrap();
        assert_eq!(read_regular(&path, 5).unwrap(), b"hello");
        assert_eq!(read_regular(&path, 4).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(open_regular(&path).is_ok());
        assert_eq!(open_regular(std::env::temp_dir()).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        let _ = std::fs::remove_file(path);
    }
}
