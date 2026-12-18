// SPDX-License-Identifier: GPL-3.0-or-later
//! One serialized log writer for the normal log, the self-check log and the
//! model box dump. Files rotate at a fixed size so a long session cannot fill
//! the disk. A poisoned lock is recovered: a log write must never stop play.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// Rotate a log before it grows past this size.
pub const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

static LOG_LOCK: Mutex<()> = Mutex::new(());

/// Run one file write while every other log writer waits.
pub fn with_lock<T>(run: impl FnOnce() -> T) -> T {
    let _guard = LOG_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    run()
}

fn rotate(path: &Path) -> std::io::Result<()> {
    let old = path.with_extension("log.old");
    match fs::remove_file(&old) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fs::rename(path, &old)
}

/// Append one line, rotate first when the file is at the cap, and keep the
/// write under the shared lock. The caller decides whether an error matters.
pub fn append_line(path: &Path, prefix: &str, line: &str) -> std::io::Result<()> {
    with_lock(|| {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // One giant line can be longer than the whole cap. Clamp it so the
        // file never grows past MAX_LOG_BYTES; cut only on a UTF-8 boundary.
        let max_content = (MAX_LOG_BYTES as usize)
            .saturating_sub(prefix.len())
            .saturating_sub(1);
        let mut clean = line.replace('\0', " ");
        if clean.len() > max_content {
            let mut end = max_content;
            while end > 0 && !clean.is_char_boundary(end) {
                end -= 1;
            }
            clean.truncate(end);
        }
        // Rotate before the next line would cross the cap, not only after the
        // current file is already at or past it. This keeps the log at or
        // below MAX_LOG_BYTES after every append, even under heavy logging.
        let needed = (prefix.len() as u64)
            .saturating_add(clean.len() as u64)
            .saturating_add(1);
        let current_len = fs::metadata(path)
            .map(|meta| meta.len())
            .unwrap_or(0);
        if current_len > 0
            && current_len.saturating_add(needed) > MAX_LOG_BYTES
            && rotate(path).is_err()
        {
            // Rotation can fail when the old file is locked or is a folder.
            // Drop the current contents so the log still stays under the cap.
            OpenOptions::new().write(true).truncate(true).open(path)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{prefix}{clean}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_path(name: &str) -> std::path::PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "bolt-on-log-test-{}-{}-{}",
            std::process::id(),
            name,
            id
        ))
    }

    #[test]
    fn append_line_rotates_at_the_cap_and_keeps_one_old_file() {
        let path = temp_path("rotate");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("log.old"));
        let big = "x".repeat(MAX_LOG_BYTES as usize);
        append_line(&path, "", &big).unwrap();
        append_line(&path, "", "after").unwrap();
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.contains("after"));
        assert!(current.len() < MAX_LOG_BYTES as usize);
        let old = fs::read_to_string(path.with_extension("log.old")).unwrap();
        assert!(old.len() >= MAX_LOG_BYTES as usize);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("log.old"));
    }

    #[test]
    fn append_line_keeps_cap_when_rotation_is_blocked() {
        let path = temp_path("rotate-blocked");
        let old = path.with_extension("log.old");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&old);
        let _ = fs::remove_dir_all(&old);
        fs::create_dir_all(&old).unwrap();
        let big = "x".repeat(MAX_LOG_BYTES as usize);
        append_line(&path, "", &big).unwrap();
        append_line(&path, "", "after blocked rotation").unwrap();
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.contains("after blocked rotation"));
        assert!(
            current.len() < MAX_LOG_BYTES as usize,
            "current log grew past cap: {}",
            current.len()
        );
        assert!(old.is_dir(), "blocked old path was replaced");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&old);
    }

    #[test]
    fn append_line_clamps_one_giant_line_to_the_cap() {
        let path = temp_path("giant");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("log.old"));
        let giant = "y".repeat(MAX_LOG_BYTES as usize * 3);
        append_line(&path, "Bolt-On: ", &giant).unwrap();
        let current = fs::read_to_string(&path).unwrap();
        assert!(
            current.len() <= MAX_LOG_BYTES as usize,
            "one huge line grew the log to {} bytes",
            current.len()
        );
        assert!(current.starts_with("Bolt-On: y"));
        append_line(&path, "Bolt-On: ", "after giant").unwrap();
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.contains("after giant"));
        assert!(current.len() < MAX_LOG_BYTES as usize);
        let old = fs::read_to_string(path.with_extension("log.old")).unwrap();
        assert!(old.len() <= MAX_LOG_BYTES as usize);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("log.old"));
    }

    #[test]
    fn append_line_never_crosses_the_cap_under_heavy_logging() {
        let path = temp_path("heavy");
        let old = path.with_extension("log.old");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&old);
        let line = "L".repeat(1000);
        for index in 0..2500 {
            append_line(&path, "Bolt-On: ", &format!("{index} {line}")).unwrap();
            let size = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
            assert!(
                size <= MAX_LOG_BYTES,
                "log grew past cap after append {index}: {size} bytes"
            );
        }
        assert!(old.exists(), "heavy logging did not rotate the log");
        let current = fs::read_to_string(&path).unwrap();
        assert!(current.contains("2499 "), "latest line missing after rotation");
        assert!(fs::metadata(&old).unwrap().len() <= MAX_LOG_BYTES);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&old);
    }

    #[test]
    fn append_line_writes_one_prefixed_line() {
        let path = temp_path("line");
        let _ = fs::remove_file(&path);
        append_line(&path, "Bolt-On: ", "hello\0world").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, "Bolt-On: hello world\n");
        let _ = fs::remove_file(&path);
    }
}
