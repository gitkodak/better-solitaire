//! Reading and writing the player's files (settings, records, the table
//! picture) without ever losing them.
//!
//! - A write goes to a temporary file with a name of its own (so two running
//!   copies of the game never write into the same one), is flushed to disk,
//!   and then renamed over the old file: a crash or power cut leaves either
//!   the old file or the new one, never half of one.
//! - A read tells "there is no file yet" apart from "there is a file I
//!   couldn't read", so a file that can't be read is never mistaken for an
//!   empty one and overwritten.
//! - `with_lock` lets one running copy at a time read, change and write a
//!   file, so two copies don't undo each other's changes.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// What reading a text file found.
#[derive(Debug, PartialEq)]
pub enum Text {
    /// No file yet.
    Missing,
    Read(String),
    /// The file had bytes that aren't text; they were replaced and a copy of
    /// the original was kept at this path first.
    Repaired(String, PathBuf),
}

impl Text {
    /// The text, or None when there was no file.
    pub fn into_text(self) -> Option<String> {
        match self {
            Text::Missing => None,
            Text::Read(t) | Text::Repaired(t, _) => Some(t),
        }
    }
}

/// Reads `dir/name`. An error means the file is there but couldn't be read:
/// leave it alone.
pub fn read_text(dir: &Path, name: &str) -> io::Result<Text> {
    let path = dir.join(name);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Text::Missing),
        Err(e) => return Err(e),
    };
    match String::from_utf8(bytes) {
        Ok(t) => Ok(Text::Read(t)),
        Err(e) => {
            // Keep what was there before anything saves over it.
            let copy = keep_copy(&path, e.as_bytes())?;
            Ok(Text::Repaired(String::from_utf8_lossy(e.as_bytes()).into_owned(), copy))
        }
    }
}

/// Saves `bytes` beside `path` as `<name>.bad-<seconds since 1970>`.
fn keep_copy(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let name = path.file_name().map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned());
    let dir = path.parent().unwrap_or(Path::new("."));
    let copy_name = format!("{name}.bad-{secs}");
    write_atomic(dir, &copy_name, bytes)?;
    Ok(dir.join(copy_name))
}

/// Writes `dir/name` in one step (see the module notes).
pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(dir)?;
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{name}.{}.{n}.tmp", std::process::id()));
    let written = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    if let Err(e) = written.and_then(|()| fs::rename(&tmp, dir.join(name))) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Make the rename itself last (not possible on Windows, where it isn't
    // needed in the same way).
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Runs `f` while holding the folder's lock (waiting for another running
/// copy to finish with it first). The lock goes when `f` returns.
pub fn with_lock<R>(dir: &Path, f: impl FnOnce() -> io::Result<R>) -> io::Result<R> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(dir.join(".lock"))?;
    let locked = locked_unless_unsupported(lock.lock())?;
    let out = f();
    if locked {
        let _ = lock.unlock();
    }
    out
}

/// Whether the lock was taken. Some platforms (Android) have no file
/// locks; only one copy of the app runs there anyway, so carry on
/// without one rather than never saving.
fn locked_unless_unsupported(result: io::Result<()>) -> io::Result<bool> {
    match result {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::Unsupported => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bs-store-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saving_goes_ahead_where_files_cannot_be_locked() {
        let unsupported = io::Error::new(io::ErrorKind::Unsupported, "lock() not supported");
        assert!(!locked_unless_unsupported(Err(unsupported)).unwrap());
        assert!(locked_unless_unsupported(Ok(())).unwrap());
        let denied = io::Error::new(io::ErrorKind::PermissionDenied, "no");
        assert!(locked_unless_unsupported(Err(denied)).is_err(), "other failures still stop the save");
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect()
    }

    #[test]
    fn missing_read_and_written() {
        let dir = fresh_dir("rw");
        assert_eq!(read_text(&dir, "a.txt").unwrap(), Text::Missing);
        write_atomic(&dir, "a.txt", b"one").unwrap();
        write_atomic(&dir, "a.txt", b"two").unwrap();
        assert_eq!(read_text(&dir, "a.txt").unwrap(), Text::Read("two".into()));
        assert!(leftovers(&dir).is_empty(), "temporary files left: {:?}", leftovers(&dir));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_is_not_text_is_kept_before_it_is_repaired() {
        let dir = fresh_dir("bad");
        fs::write(dir.join("r.txt"), b"played = 3\n\xff\xfe\nwon = 1\n").unwrap();
        let Text::Repaired(text, copy) = read_text(&dir, "r.txt").unwrap() else { panic!("not repaired") };
        assert!(text.contains("played = 3") && text.contains("won = 1"));
        assert_eq!(fs::read(&copy).unwrap(), b"played = 3\n\xff\xfe\nwon = 1\n");
        assert!(copy.file_name().unwrap().to_string_lossy().starts_with("r.txt.bad-"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_is_an_error_not_missing() {
        use std::os::unix::fs::PermissionsExt;
        let dir = fresh_dir("perm");
        let path = dir.join("r.txt");
        fs::write(&path, b"precious").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        // (Running as root would read it anyway; then there's nothing to test.)
        if fs::read(&path).is_err() {
            assert!(read_text(&dir, "r.txt").is_err());
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_lock_lets_one_writer_at_a_time_read_change_and_write() {
        let dir = fresh_dir("lock");
        write_atomic(&dir, "n.txt", b"0").unwrap();
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let dir = dir.clone();
                std::thread::spawn(move || {
                    for _ in 0..25 {
                        with_lock(&dir, || {
                            let n: u32 = read_text(&dir, "n.txt")?.into_text().unwrap().parse().unwrap();
                            // Widen the gap between read and write.
                            std::thread::yield_now();
                            write_atomic(&dir, "n.txt", (n + 1).to_string().as_bytes())
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(read_text(&dir, "n.txt").unwrap(), Text::Read("200".into()), "updates were lost");
        fs::remove_dir_all(&dir).unwrap();
    }
}
