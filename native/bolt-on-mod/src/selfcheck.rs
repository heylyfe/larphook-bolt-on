// SPDX-License-Identifier: GPL-3.0-or-later
//! In-game self-check helpers: the 54-part walk list, log path, log writer and
//! plain formatting for boxes, poses and attachment errors.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::host::AttachError;
use crate::host::GunPose;
use crate::shape::GunBounds;

pub const SELFCHECK_LOG_FILE: &str = "bolt-on-selfcheck.log";
/// Never walk more than the 54 shipped non-stock parts.
pub const MAX_PARTS: usize = 54;
/// A full run stops safely after this time.
pub const MAX_TIME_MS: u64 = 120_000;
/// Delay between self-check steps so the game keeps running.
pub const STEP_DELAY_MS: u64 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartSpec {
    pub slot: &'static str,
    pub id: &'static str,
}

/// All non-stock parts in catalogue order. There are 54 today.
pub fn parts() -> Vec<PartSpec> {
    crate::catalogue::ITEMS
        .iter()
        .filter(|item| !crate::config::is_stock_item(item.id))
        .map(|item| PartSpec {
            slot: item.slot,
            id: item.id,
        })
        .collect()
}

/// `logs\bolt-on-selfcheck.log` under the LarpCity folder. The installed asset
/// root is `<Larp>\mods\BoltOn`, so go up two folders for the real log path.
pub fn log_path(root: Option<&Path>) -> PathBuf {
    if let Some(explicit) =
        std::env::var_os("BOLT_ON_SELFCHECK_LOG").filter(|value| !value.is_empty())
    {
        return PathBuf::from(explicit);
    }
    if let Some(root) = root {
        let is_bolt_on = root
            .file_name()
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case("BoltOn"))
            .unwrap_or(false);
        let parent_is_mods = root
            .parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().eq_ignore_ascii_case("mods"))
            .unwrap_or(false);
        if is_bolt_on && parent_is_mods {
            if let Some(larp_root) = root.parent().and_then(|parent| parent.parent()) {
                return larp_root.join("logs").join(SELFCHECK_LOG_FILE);
            }
        }
        return root.join("logs").join(SELFCHECK_LOG_FILE);
    }
    PathBuf::from("logs").join(SELFCHECK_LOG_FILE)
}

/// Append-only self-check log file. Each block is flushed at once.
pub struct SelfCheckLog {
    path: PathBuf,
    file: File,
    bytes: u64,
    pub write_error: Option<String>,
}

impl SelfCheckLog {
    pub fn create(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self {
            path,
            file,
            bytes: 0,
            write_error: None,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn line(&mut self, text: &str) {
        if self.write_error.is_some() {
            return;
        }
        let needed = text.len() as u64 + 1;
        if self.bytes.saturating_add(needed) > crate::log::MAX_LOG_BYTES {
            self.write_error = Some("self-check log size cap reached".to_string());
            return;
        }
        let result = crate::log::with_lock(|| writeln!(self.file, "{text}"));
        match result {
            Ok(()) => self.bytes = self.bytes.saturating_add(needed),
            Err(error) => self.write_error = Some(error.to_string()),
        }
    }

    pub fn block(&mut self, step: usize, title: &str, lines: &[String]) {
        if self.write_error.is_some() {
            return;
        }
        self.line("");
        self.line(&format!("--- step {step}: {title} ---"));
        for line in lines {
            self.line(line);
        }
        let _ = crate::log::with_lock(|| self.file.flush());
    }
}

pub fn fmt3(values: [f32; 3]) -> String {
    format!("[{:.4}, {:.4}, {:.4}]", values[0], values[1], values[2])
}

pub fn fmt4(values: [f32; 4]) -> String {
    format!(
        "[{:.4}, {:.4}, {:.4}, {:.4}]",
        values[0], values[1], values[2], values[3]
    )
}

pub fn fmt_box(bounds: &GunBounds) -> String {
    format!(
        "min {} max {} size [{:.4}, {:.4}, {:.4}]",
        fmt3(bounds.min),
        fmt3(bounds.max),
        bounds.length(),
        bounds.height(),
        bounds.width()
    )
}

pub fn fmt_pose(pose: &GunPose) -> String {
    format!("position {}", fmt3(pose.position))
}

pub fn attach_error_text(error: AttachError) -> String {
    match error {
        AttachError::Missing(call) => format!("missing {call}"),
        AttachError::Code(code) => format!("code {code}"),
        AttachError::HandleOff => "handle path is off".to_string(),
    }
}

pub fn source_tag(source: crate::model_key::ModelChoiceSource) -> &'static str {
    use crate::model_key::ModelChoiceSource;
    match source {
        ModelChoiceSource::Table => "table",
        ModelChoiceSource::GeometryFallback => "closest game geometry",
        ModelChoiceSource::NameMatch => "name match",
    }
}

pub fn vec3_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selfcheck_log_stops_at_the_size_cap() {
        let path = std::env::temp_dir().join(format!(
            "bolt-on-selfcheck-cap-{}-{}.log",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut log = SelfCheckLog::create(path.clone()).unwrap();
        log.line(&"x".repeat(crate::log::MAX_LOG_BYTES as usize));
        log.line("second line must be refused");
        assert!(log.write_error.is_some(), "cap did not stop the write");
        let size = fs::metadata(&path).unwrap().len();
        assert!(
            size <= crate::log::MAX_LOG_BYTES,
            "self-check log wrote {size} bytes over the cap"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn selfcheck_log_never_writes_past_the_size_cap() {
        let path = std::env::temp_dir().join(format!(
            "bolt-on-selfcheck-cap-many-{}-{}.log",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut log = SelfCheckLog::create(path.clone()).unwrap();
        let chunk = "x".repeat(1024);
        let lines = crate::log::MAX_LOG_BYTES as usize / 1024 + 4;
        for _ in 0..lines {
            log.line(&chunk);
        }
        assert!(log.write_error.is_some(), "cap did not stop the writes");
        let size = fs::metadata(&path).unwrap().len();
        assert!(
            size <= crate::log::MAX_LOG_BYTES,
            "self-check log wrote {size} bytes over the cap"
        );
        let _ = std::fs::remove_file(path);
    }
}
