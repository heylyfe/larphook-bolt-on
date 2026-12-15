// SPDX-License-Identifier: GPL-3.0-or-later
//! Shot and reload sounds built from two base WAVs.
//!
//! The package ships `assets/sounds/base/shot.wav` and
//! `assets/sounds/base/reload.wav`. At load time Rust applies the small filter
//! table below and writes one plain 16-bit PCM WAV per attachment case into
//! `assets/sounds/generated/`. The existing playback code reads those files.
//! No AI, no new recordings and no extra crate are used.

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

fn wav_chunks(data: &[u8]) -> Result<(WavInfo, usize, usize), String> {
    if data.len() < 44 {
        return Err("file is too short for a WAV".to_string());
    }
    if &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_string());
    }
    let mut at = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data_at = 0usize;
    let mut data_bytes: Option<u32> = None;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size = read_u32(data, at + 4).ok_or_else(|| "bad chunk header".to_string())? as usize;
        let body = at + 8;
        if id == b"fmt " {
            if size < 16 || body + 16 > data.len() {
                return Err("fmt chunk is too short".to_string());
            }
            let format = read_u16(data, body).ok_or_else(|| "bad fmt chunk".to_string())?;
            let channels = read_u16(data, body + 2).ok_or_else(|| "bad fmt chunk".to_string())?;
            let rate = read_u32(data, body + 4).ok_or_else(|| "bad fmt chunk".to_string())?;
            let bits = read_u16(data, body + 14).ok_or_else(|| "bad fmt chunk".to_string())?;
            if format != 1 {
                return Err(format!("not PCM format ({format})"));
            }
            fmt = Some((format, channels, rate, bits));
        } else if id == b"data" {
            if size == 0 {
                return Err("data chunk is empty".to_string());
            }
            if body.checked_add(size).map(|end| end <= data.len()).unwrap_or(false) {
                data_at = body;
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
    Ok((
        WavInfo {
            channels,
            sample_rate,
            bits,
            data_bytes,
        },
        data_at,
        data_bytes as usize,
    ))
}

/// Check the RIFF/WAVE header and the fmt/data chunks. Only 16-bit PCM WAV is
/// accepted, which is what the base files are.
pub fn validate_wav(path: &Path) -> Result<WavInfo, String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    wav_chunks(&data).map(|(info, _, _)| info)
}

fn read_wav_samples(path: &Path) -> Result<(WavInfo, Vec<f32>), String> {
    let data = fs::read(path).map_err(|error| format!("read failed: {error}"))?;
    let (info, at, bytes) = wav_chunks(&data)?;
    let channels = info.channels as usize;
    let mut samples = Vec::with_capacity(bytes / 2 / channels);
    for frame in data[at..at + bytes].chunks_exact(2 * channels) {
        let mut sum = 0.0f32;
        for channel in 0..channels {
            let offset = channel * 2;
            let value = i16::from_le_bytes([frame[offset], frame[offset + 1]]);
            sum += value as f32 / 32768.0;
        }
        samples.push(sum / channels as f32);
    }
    Ok((info, samples))
}

fn write_wav(path: &Path, samples: &[f32], sample_rate: u32) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("create folder failed: {error}"))?;
    }
    let data_bytes = (samples.len() * 2) as u32;
    let mut data = Vec::with_capacity(44 + data_bytes as usize);
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    data.extend_from_slice(b"WAVE");
    data.extend_from_slice(b"fmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&sample_rate.to_le_bytes());
    data.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        data.extend_from_slice(&value.to_le_bytes());
    }
    fs::write(path, data).map_err(|error| format!("write failed: {error}"))
}

/// One row of the plain filter table. `part` is the id in `config.toml`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSpec {
    pub part: &'static str,
    pub case_id: &'static str,
    pub low_pass_hz: Option<f32>,
    pub high_pass_hz: Option<f32>,
    pub gain: f32,
    /// Extra soft tail in seconds, built from the filtered shot.
    pub tail: f32,
}

