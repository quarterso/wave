//! One way in for a file of the person that may be large: it is summed while it is read, so that no file is read twice for
//! its SHA-256, it says how far it is, and it can be stopped. A read that was stopped or refused gives nothing at all, never
//! the first half. The windows reach it as `quarter_kit::disk::open`; the libraries of the apps, which know no window, here.

use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

/// What a read that was stopped says in place of an answer.
pub const STOPPED: &str = "it was stopped before its end";

/// For a reader that has no limit of its own yet.
pub const NO_LIMIT: u64 = u64::MAX;

/// So much is read between two looks at the stop flag.
const STEP: usize = 1 << 20;

/// What a file was when it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Print {
    pub sha256: String,
    pub size: u64,
    /// When it was changed last. Looked at before the first byte: a change during the read then shows as one.
    pub changed: Option<SystemTime>,
}

impl Print {
    /// Whether the file has the size and the time that it had. Quick, and it misses a change that keeps both: where that
    /// matters, sum it again with [`print`].
    pub fn stands(&self, path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|m| m.len() == self.size && m.modified().ok() == self.changed)
    }
}

/// The bytes of a file, and what it was when they were read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub bytes: Vec<u8>,
    pub print: Print,
}

/// The whole of a file that is not longer than `most` bytes, with its sum. `told` hears how many bytes were read so far.
pub fn open(path: &Path, most: u64, stop: &AtomicBool, told: &dyn Fn(u64)) -> Result<Opened, String> {
    let mut bytes: Vec<u8> = vec![];
    let print = through(path, most, stop, told, &mut |part, size| {
        if bytes.capacity() == 0 {
            // At once, and not by doubling: that would hold a large file twice.
            bytes.try_reserve_exact(size.max(part.len())).map_err(|_| "there is not enough memory for it".to_string())?;
        }
        bytes.extend_from_slice(part);
        Ok(())
    })?;
    Ok(Opened { bytes, print })
}

/// Only what the file is, without holding it: to see whether it is still the one that was read. `most` is the limit of
/// that reading, so that a file which was refused there has no sum here either.
pub fn print(path: &Path, most: u64, stop: &AtomicBool, told: &dyn Fn(u64)) -> Result<Print, String> {
    through(path, most, stop, told, &mut |_, _| Ok(()))
}

fn through(path: &Path, most: u64, stop: &AtomicBool, told: &dyn Fn(u64), take: &mut dyn FnMut(&[u8], usize) -> Result<(), String>) -> Result<Print, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    // Looked at before it is opened: opening a pipe would wait for ever.
    if !meta.is_file() {
        return Err("it is not a file".into());
    }
    if meta.len() > most {
        return Err(crate::too_large(meta.len(), most));
    }
    let expected = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let (mut sum, mut part, mut size) = (Sha256::new(), vec![0u8; STEP], 0u64);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(STOPPED.into());
        }
        let n = match file.read(&mut part) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        };
        size += n as u64;
        // It may have grown meanwhile.
        if size > most {
            return Err(crate::too_large(size, most));
        }
        sum.update(&part[..n]);
        take(&part[..n], expected)?;
        told(size);
    }
    Ok(Print { sha256: sum.finalize().iter().map(|b| format!("{b:02x}")).collect(), size, changed: meta.modified().ok() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("quarter-door-{}-{name}", std::process::id()));
        fs::write(&f, bytes).unwrap();
        f
    }

    #[test]
    fn a_file_comes_with_the_sum_of_the_bytes_that_were_read() {
        let bytes: Vec<u8> = (0..STEP * 2 + 77).map(|i| (i % 251) as u8).collect();
        let f = file("sum", &bytes);
        let far = Cell::new(0);
        let o = open(&f, NO_LIMIT, &AtomicBool::new(false), &|n| far.set(n)).unwrap();
        assert!(o.bytes == bytes);
        assert_eq!((o.print.sha256.as_str(), o.print.size, far.get()), (crate::sha256(&bytes).as_str(), bytes.len() as u64, bytes.len() as u64));
        assert_eq!(print(&f, NO_LIMIT, &AtomicBool::new(false), &|_| {}).unwrap(), o.print);
        assert!(o.print.stands(&f));
        fs::write(&f, b"").unwrap();
        assert!(!o.print.stands(&f));
        assert_eq!(open(&f, NO_LIMIT, &AtomicBool::new(false), &|_| {}).unwrap().print.sha256, crate::sha256(b""));
        fs::remove_file(f).unwrap();
    }

    /// A stop in the middle gives no bytes at all: half a table must never look like a table.
    #[test]
    fn a_stopped_read_gives_nothing() {
        let f = file("stop", &vec![7u8; STEP * 3]);
        let stop = AtomicBool::new(false);
        let far = Cell::new(0);
        let out = open(&f, NO_LIMIT, &stop, &|n| { far.set(n); stop.store(true, Ordering::Relaxed); });
        assert_eq!(out, Err(STOPPED.to_string()));
        assert!(far.get() <= STEP as u64, "it went on for {} bytes", far.get());
        fs::remove_file(f).unwrap();
    }

    #[test]
    fn a_file_over_the_limit_and_a_folder_are_refused() {
        let f = file("large", &vec![0u8; STEP + 1]);
        let never = AtomicBool::new(false);
        let why = open(&f, STEP as u64, &never, &|_| {}).unwrap_err();
        assert!(why.contains("it is 2 MB") && why.contains("limit of 1 MB"), "{why}");
        assert_eq!(print(&f, STEP as u64, &never, &|_| {}), Err(why), "what was refused has no sum either");
        assert_eq!(open(&f, STEP as u64 + 1, &never, &|_| {}).unwrap().bytes.len(), STEP + 1);
        assert!(open(&std::env::temp_dir(), NO_LIMIT, &never, &|_| {}).unwrap_err().contains("not a file"));
        fs::remove_file(f).unwrap();
    }
}
