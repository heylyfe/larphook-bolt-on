//! WAV loading and shot/reload sound selection.
//!
//! The 12 layered shot files in `assets/sounds/` are the default. If a
//! `SideArmSounds` or `PistolReloads` folder is present (the extra assets Nate
//! sent), its WAV files are used for shots or reloads instead. Missing or bad
//! files are warnings; the mod stays quiet for that sound.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WavInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits: u16,
    pub data_bytes: u32,
}

fn read_u16(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Check the RIFF/WAVE header and the fmt/data chunks. Only 16-bit PCM WAV is
/// accepted, which is what all shipped assets are.
pub fn validate_wav(path: &Path) -> Result<WavInfo, String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    if data.len() < 44 {
        return Err("file is too short for a WAV".to_string());
    }
    if &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }
    let mut at = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data_bytes: Option<u32> = None;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size = read_u32(&data, at + 4).ok_or_else(|| "bad chunk header".to_string())? as usize;
        let body = at + 8;
        if id == b"fmt " {
            if size < 16 || body + 16 > data.len() {
                return Err("fmt chunk is too short".to_string());
            }
            let format = read_u16(&data, body).ok_or_else(|| "bad fmt chunk".to_string())?;
            let channels = read_u16(&data, body + 2).ok_or_else(|| "bad fmt chunk".to_string())?;
            let rate = read_u32(&data, body + 4).ok_or_else(|| "bad fmt chunk".to_string())?;
            let bits = read_u16(&data, body + 14).ok_or_else(|| "bad fmt chunk".to_string())?;
            if format != 1 {
                return Err(format!("not PCM format ({format})"));
            }
            fmt = Some((format, channels, rate, bits));
        } else if id == b"data" {
            if size == 0 {
                return Err("data chunk is empty".to_string());
            }
            if body.checked_add(size).map(|end| end <= data.len()).unwrap_or(false) {
                data_bytes = Some(size as u32);
            } else {
                return Err("data chunk runs past the file".to_string());
            }
        }
        let advance = 8usize.saturating_add(size).saturating_add(size & 1);
        if advance == 0 || at + advance > data.len() {
            break;
        }
        at += advance;
    }
    let Some((_, channels, sample_rate, bits)) = fmt else {
        return Err("no fmt chunk".to_string());
    };
    let Some(data_bytes) = data_bytes else {
        return Err("no data chunk".to_string());
    };
    if channels == 0 || channels > 8 {
        return Err(format!("bad channel count {channels}"));
    }
    if sample_rate < 8000 || sample_rate > 192_000 {
        return Err(format!("bad sample rate {sample_rate}"));
    }
    if bits != 16 {
        return Err(format!("only 16-bit PCM is supported (got {bits})"));
    }
    Ok(WavInfo {
        channels,
        sample_rate,
        bits,
        data_bytes,
    })
}

fn is_wav(path: &Path) -> bool {
    path.extension()
        .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("wav"))
        .unwrap_or(false)
}

fn wav_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_wav(path))
        .collect();
    out.sort();
    out
}