/// The only place a new attachment sound is added. Keep the order: the first
/// fitted part in this list wins when a loadout has more than one.
pub const FILTER_TABLE: &[FilterSpec] = &[
    FilterSpec {
        part: "muzzle.suppressor",
        case_id: "suppressed",
        low_pass_hz: Some(1200.0),
        high_pass_hz: None,
        gain: 0.85,
        tail: 0.30,
    },
    FilterSpec {
        part: "muzzle.oilcan",
        case_id: "oilcan",
        low_pass_hz: Some(800.0),
        high_pass_hz: None,
        gain: 0.70,
        tail: 0.35,
    },
    FilterSpec {
        part: "muzzle.brake",
        case_id: "brake",
        low_pass_hz: None,
        high_pass_hz: Some(1400.0),
        gain: 1.35,
        tail: 0.04,
    },
    FilterSpec {
        part: "muzzle.compensator",
        case_id: "compensated",
        low_pass_hz: None,
        high_pass_hz: Some(900.0),
        gain: 1.18,
        tail: 0.06,
    },
    FilterSpec {
        part: "muzzle.flashhider",
        case_id: "hider",
        low_pass_hz: Some(3800.0),
        high_pass_hz: Some(500.0),
        gain: 1.05,
        tail: 0.02,
    },
    FilterSpec {
        part: "barrel.long",
        case_id: "long-barrel",
        low_pass_hz: Some(2500.0),
        high_pass_hz: None,
        gain: 1.05,
        tail: 0.22,
    },
    FilterSpec {
        part: "barrel.short",
        case_id: "short-barrel",
        low_pass_hz: None,
        high_pass_hz: Some(700.0),
        gain: 1.16,
        tail: 0.03,
    },
    FilterSpec {
        part: "barrel.heavy",
        case_id: "heavy-barrel",
        low_pass_hz: Some(3000.0),
        high_pass_hz: None,
        gain: 1.0,
        tail: 0.10,
    },
    FilterSpec {
        part: "barrel.light",
        case_id: "light-barrel",
        low_pass_hz: None,
        high_pass_hz: Some(1100.0),
        gain: 1.08,
        tail: 0.0,
    },
    FilterSpec {
        part: "barrel.match",
        case_id: "match-barrel",
        low_pass_hz: Some(5000.0),
        high_pass_hz: Some(400.0),
        gain: 1.0,
        tail: 0.04,
    },
];

pub fn filter_for_part(part: &str) -> Option<&'static FilterSpec> {
    FILTER_TABLE.iter().find(|spec| spec.part == part)
}

fn low_pass(samples: &[f32], cutoff: f32, rate: f32) -> Vec<f32> {
    let dt = 1.0 / rate;
    let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff.max(1.0));
    let alpha = dt / (rc + dt);
    let mut out = Vec::with_capacity(samples.len());
    let mut previous = 0.0f32;
    for &sample in samples {
        previous += alpha * (sample - previous);
        out.push(previous);
    }
    out
}

fn high_pass(samples: &[f32], cutoff: f32, rate: f32) -> Vec<f32> {
    let dt = 1.0 / rate;
    let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff.max(1.0));
    let alpha = rc / (rc + dt);
    let mut out = Vec::with_capacity(samples.len());
    let mut previous_out = 0.0f32;
    let mut previous_in = 0.0f32;
    for &sample in samples {
        previous_out = alpha * (previous_out + sample - previous_in);
        previous_in = sample;
        out.push(previous_out);
    }
    out
}