fn find_named_dirs(base: &Path, target_lower: &str, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    children.sort();
    for path in children {
        if !path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if name == ".git" || name == "target" || name == "node_modules" {
            continue;
        }
        if name == target_lower {
            out.push(path.clone());
            continue;
        }
        if depth > 1 {
            find_named_dirs(&path, target_lower, depth - 1, out);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SoundBank {
    /// Shot case (plain, suppressed, compensated, long-barrel) -> files.
    pub cases: BTreeMap<String, Vec<PathBuf>>,
    /// Optional extra shot WAVs from a SideArmSounds folder.
    pub sidearm: Vec<PathBuf>,
    /// Reload WAVs from a PistolReloads folder or assets/sounds/reload*.wav.
    pub reloads: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

impl SoundBank {
    pub fn load(root: &Path, dll_dir: Option<&Path>) -> SoundBank {
        let mut bank = SoundBank::default();
        let sounds_dir = root.join("assets").join("sounds");
        if sounds_dir.is_dir() {
            for path in wav_files(&sounds_dir) {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let stem = name.trim_end_matches(".wav").trim_end_matches(".WAV");
                if let Some(rest) = stem.strip_prefix("shot.") {
                    if let Some((case_id, variant)) = rest.rsplit_once('.') {
                        if variant.parse::<u32>().is_ok() && !case_id.is_empty() {
                            match validate_wav(&path) {
                                Ok(_) => {
                                    bank.cases
                                        .entry(case_id.to_string())
                                        .or_default()
                                        .push(path.clone());
                                }
                                Err(why) => bank
                                    .warnings
                                    .push(format!("{}: {why}", path.display())),
                            }
                            continue;
                        }
                    }
                }
                if name.to_ascii_lowercase().starts_with("reload") {
                    match validate_wav(&path) {
                        Ok(_) => bank.reloads.push(path.clone()),
                        Err(why) => bank
                            .warnings
                            .push(format!("{}: {why}", path.display())),
                    }
                }
            }
        }

        let mut sidearm_dirs = Vec::new();
        let mut reload_dirs = Vec::new();
        find_named_dirs(root, "sidearmsounds", 4, &mut sidearm_dirs);
        find_named_dirs(root, "pistolreloads", 4, &mut reload_dirs);
        if let Some(dir) = dll_dir {
            find_named_dirs(dir, "sidearmsounds", 3, &mut sidearm_dirs);
            find_named_dirs(dir, "pistolreloads", 3, &mut reload_dirs);
        }
        sidearm_dirs.sort();
        sidearm_dirs.dedup();
        reload_dirs.sort();
        reload_dirs.dedup();

        for dir in sidearm_dirs {
            let files = wav_files(&dir);
            let mut good = 0usize;
            for path in files {
                match validate_wav(&path) {
                    Ok(_) => {
                        bank.sidearm.push(path);
                        good += 1;
                    }
                    Err(why) => bank
                        .warnings
                        .push(format!("{}: {why}", path.display())),
                }
            }
            if good == 0 {
                bank.warnings.push(format!(
                    "{}: no valid WAV files; using the layered shot files",
                    dir.display()
                ));
            }
        }
        for dir in reload_dirs {
            let files = wav_files(&dir);
            let mut good = 0usize;
            for path in files {
                match validate_wav(&path) {
                    Ok(_) => {
                        bank.reloads.push(path);
                        good += 1;
                    }
                    Err(why) => bank
                        .warnings
                        .push(format!("{}: {why}", path.display())),
                }
            }
            if good == 0 {
                bank.warnings.push(format!(
                    "{}: no valid WAV files; reload sound is silent",
                    dir.display()
                ));
            }
        }
        bank.reloads.sort();
        bank.reloads.dedup();
        bank
    }

    pub fn shot_file_count(&self) -> usize {
        self.cases.values().map(|files| files.len()).sum()
    }

    /// Pick a shot file for a case and a 1-based take number. SideArmSounds
    /// files, when present, replace the layered cases and cycle in order.
    pub fn shot_path(&self, case_id: &str, variant: usize) -> Option<PathBuf> {
        if !self.sidearm.is_empty() {
            let index = (variant.max(1) - 1) % self.sidearm.len();
            return Some(self.sidearm[index].clone());
        }
        let files = self.cases.get(case_id)?.as_slice();
        if files.is_empty() {
            return None;
        }
        let index = (variant.max(1) - 1) % files.len();
        Some(files[index].clone())
    }

    /// Pick a reload file by 1-based take number.
    pub fn reload_path(&self, variant: usize) -> Option<PathBuf> {
        if self.reloads.is_empty() {
            return None;
        }
        let index = (variant.max(1) - 1) % self.reloads.len();
        Some(self.reloads[index].clone())
    }
}

/// The shot case for a loadout: the first rule wins, same order as `main.lua`.
pub fn shot_case(items: &BTreeMap<String, String>) -> &'static str {
    if let Some(muzzle) = items.get("muzzle") {
        if muzzle == "muzzle.suppressor" || muzzle == "muzzle.oilcan" {
            return "suppressed";
        }
        if muzzle == "muzzle.compensator" || muzzle == "muzzle.brake" {
            return "compensated";
        }
    }
    if let Some(barrel) = items.get("barrel") {
        if barrel == "barrel.long" {
            return "long-barrel";
        }
    }
    "plain"
}