/// Apply one table row to base samples. Low-pass darkens, high-pass brightens,
/// gain sets the level, and the tail adds a quiet decay built from the shot.
pub fn apply_filter(samples: &[f32], spec: &FilterSpec, sample_rate: u32) -> Vec<f32> {
    let rate = sample_rate as f32;
    let mut out = samples.to_vec();
    if let Some(cutoff) = spec.high_pass_hz {
        out = high_pass(&out, cutoff, rate);
    }
    if let Some(cutoff) = spec.low_pass_hz {
        out = low_pass(&out, cutoff, rate);
    }
    for sample in &mut out {
        *sample = (*sample * spec.gain).clamp(-1.0, 1.0);
    }
    let tail_samples = (spec.tail.max(0.0) * rate).round() as usize;
    if tail_samples > 0 && !out.is_empty() {
        let source = out.clone();
        let span = source.len().min(tail_samples.max(1));
        let start = source.len() - span;
        for index in 0..tail_samples {
            let decay = (-4.0 * index as f32 / tail_samples as f32).exp();
            let sample = source[start + index % span] * 0.35 * decay;
            out.push(sample.clamp(-1.0, 1.0));
        }
    }
    out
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
    /// Attachment case -> one generated WAV file.
    pub cases: BTreeMap<String, Vec<PathBuf>>,
    /// Optional extra shot WAVs from a SideArmSounds folder.
    pub sidearm: Vec<PathBuf>,
    /// Optional reload WAVs from a PistolReloads folder.
    pub reloads: Vec<PathBuf>,
    /// The shipped base reload, used when no PistolReloads override exists.
    pub reload_base: Option<PathBuf>,
    pub warnings: Vec<String>,
}

impl SoundBank {
    pub fn load(root: &Path, dll_dir: Option<&Path>) -> SoundBank {
        let mut bank = SoundBank::default();
        let sounds_dir = root.join("assets").join("sounds");
        let base_dir = sounds_dir.join("base");
        let base_shot = base_dir.join("shot.wav");
        let base_reload = base_dir.join("reload.wav");

        if base_shot.is_file() {
            match read_wav_samples(&base_shot) {
                Ok((info, samples)) => {
                    let generated = sounds_dir.join("generated");
                    for spec in FILTER_TABLE {
                        if bank.cases.contains_key(spec.case_id) {
                            continue;
                        }
                        let path = generated.join(format!("{}.wav", spec.case_id));
                        let filtered = apply_filter(&samples, spec, info.sample_rate);
                        match write_wav(&path, &filtered, info.sample_rate) {
                            Ok(()) => {
                                bank.cases
                                    .entry(spec.case_id.to_string())
                                    .or_default()
                                    .push(path);
                            }
                            Err(why) => bank
                                .warnings
                                .push(format!("{}: {why}", path.display())),
                        }
                    }
                }
                Err(why) => bank
                    .warnings
                    .push(format!("{}: {why}", base_shot.display())),
            }
        } else {
            bank.warnings.push(format!(
                "{}: base shot missing; shot sounds are silent",
                base_shot.display()
            ));
        }

        if base_reload.is_file() {
            match validate_wav(&base_reload) {
                Ok(_) => bank.reload_base = Some(base_reload),
                Err(why) => bank
                    .warnings
                    .push(format!("{}: {why}", base_reload.display())),
            }
        } else {
            bank.warnings.push(format!(
                "{}: base reload missing; reload sound is silent",
                base_reload.display()
            ));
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
                    "{}: no valid WAV files; using the base shot",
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
                    "{}: no valid WAV files; using the base reload",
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
    /// files, when present, replace the generated cases and cycle in order.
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

    /// Pick a reload file by 1-based take number. A PistolReloads override
    /// wins; otherwise the one shipped base reload is used.
    pub fn reload_path(&self, variant: usize) -> Option<PathBuf> {
        if !self.reloads.is_empty() {
            let index = (variant.max(1) - 1) % self.reloads.len();
            return Some(self.reloads[index].clone());
        }
        self.reload_base.clone()
    }
}

/// The shot case for a loadout: the first fitted part in the filter table wins.
pub fn shot_case(items: &BTreeMap<String, String>) -> &'static str {
    for spec in FILTER_TABLE {
        if items.values().any(|item| item == spec.part) {
            return spec.case_id;
        }
    }
    "plain"
}
