// SPDX-License-Identifier: GPL-3.0-or-later
//! Shot and reload sounds built from two base WAVs.
//!
//! The package ships `assets/sounds/base/shot.wav` and
//! `assets/sounds/base/reload.wav`. At load time Rust builds every attachment
//! case from three layers, or from the reload for magazines, and writes one
//! plain 16-bit PCM WAV per case into `assets/sounds/generated/`. The existing
//! playback code reads those files. No AI, no new recordings and no extra crate
//! are used.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model_key::model_key64;

/// Peak ceiling for every generated sound, in dBFS.
pub const PEAK_CEILING_DB: f32 = -1.0;
/// Stock recorded shot and reload clips peak at -6.02 dBFS (half scale).
/// Attachment variants may peak lower or higher to follow the loudness rule.
pub const RECORDED_CLIP_PEAK: i16 = 16384;
/// Samples at or below -20 dB below the clip's own peak count as edge silence.
pub const RECORDED_CLIP_TRIM_RATIO: f64 = 0.1;
/// 2 ms of audio kept before the first audible frame.
pub const RECORDED_CLIP_PAD_FRAMES: usize = 88;
/// 5 ms linear fade-out over the tail after the last audible frame.
pub const RECORDED_CLIP_FADE_FRAMES: usize = 220;
/// Full recorded-clip sample rate.
pub const CLIP_RATE_FULL: u32 = 44_100;
/// Hard sample-rate floor for every sharp-crack clip and every non-dull clip.
pub const CLIP_RATE_MIN_CRACK: u32 = 32_000;
/// Sample rate for dull variants whose content above 10 kHz is negligible.
pub const CLIP_RATE_DULL: u32 = 22_050;
/// Variant suffixes whose clips are recorded dark enough to try 22.05 kHz.
pub const DULL_CLIP_VARIANTS: &[&str] = &["suppressor", "oilcan", "long-barrel", "heavy-barrel"];
/// A dull variant goes to 22.05 kHz only when at most this share of its energy
/// (percent) is above 10 kHz.
pub const CLIP_RATE_DULL_MAX_PERCENT: f64 = 0.05;
/// Any clip with more than this share of its energy (percent) above 15 kHz
/// keeps the full 44.1 kHz rate.
pub const CLIP_RATE_BRIGHT_CUTOFF_PERCENT: f64 = 0.50;
/// End fade for every generated sound, in seconds.
pub const END_FADE_SECONDS: f32 = 0.010;
/// The band used to measure the mechanical action click.
pub const CLICK_LOW_HZ: f32 = 1000.0;
pub const CLICK_HIGH_HZ: f32 = 2500.0;

/// Gun id -> clip file stem, the same names as `assets/guns/guns.json`.
/// Clip files are named by the gun's display name, not its id; `*` in display
/// names is written as `-star` so every filename works on Windows.
pub const GUN_CLIP_NAMES: &[(&str, &str)] = &[
    ("scorpio-nipper-38", "Scorpio Nipper .38"),
    ("girardi-es9", "Girardi ES9"),
    ("klose-k17", "Klose K17"),
    ("duke-1922", "Duke 1922"),
    ("klose-k17-mcd", "Klose K17 MCD"),
    ("schlamm-drx", "Schlamm DRX"),
    ("fairview-kalinga-50", "Fairview Kalinga .50"),
    ("girardi-es18", "Girardi ES18"),
    ("arras-flasher", "Arras Flasher"),
    ("generic-pistol", "Pistol*"),
    ("wortham-wcr1", "Wortham WCR1"),
    ("hawk-little-38", "Hawk & Little .38"),
    ("duke-mustang-357", "Duke Mustang .357"),
    ("scorpio-akulus", "Scorpio Akulus"),
    ("hawk-little-morgan", "Hawk & Little Morgan"),
    ("wortham-w-10", "Wortham W-10"),
    ("zhang-wu-type-9", "Zhang Wu Type 9"),
    ("deever-tech-dsg", "Deever Tech DSG"),
    ("adb-pd-90", "AdB PD-90"),
    ("bzi-vatra", "BZI Vatra"),
    ("schlamm-dw-9", "Schlamm DW-9"),
    ("vom-feuer-vf5", "Vom Feuer VF5"),
    ("vom-feuer-vf5c", "Vom Feuer VF5C"),
    ("duke-556", "Duke 556"),
    ("kozlov-kz-59", "Kozlov KZ-59"),
    ("hawk-little-mediator", "Hawk & Little Mediator"),
    ("wortham-w-14", "Wortham W-14"),
    ("hillinger-m306", "Hillinger M306"),
    ("adb-fra", "AdB FRA"),
    ("generic-assault-rifle", "Assault Rifle*"),
    ("hillinger-heathen", "Hillinger Heathen"),
    ("hillinger-m306-tmr", "Hillinger M306 TMR"),
    ("kozlov-hind", "Kozlov Hind"),
    ("vom-feuer-vf-g1", "Vom Feuer VF-G1"),
    ("wortham-w-22", "Wortham W-22"),
    ("fortune-son-moreland-850", "Fortune & Son Moreland 850"),
    ("fortune-son-gorse-425", "Fortune & Son Gorse 425"),
    ("shrewsbury-drifter", "Shrewsbury Drifter"),
    ("shrewsbury-hobo", "Shrewsbury Hobo"),
    ("girardi-az1200", "Girardi AZ1200"),
    ("girardi-super400", "Girardi Super400"),
    ("girardi-verro", "Girardi Verro"),
    ("goodwin-comshot-12", "Goodwin Comshot 12"),
    ("kozlov-kvga-12", "Kozlov KVGA-12"),
    ("mason-keen-longshot", "Mason & Keen Longshot"),
    ("mason-keen-shortstraw", "Mason & Keen Shortstraw"),
    ("generic-shotgun", "Shotgun*"),
    ("fortune-son-laird-350", "Fortune & Son Laird 350"),
    ("fairview-ff-50", "Fairview FF-50"),
    ("fairview-ff-sr", "Fairview FF-SR"),
    ("shrewsbury-sm-69", "Shrewsbury SM-69"),
    ("shrewsbury-sms-01", "Shrewsbury SMS-01"),
    ("adb-m350", "AdB M350"),
    ("goodwin-lmg-6", "Goodwin LMG 6"),
    ("arras-bullhead", "Arras Bullhead"),
    ("deever-tech-glr40", "Deever Tech GLR40"),
    ("hauners-h-at", "Hauners H-AT"),
    ("hillinger-boomer", "Hillinger Boomer"),
    ("coil-shocker", "Coil Shocker"),
];

/// Trim edge silence relative to each clip's own peak, apply a short end fade,
/// then normalize the clip to the common peak of -6.02 dBFS. The format stays
/// mono 16-bit PCM; only silent edges and the quietest tail are removed.
pub fn trim_and_normalize_clip(samples: &mut Vec<i16>) -> bool {
    if samples.is_empty() {
        return false;
    }
    let peak = samples.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
    if peak == 0 {
        return false;
    }
    let floor = peak as f64 * RECORDED_CLIP_TRIM_RATIO;
    let first = samples
        .iter()
        .position(|&s| (s as i32).abs() as f64 > floor)
        .unwrap_or(0);
    let last = samples
        .iter()
        .rposition(|&s| (s as i32).abs() as f64 > floor)
        .unwrap_or(samples.len().saturating_sub(1));
    let start = first.saturating_sub(RECORDED_CLIP_PAD_FRAMES);
    let end = (last + 1 + RECORDED_CLIP_FADE_FRAMES).min(samples.len());
    let mut kept: Vec<i16> = samples[start..end].to_vec();
    // Fade only the tail after the last audible frame, so the fade cannot
    // move the end inward and leave a long quiet tail behind it.
    let tail = end.saturating_sub(last + 1);
    if tail > 1 {
        let base = kept.len() - tail;
        let denom = (tail - 1) as i32;
        for (index, sample) in kept[base..].iter_mut().enumerate() {
            let numerator = (tail - 1 - index) as i32;
            *sample = ((*sample as i32) * numerator / denom) as i16;
        }
    }
    let peak = kept.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
    if peak > 0 {
        let target = RECORDED_CLIP_PEAK as i32;
        for sample in &mut kept {
            let scaled = (*sample as f64) * (target as f64) / (peak as f64);
            *sample = (scaled.round() as i32).clamp(-32768, 32767) as i16;
        }
    }
    *samples = kept;
    true
}

/// True for the four recorded variant families that are deliberately dark
/// (suppressed, oil-can, long barrel and heavy barrel). Only these can settle
/// at 22.05 kHz, and only when their own measured high band is negligible.
pub fn is_dull_clip_variant(suffix: &str) -> bool {
    DULL_CLIP_VARIANTS.contains(&suffix)
}

pub fn gun_name_for_id(id: &str) -> Option<&'static str> {
    GUN_CLIP_NAMES
        .iter()
        .find(|(gun_id, _)| *gun_id == id)
        .map(|(_, name)| *name)
}

/// Windows-safe clip filename stem for a display name.
pub fn gun_clip_file_stem(name: &str) -> String {
    name.replace('*', "-star")
}

fn gun_id_for_name(name: &str) -> Option<&'static str> {
    GUN_CLIP_NAMES
        .iter()
        .find(|(_, gun_name)| {
            *gun_name == name || gun_clip_file_stem(gun_name).as_str() == name
        })
        .map(|(gun_id, _)| *gun_id)
}

/// Gun id -> the gun's root model name in the game (GTA VI weapon data).
/// Several variants share one root model; those are kept and never guessed
/// from the model key alone.
pub const GUN_MODEL_NAMES: &[(&str, &str)] = &[
    ("scorpio-nipper-38", "w_pi_scorpio_01"),
    ("girardi-es9", "w_pi_girardi_01"),
    ("klose-k17", "w_pi_klose_01"),
    ("duke-1922", "w_pi_duke_01"),
    ("klose-k17-mcd", "w_pi_klose_01"),
    ("schlamm-drx", "w_pi_schlamm_01"),
    ("fairview-kalinga-50", "w_pi_fairview_01"),
    ("girardi-es18", "w_pi_girardi_01"),
    ("arras-flasher", "w_lr_flaregun_01"),
    ("wortham-wcr1", "w_rv_wortham_01"),
    ("hawk-little-38", "w_rv_hawklittle_01"),
    ("duke-mustang-357", "w_rv_duke_01"),
    ("scorpio-akulus", "w_rv_scorpio_01"),
    ("hawk-little-morgan", "w_rv_hawklittle_02"),
    ("wortham-w-10", "w_smg_wortham_01"),
    ("zhang-wu-type-9", "w_smg_zhangwu_01"),
    ("deever-tech-dsg", "w_smg_deever_01"),
    ("adb-pd-90", "w_smg_adb_01"),
    ("bzi-vatra", "w_smg_bzi_01"),
    ("schlamm-dw-9", "w_smg_schlamm_01"),
    ("vom-feuer-vf5", "w_smg_vomfeuer_01"),
    ("vom-feuer-vf5c", "w_smg_vomfeuer_01"),
    ("duke-556", "w_ar_duke_01"),
    ("kozlov-kz-59", "w_ar_kozlov_01"),
    ("hawk-little-mediator", "w_tr_hawklittle_01"),
    ("wortham-w-14", "w_tr_wortham_02"),
    ("hillinger-m306", "w_tr_hillinger_01"),
    ("adb-fra", "w_ar_adb_01"),
    ("hillinger-heathen", "w_ar_hillinger_01"),
    ("hillinger-m306-tmr", "w_tr_hillinger_01"),
    ("kozlov-hind", "w_ar_kozlov_01"),
    ("vom-feuer-vf-g1", "w_ar_vomfeuer_01"),
    ("wortham-w-22", "w_tr_wortham_01"),
    ("fortune-son-moreland-850", "w_sg_fortune_01"),
    ("fortune-son-gorse-425", "w_sg_fortune_01"),
    ("shrewsbury-drifter", "w_sg_shrewsbury_01"),
    ("shrewsbury-hobo", "w_sg_shrewsbury_01"),
    ("girardi-az1200", "w_sg_girardi_01"),
    ("girardi-super400", "w_sg_girardi_01"),
    ("girardi-verro", "w_sg_girardi_01"),
    ("goodwin-comshot-12", "w_sg_goodwin_01"),
    ("kozlov-kvga-12", "w_sg_kozlov_01"),
    ("mason-keen-longshot", "w_sg_masonkeen_01"),
    ("mason-keen-shortstraw", "w_sg_masonkeen_01"),
    ("fortune-son-laird-350", "w_sr_fortune_01"),
    ("fairview-ff-50", "w_sr_fairview_02"),
    ("fairview-ff-sr", "w_sr_fairview_01"),
    ("shrewsbury-sm-69", "w_sr_shrewsbury_01"),
    ("shrewsbury-sms-01", "w_sr_shrewsbury_01"),
    ("adb-m350", "w_mg_adb_01"),
    ("goodwin-lmg-6", "w_mg_goodwin_01"),
    ("arras-bullhead", "w_lr_speargun"),
    ("deever-tech-glr40", "w_lr_deever_01"),
    ("hauners-h-at", "w_lr_hauners_01"),
    ("hillinger-boomer", "w_lr_hillinger_01"),
    ("coil-shocker", "w_pi_shocker"),
];

/// Gun id -> the game's weapon hash (`WEAPONSPEC_*` hash). Exact matches only.
pub const GUN_WEAPON_HASHES: &[(&str, u32)] = &[
    ("scorpio-nipper-38", 0xA0F6D6A7),
    ("girardi-es9", 0x362C337E),
    ("klose-k17", 0x5875B5DC),
    ("duke-1922", 0x63701876),
    ("klose-k17-mcd", 0x58A6DAA2),
    ("schlamm-drx", 0x9FCAD864),
    ("fairview-kalinga-50", 0x29EB8AE0),
    ("girardi-es18", 0xB46F4EFE),
    ("arras-flasher", 0xCECD88AB),
    ("generic-pistol", 0x7F0243FE),
    ("wortham-wcr1", 0x40C2BFB8),
    ("hawk-little-38", 0xB0942FB7),
    ("duke-mustang-357", 0x63900E61),
    ("scorpio-akulus", 0xA96D4140),
    ("hawk-little-morgan", 0x796A1F2A),
    ("wortham-w-10", 0x241C85A2),
    ("zhang-wu-type-9", 0x817F229B),
    ("deever-tech-dsg", 0x3B209582),
    ("adb-pd-90", 0x78F78BAD),
    ("bzi-vatra", 0x5EA6E528),
    ("schlamm-dw-9", 0x42A2194A),
    ("vom-feuer-vf5", 0x9B877501),
    ("vom-feuer-vf5c", 0xEDDA1BF8),
    ("duke-556", 0x298D4E30),
    ("kozlov-kz-59", 0x5DD5E66D),
    ("hawk-little-mediator", 0xE685E32F),
    ("wortham-w-14", 0x77080F3E),
    ("hillinger-m306", 0xACBF3E81),
    ("adb-fra", 0xD20C3144),
    ("generic-assault-rifle", 0xA13BCF8E),
    ("hillinger-heathen", 0x1CDD313E),
    ("hillinger-m306-tmr", 0xCF339C0D),
    ("kozlov-hind", 0x01B42DD9),
    ("vom-feuer-vf-g1", 0xB371B958),
    ("wortham-w-22", 0x5694B416),
    ("fortune-son-moreland-850", 0xF238661C),
    ("fortune-son-gorse-425", 0x73C0E6BD),
    ("shrewsbury-drifter", 0x3A7F4DE1),
    ("shrewsbury-hobo", 0xF6A49C8C),
    ("girardi-az1200", 0x2E40179C),
    ("girardi-super400", 0xA4C51AAE),
    ("girardi-verro", 0x218CBD7D),
    ("goodwin-comshot-12", 0x8A47693C),
    ("kozlov-kvga-12", 0x62315124),
    ("mason-keen-longshot", 0x6EE185AC),
    ("mason-keen-shortstraw", 0xDD26FA33),
    ("generic-shotgun", 0xE33BF980),
    ("fortune-son-laird-350", 0x13A8DC79),
    ("fairview-ff-50", 0xF6F083A9),
    ("fairview-ff-sr", 0x2F824957),
    ("shrewsbury-sm-69", 0x3DB03763),
    ("shrewsbury-sms-01", 0xC4E9D4ED),
    ("adb-m350", 0xD1882243),
    ("goodwin-lmg-6", 0xF2FB85F4),
    ("arras-bullhead", 0x9C7767FE),
    ("deever-tech-glr40", 0x7115D13A),
    ("hauners-h-at", 0x1FEF3CBD),
    ("hillinger-boomer", 0x9A605B86),
    ("coil-shocker", 0xF591E1D5),
];

fn normalize_gun_name(name: &str) -> &str {
    name.trim().trim_end_matches('*')
}

/// Match a game display name to one of the 59 gun ids, ignoring ASCII case
/// and the placeholder `*` on the three generic list names.
pub fn gun_id_for_game_name(name: &str) -> Option<&'static str> {
    let wanted = normalize_gun_name(name);
    if wanted.is_empty() {
        return None;
    }
    GUN_CLIP_NAMES
        .iter()
        .find(|(_, gun_name)| normalize_gun_name(gun_name).eq_ignore_ascii_case(wanted))
        .map(|(gun_id, _)| *gun_id)
}

pub fn gun_id_for_weapon_hash(hash: u32) -> Option<&'static str> {
    GUN_WEAPON_HASHES
        .iter()
        .find(|(_, candidate)| *candidate == hash)
        .map(|(gun_id, _)| *gun_id)
}

fn gun_ids_for_model_key(key: u64) -> Vec<&'static str> {
    let mut ids: Vec<&'static str> = Vec::new();
    for (gun_id, model) in GUN_MODEL_NAMES {
        if model_key64(model) == key && !ids.contains(gun_id) {
            ids.push(*gun_id);
        }
    }
    for (gun_id, name) in GUN_CLIP_NAMES {
        if (model_key64(name) == key || model_key64(gun_id) == key) && !ids.contains(gun_id) {
            ids.push(*gun_id);
        }
    }
    ids
}

/// Match a model key only when exactly one gun owns it. Shared model keys
/// return `None` so the mod never guesses the wrong variant.
pub fn gun_id_for_model_key(key: u64) -> Option<&'static str> {
    let ids = gun_ids_for_model_key(key);
    if ids.len() == 1 {
        Some(ids[0])
    } else {
        None
    }
}

/// Match the held gun from the best exact signal: config `[gun_ids]`, game
/// display name, exact weapon hash, or a unique model key. Ambiguous signals
/// return `None` and leave the recipe fallback in place.
pub fn match_gun_identity(
    game_name: Option<&str>,
    model_key: Option<u64>,
    weapon_id: Option<u32>,
    config_gun_ids: &BTreeMap<String, String>,
) -> Option<String> {
    if let Some(name) = game_name {
        let trimmed = name.trim();
        let wanted = normalize_gun_name(trimmed);
        if !wanted.is_empty() {
            for (config_name, gun_id) in config_gun_ids {
                if normalize_gun_name(config_name).eq_ignore_ascii_case(wanted)
                    && gun_name_for_id(gun_id).is_some()
                {
                    return Some(gun_id.clone());
                }
            }
            if let Some(gun_id) = gun_id_for_game_name(trimmed) {
                return Some(gun_id.to_string());
            }
        }
    }
    if let Some(hash) = weapon_id {
        if let Some(gun_id) = gun_id_for_weapon_hash(hash) {
            return Some(gun_id.to_string());
        }
    }
    if let Some(key) = model_key {
        if let Some(gun_id) = gun_id_for_model_key(key) {
            return Some(gun_id.to_string());
        }
    }
    None
}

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
    if !(8000..=192_000).contains(&sample_rate) {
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

/// Where a recipe starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Shot,
    Reload,
}

/// The third layer of a recipe: one unique element per part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Signature {
    SuppressorHiss {
        level_db: f32,
    },
    Oilcan {
        hiss_db: f32,
        peak_hz: f32,
        peak_db: f32,
        peak_tau: f32,
        echo1_ms: f32,
        echo1_gain: f32,
        echo2_ms: f32,
        echo2_gain: f32,
    },
    BrakeSlap {
        delay_ms: f32,
        gain: f32,
    },
    CompensatorCrack {
        level_db: f32,
    },
    FlashHiderAir {
        level_db: f32,
    },
    ChokeTight {
        level_db: f32,
    },
    LongBarrelEcho {
        delay_ms: f32,
        gain: f32,
    },
    ShortBarrelSnap {
        level_db: f32,
    },
    MatchBarrelTick {
        hz: f32,
        level_db: f32,
    },
    HeavyBarrelThump {
        hz: f32,
        level_db: f32,
    },
    LightBarrelAir {
        level_db: f32,
    },
    Magazine {
        clunk_hz: f32,
        clunk_tau: f32,
        clunk_db: f32,
        delay_ms: f32,
        rattle_db: Option<f32>,
        tick_hz: f32,
        tick_db: f32,
        tick_tau: f32,
    },
}

/// One row of the plain sound table. `part` is the id in `config.toml`.
///
/// Every shot recipe has three layers:
/// 1. body: the base shot, filtered and pitched;
/// 2. action: the base shot's short mechanical click, at `action_db`;
/// 3. signature: the unique element in `signature`.
///
/// Magazine recipes start from the base reload, then add a heavy low clunk,
/// a small part tick, and for the drum a metallic rattle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundSpec {
    pub part: &'static str,
    pub case_id: &'static str,
    /// Suffix of the recorded variant in `assets/attachment_sounds/`, if one exists.
    pub clip_variant: Option<&'static str>,
    pub source: SourceKind,
    /// Total output length in seconds. The base shot is 0.25 s and the base
    /// reload is 0.10 s; a recipe only lengthens or shortens it for its tail.
    pub seconds: f32,
    pub low_pass_hz: Option<f32>,
    pub low_pass_poles: u8,
    pub high_pass_hz: Option<f32>,
    pub high_pass_poles: u8,
    pub high_lift_hz: Option<f32>,
    pub high_lift_db: f32,
    pub body_gain_db: f32,
    pub pitch: f32,
    pub compress: bool,
    /// Mechanical click level for shot recipes, in dBFS peak.
    pub action_db: f32,
    pub signature: Signature,
    /// Loudness target relative to the base shot, in LU. Clamped to +-2 LU.
    pub loudness_offset_lu: f32,
}

const NONE: Option<f32> = None;
const NONE_U8: u8 = 0;

/// The only place a new attachment sound is added. Keep the order: the first
/// fitted part in this list wins when a loadout has more than one shot recipe.
pub const SOUND_TABLE: &[SoundSpec] = &[
    SoundSpec {
        part: "muzzle.suppressor",
        case_id: "suppressed",
        clip_variant: Some("suppressor"),
        source: SourceKind::Shot,
        seconds: 0.40,
        low_pass_hz: Some(700.0),
        low_pass_poles: 2,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: -5.0,
        pitch: 1.0,
        compress: false,
        action_db: -14.0,
        signature: Signature::SuppressorHiss { level_db: -30.0 },
        loudness_offset_lu: -0.8,
    },
    SoundSpec {
        part: "muzzle.oilcan",
        case_id: "oilcan",
        clip_variant: Some("oilcan"),
        source: SourceKind::Shot,
        seconds: 0.40,
        low_pass_hz: Some(700.0),
        low_pass_poles: 2,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: -5.0,
        pitch: 1.0,
        compress: false,
        action_db: -14.0,
        signature: Signature::Oilcan {
            hiss_db: -27.0,
            peak_hz: 1200.0,
            peak_db: -2.0,
            peak_tau: 0.025,
            echo1_ms: 35.0,
            echo1_gain: 0.20,
            echo2_ms: 70.0,
            echo2_gain: 0.12,
        },
        loudness_offset_lu: 0.7,
    },
    SoundSpec {
        part: "muzzle.brake",
        case_id: "brake",
        clip_variant: Some("brake"),
        source: SourceKind::Shot,
        seconds: 0.21,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: Some(120.0),
        high_pass_poles: 2,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 5.0,
        pitch: 1.0,
        compress: true,
        action_db: -14.0,
        signature: Signature::BrakeSlap {
            delay_ms: 20.0,
            gain: 0.30,
        },
        loudness_offset_lu: 0.0,
    },
    SoundSpec {
        part: "muzzle.compensator",
        case_id: "compensated",
        clip_variant: Some("compensator"),
        source: SourceKind::Shot,
        seconds: 0.17,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: Some(200.0),
        high_pass_poles: 3,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 2.0,
        pitch: 1.0,
        compress: false,
        action_db: -5.0,
        signature: Signature::CompensatorCrack { level_db: -1.0 },
        loudness_offset_lu: 0.2,
    },
    SoundSpec {
        part: "muzzle.flashhider",
        case_id: "hider",
        clip_variant: Some("flashhider"),
        source: SourceKind::Shot,
        seconds: 0.25,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: Some(2200.0),
        high_lift_db: 6.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: -10.0,
        signature: Signature::FlashHiderAir { level_db: -28.0 },
        loudness_offset_lu: 0.0,
    },
    SoundSpec {
        part: "muzzle.choke",
        case_id: "choke",
        clip_variant: Some("choke"),
        source: SourceKind::Shot,
        seconds: 0.24,
        low_pass_hz: Some(6000.0),
        low_pass_poles: 1,
        high_pass_hz: Some(160.0),
        high_pass_poles: 1,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 1.0,
        pitch: 1.15,
        compress: false,
        action_db: -9.0,
        signature: Signature::ChokeTight { level_db: -8.0 },
        loudness_offset_lu: 0.1,
    },
    SoundSpec {
        part: "barrel.long",
        case_id: "long-barrel",
        clip_variant: Some("long-barrel"),
        source: SourceKind::Shot,
        seconds: 0.36,
        low_pass_hz: Some(3000.0),
        low_pass_poles: 2,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 2.0,
        pitch: 0.96,
        compress: false,
        action_db: -18.0,
        signature: Signature::LongBarrelEcho {
            delay_ms: 90.0,
            gain: 0.22,
        },
        loudness_offset_lu: 0.0,
    },
    SoundSpec {
        part: "barrel.short",
        case_id: "short-barrel",
        clip_variant: Some("short-barrel"),
        source: SourceKind::Shot,
        seconds: 0.20,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: Some(150.0),
        high_pass_poles: 1,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 3.0,
        pitch: 1.0,
        compress: false,
        action_db: -12.0,
        signature: Signature::ShortBarrelSnap { level_db: -6.0 },
        loudness_offset_lu: 0.2,
    },
    SoundSpec {
        part: "barrel.match",
        case_id: "match-barrel",
        clip_variant: Some("match-barrel"),
        source: SourceKind::Shot,
        seconds: 0.175,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: Some(4500.0),
        high_lift_db: 1.5,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: -20.0,
        signature: Signature::MatchBarrelTick {
            hz: 1600.0,
            level_db: -6.0,
        },
        loudness_offset_lu: 0.0,
    },
    SoundSpec {
        part: "barrel.heavy",
        case_id: "heavy-barrel",
        clip_variant: Some("heavy-barrel"),
        source: SourceKind::Shot,
        seconds: 0.25,
        low_pass_hz: Some(1900.0),
        low_pass_poles: 2,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: -11.0,
        signature: Signature::HeavyBarrelThump {
            hz: 80.0,
            level_db: -8.0,
        },
        loudness_offset_lu: -0.2,
    },
    SoundSpec {
        part: "barrel.light",
        case_id: "light-barrel",
        clip_variant: Some("light-barrel"),
        source: SourceKind::Shot,
        seconds: 0.22,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: Some(400.0),
        high_pass_poles: 2,
        high_lift_hz: Some(3500.0),
        high_lift_db: 6.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: -9.0,
        signature: Signature::LightBarrelAir { level_db: -26.0 },
        loudness_offset_lu: 0.2,
    },
    SoundSpec {
        part: "magazine.extended",
        case_id: "reload-extended",
        clip_variant: Some("extended-mag"),
        source: SourceKind::Reload,
        seconds: 0.30,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: 0.0,
        signature: Signature::Magazine {
            clunk_hz: 118.0,
            clunk_tau: 0.050,
            clunk_db: -9.0,
            delay_ms: 30.0,
            rattle_db: None,
            tick_hz: 3600.0,
            tick_db: -11.0,
            tick_tau: 0.015,
        },
        loudness_offset_lu: -0.5,
    },
    SoundSpec {
        part: "magazine.drum",
        case_id: "reload-drum",
        clip_variant: Some("drum"),
        source: SourceKind::Reload,
        seconds: 0.38,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: 0.0,
        signature: Signature::Magazine {
            clunk_hz: 90.0,
            clunk_tau: 0.060,
            clunk_db: -8.0,
            delay_ms: 25.0,
            rattle_db: Some(-3.0),
            tick_hz: 3800.0,
            tick_db: -16.0,
            tick_tau: 0.022,
        },
        loudness_offset_lu: 0.0,
    },
    SoundSpec {
        part: "magazine.quickdraw",
        case_id: "reload-quickdraw",
        clip_variant: Some("quickdraw"),
        source: SourceKind::Reload,
        seconds: 0.22,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: 0.0,
        signature: Signature::Magazine {
            clunk_hz: 135.0,
            clunk_tau: 0.032,
            clunk_db: -11.0,
            delay_ms: 12.0,
            rattle_db: None,
            tick_hz: 3600.0,
            tick_db: -12.0,
            tick_tau: 0.007,
        },
        loudness_offset_lu: -0.4,
    },
    SoundSpec {
        part: "magazine.taped",
        case_id: "reload-taped",
        clip_variant: Some("taped"),
        source: SourceKind::Reload,
        seconds: 0.27,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: 0.0,
        signature: Signature::Magazine {
            clunk_hz: 98.0,
            clunk_tau: 0.060,
            clunk_db: -10.0,
            delay_ms: 28.0,
            rattle_db: None,
            tick_hz: 850.0,
            tick_db: -28.0,
            tick_tau: 0.012,
        },
        loudness_offset_lu: -0.5,
    },
    SoundSpec {
        part: "magazine.belt",
        case_id: "reload-belt",
        clip_variant: Some("belt"),
        source: SourceKind::Reload,
        seconds: 0.33,
        low_pass_hz: NONE,
        low_pass_poles: NONE_U8,
        high_pass_hz: NONE,
        high_pass_poles: NONE_U8,
        high_lift_hz: NONE,
        high_lift_db: 0.0,
        body_gain_db: 0.0,
        pitch: 1.0,
        compress: false,
        action_db: 0.0,
        signature: Signature::Magazine {
            clunk_hz: 112.0,
            clunk_tau: 0.055,
            clunk_db: -9.0,
            delay_ms: 38.0,
            rattle_db: None,
            tick_hz: 3500.0,
            tick_db: -9.0,
            tick_tau: 0.030,
        },
        loudness_offset_lu: -0.3,
    },
];

pub fn spec_for_part(part: &str) -> Option<&'static SoundSpec> {
    SOUND_TABLE.iter().find(|spec| spec.part == part)
}

fn db_to_linear(level_db: f32) -> f32 {
    10.0f32.powf(level_db / 20.0)
}

fn low_pass(samples: &[f32], cutoff: f32, rate: f32, poles: u8) -> Vec<f32> {
    let dt = 1.0 / rate;
    let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff.max(1.0));
    let alpha = dt / (rc + dt);
    let mut out = samples.to_vec();
    for _ in 0..poles.max(1) {
        let mut previous = 0.0f32;
        for sample in &mut out {
            previous += alpha * (*sample - previous);
            *sample = previous;
        }
    }
    out
}

fn high_pass(samples: &[f32], cutoff: f32, rate: f32, poles: u8) -> Vec<f32> {
    let dt = 1.0 / rate;
    let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff.max(1.0));
    let alpha = rc / (rc + dt);
    let mut out = samples.to_vec();
    for _ in 0..poles.max(1) {
        let mut previous_out = 0.0f32;
        let mut previous_in = 0.0f32;
        for sample in &mut out {
            previous_out = alpha * (previous_out + *sample - previous_in);
            previous_in = *sample;
            *sample = previous_out;
        }
    }
    out
}

fn high_lift(samples: &[f32], cutoff: f32, level_db: f32, rate: f32) -> Vec<f32> {
    if level_db.abs() < 0.01 {
        return samples.to_vec();
    }
    let lifted = high_pass(samples, cutoff, rate, 1);
    let extra = db_to_linear(level_db) - 1.0;
    samples
        .iter()
        .zip(lifted.iter())
        .map(|(base, high)| base + high * extra)
        .collect()
}

fn pitch_shift(samples: &[f32], ratio: f32, rate: f32) -> Vec<f32> {
    if (ratio - 1.0).abs() < 1e-6 || samples.is_empty() {
        return samples.to_vec();
    }
    let out_len = ((samples.len() as f32 / ratio).ceil() as usize).max(1);
    let mut out = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let pos = index as f32 * ratio;
        let at = pos.floor() as usize;
        if at >= samples.len() {
            out.push(0.0);
            continue;
        }
        let next = (at + 1).min(samples.len() - 1);
        let frac = pos - at as f32;
        out.push(samples[at] * (1.0 - frac) + samples[next] * frac);
    }
    let _ = rate;
    out
}

fn compress(samples: &[f32], rate: f32) -> Vec<f32> {
    let threshold = db_to_linear(-18.0);
    let ratio = 2.0f32;
    let attack = 1.0 - (-1.0 / (0.001 * rate)).exp();
    let release = 1.0 - (-1.0 / (0.040 * rate)).exp();
    let mut envelope = 0.0f32;
    let mut out = Vec::with_capacity(samples.len());
    for &sample in samples {
        let level = sample.abs();
        let step = if level > envelope { attack } else { release };
        envelope += step * (level - envelope);
        let gain = if envelope > threshold {
            (threshold / envelope).powf(1.0 - 1.0 / ratio)
        } else {
            1.0
        };
        out.push(sample * gain);
    }
    out
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn normalize_peak(samples: &[f32]) -> Vec<f32> {
    let peak = samples
        .iter()
        .map(|s| s.abs())
        .fold(0.0f32, f32::max)
        .max(1e-9);
    samples.iter().map(|s| s / peak).collect()
}

fn normalize_rms(samples: &[f32]) -> Vec<f32> {
    let level = rms(samples).max(1e-9);
    samples.iter().map(|s| s / level).collect()
}

fn add_into(dst: &mut [f32], src: &[f32], gain: f32) {
    for (out, input) in dst.iter_mut().zip(src.iter()) {
        *out += *input * gain;
    }
}

/// The base shot's short mechanical click: its first 35 ms in the click band,
/// with a fast decay. Peak is normalised to 1 before the recipe applies its
/// own dB level.
fn extract_click(base: &[f32], rate: f32) -> Vec<f32> {
    let length = base.len().min((0.035 * rate).round() as usize);
    if length == 0 {
        return Vec::new();
    }
    let mut click = high_pass(&base[..length], 900.0, rate, 2);
    click = low_pass(&click, 5000.0, rate, 2);
    for (index, sample) in click.iter_mut().enumerate() {
        let time = index as f32 / rate;
        *sample *= (-time / 0.008).exp();
    }
    normalize_peak(&click)
}

fn add_click(out: &mut [f32], click: &[f32], rate: f32, delay_ms: f32, level_db: f32) {
    let start = ((delay_ms / 1000.0) * rate).round() as usize;
    let gain = db_to_linear(level_db);
    for (index, &sample) in click.iter().enumerate() {
        let at = start + index;
        if at >= out.len() {
            break;
        }
        out[at] += sample * gain;
    }
}

fn add_delayed(out: &mut [f32], dry: &[f32], delay_ms: f32, gain: f32, rate: f32) {
    let delay = ((delay_ms / 1000.0) * rate).round() as usize;
    if delay == 0 || delay >= out.len() {
        return;
    }
    for index in delay..out.len() {
        out[index] += dry[index - delay] * gain;
    }
}

fn band_noise(length: usize, low: f32, high: f32, seed: u64, rate: f32) -> Vec<f32> {
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut noise = Vec::with_capacity(length);
    for _ in 0..length {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        noise.push(((state >> 33) as f32 / (1u64 << 31) as f32) - 1.0);
    }
    let mut out = high_pass(&noise, low, rate, 2);
    out = low_pass(&out, high, rate, 2);
    normalize_rms(&out)
}

struct NoiseLayer {
    low: f32,
    high: f32,
    seed: u64,
    start_ms: f32,
    attack_s: f32,
    tau_s: f32,
    level_db: f32,
}

fn add_noise_layer(out: &mut [f32], rate: f32, layer: NoiseLayer) {
    let NoiseLayer {
        low,
        high,
        seed,
        start_ms,
        attack_s,
        tau_s,
        level_db,
    } = layer;
    let length = out.len();
    let noise = normalize_peak(&band_noise(length, low, high, seed, rate));
    let start = ((start_ms / 1000.0) * rate).round() as usize;
    let gain = db_to_linear(level_db);
    let attack = (attack_s * rate).max(1.0);
    for index in start..length {
        let local = (index - start) as f32;
        let time = local / rate;
        let env = (local / attack).min(1.0) * (-time / tau_s).exp();
        out[index] += noise[index] * env * gain;
    }
}

fn sine_phase(samples: usize, rate: f32, hz: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(samples);
    let step = 2.0 * std::f32::consts::PI * hz / rate;
    for index in 0..samples {
        out.push((step * index as f32).sin());
    }
    out
}

fn add_sine_layer(
    out: &mut [f32],
    rate: f32,
    hz: f32,
    start_ms: f32,
    attack_s: f32,
    tau_s: f32,
    level_db: f32,
) {
    let tone = sine_phase(out.len(), rate, hz);
    let start = ((start_ms / 1000.0) * rate).round() as usize;
    let gain = db_to_linear(level_db);
    let attack = (attack_s * rate).max(1.0);
    for index in start..out.len() {
        let local = (index - start) as f32;
        let time = local / rate;
        let env = (local / attack).min(1.0) * (-time / tau_s).exp();
        out[index] += tone[index] * env * gain;
    }
}

fn add_clunk(
    out: &mut [f32],
    rate: f32,
    hz: f32,
    start_ms: f32,
    tau_s: f32,
    level_db: f32,
    seed: u64,
) {
    let start = ((start_ms / 1000.0) * rate).round() as usize;
    if start >= out.len() {
        return;
    }
    let length = out.len() - start;
    let noise = normalize_peak(&low_pass(
        &band_noise(out.len(), 35.0, 180.0, seed, rate),
        180.0,
        rate,
        1,
    ));
    let gain = db_to_linear(level_db);
    let mut phase = 0.0f32;
    let attack = (0.002 * rate).max(1.0);
    for local in 0..length {
        let time = local as f32 / rate;
        let freq = hz * (0.72 + 0.28 * (-time / 0.030).exp());
        phase += 2.0 * std::f32::consts::PI * freq / rate;
        let env = (local as f32 / attack).min(1.0) * (-time / tau_s).exp();
        let body = phase.sin() + 0.32 * noise[start + local];
        out[start + local] += body * env * gain;
    }
}

fn add_rattle(out: &mut [f32], rate: f32, start_ms: f32, tau_s: f32, level_db: f32) {
    let start = ((start_ms / 1000.0) * rate).round() as usize;
    if start >= out.len() {
        return;
    }
    let length = out.len() - start;
    let partials = [2100.0f32, 3170.0, 4430.0, 5620.0];
    let mut metal = vec![0.0f32; length];
    for (index, &hz) in partials.iter().enumerate() {
        let tau = tau_s * (0.75 + index as f32 * 0.18);
        let step = 2.0 * std::f32::consts::PI * hz / rate;
        for (local, sample) in metal.iter_mut().enumerate() {
            let time = local as f32 / rate;
            let env = (-time / tau).exp();
            *sample += (step * local as f32).sin() * env * (1.0 - index as f32 * 0.16);
        }
    }
    for (local, sample) in metal.iter_mut().enumerate() {
        let time = local as f32 / rate;
        let flutter = 0.62 + 0.38 * (2.0 * std::f32::consts::PI * 55.0 * time).sin();
        *sample *= flutter;
    }
    let metal = normalize_peak(&metal);
    let gain = db_to_linear(level_db);
    for local in 0..length {
        let time = local as f32 / rate;
        let attack = (local as f32 / (0.003 * rate).max(1.0)).min(1.0);
        out[start + local] += metal[local] * attack * (-time / (tau_s * 1.4)).exp() * gain;
    }
}

fn add_signature(out: &mut [f32], spec: &SoundSpec, base: &[f32], rate: f32) {
    let seed = spec.case_id.bytes().fold(0xCBF2_9CE4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
    });
    match spec.signature {
        Signature::SuppressorHiss { level_db } => {
            add_noise_layer(
                out,
                rate,
                NoiseLayer {
                    low: 2500.0,
                    high: 6000.0,
                    seed,
                    start_ms: 2.0,
                    attack_s: 0.004,
                    tau_s: 0.110,
                    level_db,
                },
            );
        }
        Signature::Oilcan {
            hiss_db,
            peak_hz,
            peak_db,
            peak_tau,
            echo1_ms,
            echo1_gain,
            echo2_ms,
            echo2_gain,
        } => {
            add_noise_layer(
                out,
                rate,
                NoiseLayer {
                    low: 2500.0,
                    high: 6000.0,
                    seed,
                    start_ms: 2.0,
                    attack_s: 0.004,
                    tau_s: 0.110,
                    level_db: hiss_db,
                },
            );
            add_sine_layer(out, rate, peak_hz, 4.0, 0.001, peak_tau, peak_db);
            let dry = out.to_vec();
            add_delayed(out, &dry, echo1_ms, echo1_gain, rate);
            add_delayed(out, &dry, echo2_ms, echo2_gain, rate);
        }
        Signature::BrakeSlap { delay_ms, gain } => {
            let dry = out.to_vec();
            add_delayed(out, &dry, delay_ms, gain, rate);
        }
        Signature::CompensatorCrack { level_db } => {
            let length = (0.030 * rate).round() as usize;
            let length = length.min(base.len()).min(out.len());
            if length > 0 {
                let crack = normalize_peak(&high_pass(&base[..length], 1500.0, rate, 2));
                let gain = db_to_linear(level_db);
                for index in 0..length {
                    let time = index as f32 / rate;
                    let env = (index as f32 / (0.0003 * rate).max(1.0)).min(1.0)
                        * (-time / 0.004).exp();
                    out[index] += crack[index] * env * gain;
                }
            }
        }
        Signature::FlashHiderAir { level_db } => {
            add_noise_layer(
                out,
                rate,
                NoiseLayer {
                    low: 5000.0,
                    high: 8000.0,
                    seed,
                    start_ms: 3.0,
                    attack_s: 0.004,
                    tau_s: 0.060,
                    level_db,
                },
            );
        }
        Signature::ChokeTight { level_db } => {
            add_noise_layer(
                out,
                rate,
                NoiseLayer {
                    low: 1100.0,
                    high: 2600.0,
                    seed,
                    start_ms: 1.0,
                    attack_s: 0.0008,
                    tau_s: 0.030,
                    level_db,
                },
            );
        }
        Signature::LongBarrelEcho { delay_ms, gain } => {
            let dry = out.to_vec();
            add_delayed(out, &dry, delay_ms, gain, rate);
        }
        Signature::ShortBarrelSnap { level_db } => {
            add_noise_layer(
                out,
                rate,
                NoiseLayer {
                    low: 700.0,
                    high: 3500.0,
                    seed,
                    start_ms: 1.0,
                    attack_s: 0.0005,
                    tau_s: 0.020,
                    level_db,
                },
            );
        }
        Signature::MatchBarrelTick { hz, level_db } => {
            add_sine_layer(out, rate, hz, 5.0, 0.0005, 0.020, level_db);
        }
        Signature::HeavyBarrelThump { hz, level_db } => {
            add_sine_layer(out, rate, hz, 2.0, 0.002, 0.035, level_db);
        }
        Signature::LightBarrelAir { level_db } => {
            add_noise_layer(
                out,
                rate,
                NoiseLayer {
                    low: 4500.0,
                    high: 8000.0,
                    seed,
                    start_ms: 2.0,
                    attack_s: 0.002,
                    tau_s: 0.035,
                    level_db,
                },
            );
        }
        Signature::Magazine {
            clunk_hz,
            clunk_tau,
            clunk_db,
            delay_ms,
            rattle_db,
            tick_hz,
            tick_db,
            tick_tau,
        } => {
            add_clunk(
                out,
                rate,
                clunk_hz,
                delay_ms,
                clunk_tau,
                clunk_db,
                seed ^ 0x55AA,
            );
            add_sine_layer(
                out,
                rate,
                tick_hz,
                delay_ms + 6.0,
                0.0005,
                tick_tau,
                tick_db,
            );
            if let Some(level_db) = rattle_db {
                add_rattle(out, rate, delay_ms + 18.0, 0.090, level_db);
            }
        }
    }
}

fn biquad(samples: &[f32], b: [f32; 3], a: [f32; 3]) -> Vec<f32> {
    let mut out = Vec::with_capacity(samples.len());
    let mut x1 = 0.0f32;
    let mut x2 = 0.0f32;
    let mut y1 = 0.0f32;
    let mut y2 = 0.0f32;
    for &sample in samples {
        let y = b[0] * sample + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2;
        x2 = x1;
        x1 = sample;
        y2 = y1;
        y1 = y;
        out.push(y);
    }
    out
}

/// K-weighting for an approximate integrated loudness, used to keep every
/// generated sound close to the base shot. Mono only.
fn k_weighted(samples: &[f32], rate: f32) -> Vec<f32> {
    let shelf_f0 = 1_681.974_5_f32;
    let shelf_gain = 3.999_843_8_f32;
    let shelf_q = 0.707_175_25_f32;
    let a = 10.0f32.powf(shelf_gain / 40.0);
    let w0 = 2.0 * std::f32::consts::PI * shelf_f0 / rate;
    let cos = w0.cos();
    let sin = w0.sin();
    let alpha = sin / (2.0 * shelf_q);
    let sqrt_a = a.sqrt();
    let a0 = (a + 1.0) - (a - 1.0) * cos + 2.0 * sqrt_a * alpha;
    let shelf_b = [
        (a * ((a + 1.0) + (a - 1.0) * cos + 2.0 * sqrt_a * alpha)) / a0,
        (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos)) / a0,
        (a * ((a + 1.0) + (a - 1.0) * cos - 2.0 * sqrt_a * alpha)) / a0,
    ];
    let shelf_a = [
        1.0,
        (2.0 * ((a - 1.0) - (a + 1.0) * cos)) / a0,
        ((a + 1.0) - (a - 1.0) * cos - 2.0 * sqrt_a * alpha) / a0,
    ];
    let after_shelf = biquad(samples, shelf_b, shelf_a);

    let high_f0 = 38.135_47_f32;
    let high_q = 0.500_327_05_f32;
    let w0 = 2.0 * std::f32::consts::PI * high_f0 / rate;
    let cos = w0.cos();
    let sin = w0.sin();
    let alpha = sin / (2.0 * high_q);
    let a0 = 1.0 + alpha;
    let high_b = [
        ((1.0 + cos) / 2.0) / a0,
        (-(1.0 + cos)) / a0,
        ((1.0 + cos) / 2.0) / a0,
    ];
    let high_a = [1.0, (-2.0 * cos) / a0, (1.0 - alpha) / a0];
    biquad(&after_shelf, high_b, high_a)
}

/// Integrated loudness estimate in LU, relative to full scale.
pub fn loudness_lu(samples: &[f32], sample_rate: u32) -> f32 {
    if samples.is_empty() {
        return -120.0;
    }
    let weighted = k_weighted(samples, sample_rate as f32);
    let mean = weighted.iter().map(|s| s * s).sum::<f32>() / weighted.len() as f32;
    -0.691 + 10.0 * mean.max(1e-12).log10()
}

fn finalize(mut samples: Vec<f32>, sample_rate: u32, target_lu: f32) -> Vec<f32> {
    let rate = sample_rate as f32;
    let ceiling = db_to_linear(PEAK_CEILING_DB);
    let knee = ceiling * 0.72;
    for _ in 0..14 {
        let current = loudness_lu(&samples, sample_rate);
        if current.is_finite() && current > -80.0 {
            let gain = 10.0f32.powf((target_lu - current) / 20.0);
            for sample in &mut samples {
                *sample *= gain;
            }
        }
        for sample in &mut samples {
            let magnitude = sample.abs();
            if magnitude > knee {
                let over = (magnitude - knee) / (ceiling - knee);
                let limited = knee + (ceiling - knee) * over.tanh();
                *sample = limited.copysign(*sample);
            }
        }
    }
    let fade = ((END_FADE_SECONDS * rate).round() as usize).min(samples.len());
    for index in 0..fade {
        let at = samples.len() - fade + index;
        let fraction = index as f32 / fade as f32;
        let window = 0.5 + 0.5 * (std::f32::consts::PI * fraction).cos();
        samples[at] *= window;
    }
    samples
}

/// Build one recipe from the base samples with the table length.
pub fn render_recipe(
    spec: &SoundSpec,
    base_samples: &[f32],
    base_loudness: f32,
    sample_rate: u32,
) -> Vec<f32> {
    let frames = ((spec.seconds.max(0.02)) * sample_rate as f32).round() as usize;
    render_recipe_frames(spec, base_samples, base_loudness, sample_rate, frames)
}

/// Build one recipe from the base samples with a fixed output frame count.
/// The game's recorded gun clips use their base clip length instead of the
/// table's fallback length.
pub fn render_recipe_frames(
    spec: &SoundSpec,
    base_samples: &[f32],
    base_loudness: f32,
    sample_rate: u32,
    frames: usize,
) -> Vec<f32> {
    let rate = sample_rate as f32;
    let total = frames.max(1);
    let mut out = vec![0.0f32; total];

    // 1. Body layer: the base sound, pitched and filtered.
    let mut body: Vec<f32> = match spec.source {
        SourceKind::Shot => pitch_shift(base_samples, spec.pitch, rate),
        SourceKind::Reload => base_samples.to_vec(),
    };
    if let Some(cutoff) = spec.high_pass_hz {
        body = high_pass(&body, cutoff, rate, spec.high_pass_poles.max(1));
    }
    if let Some(cutoff) = spec.low_pass_hz {
        body = low_pass(&body, cutoff, rate, spec.low_pass_poles.max(1));
    }
    if let Some(cutoff) = spec.high_lift_hz {
        body = high_lift(&body, cutoff, spec.high_lift_db, rate);
    }
    if spec.compress {
        body = compress(&body, rate);
    }
    let body_gain = db_to_linear(spec.body_gain_db);
    add_into(&mut out, &body, body_gain);

    // 2. Action layer: the base shot's short mechanical click. Magazine
    //    recipes start from the reload itself, so they have no shot click.
    if spec.source == SourceKind::Shot {
        let click = extract_click(base_samples, rate);
        add_click(&mut out, &click, rate, 4.0, spec.action_db);
    }

    // 3. Signature layer: one unique element per part.
    add_signature(&mut out, spec, base_samples, rate);

    let offset = spec.loudness_offset_lu.clamp(-2.0, 2.0);
    finalize(out, sample_rate, base_loudness + offset)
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

/// Recorded clip index built from filenames only. Startup reads no WAV bytes;
/// a clip is loaded and cached by `audio` the first time it plays.
#[derive(Clone, Debug, Default)]
pub struct ClipIndex {
    pub root: Option<PathBuf>,
    pub shots: BTreeMap<String, PathBuf>,
    pub reloads: BTreeMap<String, PathBuf>,
    /// Gun id -> variant suffix -> clip path.
    pub variants: BTreeMap<String, BTreeMap<String, PathBuf>>,
}

impl ClipIndex {
    fn load(root: &Path) -> ClipIndex {
        let mut index = ClipIndex::default();
        let candidates = [
            root.join("assets"),
            root.join("sound-clips"),
            root.join("assets").join("sound-clips"),
        ];
        for dir in candidates {
            if !dir.is_dir() {
                continue;
            }
            let has_clips = !wav_files(&dir).is_empty()
                || dir.join("reloads").is_dir()
                || dir.join("attachment_sounds").is_dir();
            if !has_clips {
                continue;
            }
            index.root = Some(dir.clone());
            for path in wav_files(&dir) {
                if let Some(stem) = path.file_stem().and_then(|name| name.to_str()) {
                    if let Some(id) = gun_id_for_name(stem) {
                        index.shots.insert(id.to_string(), path);
                    }
                }
            }
            for path in wav_files(&dir.join("reloads")) {
                if let Some(stem) = path.file_stem().and_then(|name| name.to_str()) {
                    if let Some(id) = gun_id_for_name(stem) {
                        index.reloads.insert(id.to_string(), path);
                    }
                }
            }
            for path in wav_files(&dir.join("attachment_sounds")) {
                if let Some(stem) = path.file_stem().and_then(|name| name.to_str()) {
                    if let Some((name, variant)) = stem.rsplit_once('_') {
                        if let Some(id) = gun_id_for_name(name) {
                            index
                                .variants
                                .entry(id.to_string())
                                .or_default()
                                .insert(variant.to_string(), path);
                        }
                    }
                }
            }
            break;
        }
        index
    }

    pub fn variant(&self, gun_id: &str, variant: &str) -> Option<&Path> {
        self.variants.get(gun_id)?.get(variant).map(PathBuf::as_path)
    }
}

#[derive(Clone, Debug, Default)]
pub struct SoundBank {
    /// Attachment shot case -> one generated WAV file.
    pub cases: BTreeMap<String, Vec<PathBuf>>,
    /// Magazine case -> one generated reload WAV file.
    pub reload_cases: BTreeMap<String, Vec<PathBuf>>,
    /// Optional extra shot WAVs from a SideArmSounds folder.
    pub sidearm: Vec<PathBuf>,
    /// Optional reload WAVs from a PistolReloads folder.
    pub reloads: Vec<PathBuf>,
    /// The shipped base reload, used when no PistolReloads override exists.
    pub reload_base: Option<PathBuf>,
    /// Recorded gun clips, scanned lazily by filename at startup.
    pub clips: ClipIndex,
    pub warnings: Vec<String>,
}

impl SoundBank {
    pub fn load(root: &Path, dll_dir: Option<&Path>) -> SoundBank {
        let mut bank = SoundBank::default();
        let sounds_dir = root.join("assets").join("sounds");
        let base_dir = sounds_dir.join("base");
        let base_shot = base_dir.join("shot.wav");
        let base_reload = base_dir.join("reload.wav");

        let shot_data = if base_shot.is_file() {
            match read_wav_samples(&base_shot) {
                Ok((info, samples)) => Some((info, samples)),
                Err(why) => {
                    bank.warnings
                        .push(format!("{}: {why}", base_shot.display()));
                    None
                }
            }
        } else {
            bank.warnings.push(format!(
                "{}: base shot missing; shot sounds are silent",
                base_shot.display()
            ));
            None
        };
        let reload_data = if base_reload.is_file() {
            match read_wav_samples(&base_reload) {
                Ok((info, samples)) => {
                    bank.reload_base = Some(base_reload.clone());
                    Some((info, samples))
                }
                Err(why) => {
                    bank.warnings
                        .push(format!("{}: {why}", base_reload.display()));
                    None
                }
            }
        } else {
            bank.warnings.push(format!(
                "{}: base reload missing; reload sound is silent",
                base_reload.display()
            ));
            None
        };

        let generated = sounds_dir.join("generated");
        let shot_loudness = shot_data
            .as_ref()
            .map(|(info, samples)| loudness_lu(samples, info.sample_rate));
        if let Some((info, samples)) = shot_data.as_ref() {
            let base_loudness = shot_loudness.unwrap_or_else(|| loudness_lu(samples, info.sample_rate));
            for spec in SOUND_TABLE.iter().filter(|s| s.source == SourceKind::Shot) {
                let path = generated.join(format!("{}.wav", spec.case_id));
                let rendered = render_recipe(spec, samples, base_loudness, info.sample_rate);
                match write_wav(&path, &rendered, info.sample_rate) {
                    Ok(()) => {
                        bank.cases
                            .entry(spec.case_id.to_string())
                            .or_default()
                            .push(path);
                    }
                    Err(why) => bank.warnings.push(format!("{}: {why}", path.display())),
                }
            }
        }
        if let Some((reload_info, reload_samples)) = reload_data.as_ref() {
            let base_loudness = shot_loudness
                .unwrap_or_else(|| loudness_lu(reload_samples, reload_info.sample_rate));
            for spec in SOUND_TABLE.iter().filter(|s| s.source == SourceKind::Reload) {
                let path = generated.join(format!("{}.wav", spec.case_id));
                let rendered =
                    render_recipe(spec, reload_samples, base_loudness, reload_info.sample_rate);
                match write_wav(&path, &rendered, reload_info.sample_rate) {
                    Ok(()) => {
                        bank.reload_cases
                            .entry(spec.case_id.to_string())
                            .or_default()
                            .push(path);
                    }
                    Err(why) => bank.warnings.push(format!("{}: {why}", path.display())),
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
                    Err(why) => bank.warnings.push(format!("{}: {why}", path.display())),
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
                    Err(why) => bank.warnings.push(format!("{}: {why}", path.display())),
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
        bank.clips = ClipIndex::load(root);
        bank
    }

    pub fn shot_file_count(&self) -> usize {
        self.cases.values().map(|files| files.len()).sum()
    }

    pub fn reload_file_count(&self) -> usize {
        self.reload_cases.values().map(|files| files.len()).sum()
    }

    pub fn clip_shot_count(&self) -> usize {
        self.clips.shots.len()
    }

    pub fn clip_reload_count(&self) -> usize {
        self.clips.reloads.len()
    }

    pub fn clip_variant_count(&self) -> usize {
        self.clips.variants.values().map(|map| map.len()).sum()
    }

    /// How many of the 59 guns have at least one attachment variant clip.
    pub fn clip_variant_gun_count(&self) -> usize {
        self.clips
            .variants
            .values()
            .filter(|map| !map.is_empty())
            .count()
    }

    /// Pick the recorded variant for a gun id and attachment suffix. Missing
    /// clips return `None` so the caller can fall back to the recipe WAV.
    pub fn clip_variant(&self, gun_id: &str, variant: &str) -> Option<PathBuf> {
        self.clips.variant(gun_id, variant).map(PathBuf::from)
    }

    /// One startup line per gun: its shot clip, reload clip and variant count.
    pub fn clip_log_lines(&self) -> Vec<String> {
        GUN_CLIP_NAMES
            .iter()
            .map(|(id, name)| {
                let shot = self
                    .clips
                    .shots
                    .get(*id)
                    .and_then(|path| path.file_name())
                    .and_then(|file| file.to_str())
                    .map(|file| format!("\"{file}\""))
                    .unwrap_or_else(|| "none".to_string());
                let reload = self
                    .clips
                    .reloads
                    .get(*id)
                    .and_then(|path| path.file_name())
                    .and_then(|file| file.to_str())
                    .map(|file| format!("\"{file}\""))
                    .unwrap_or_else(|| "none".to_string());
                let variants = self.clips.variants.get(*id).map(|map| map.len()).unwrap_or(0);
                format!(
                    "sound clip: {id} ({name}): shot {shot}, reload {reload}, {variants} attachment variants"
                )
            })
            .collect()
    }

    /// Every shot file a case can select, in cycling order. Used to preload
    /// fitted-part clips once when the loadout changes.
    pub fn shot_paths(&self, case_id: &str) -> Vec<PathBuf> {
        if !self.sidearm.is_empty() {
            return self.sidearm.clone();
        }
        self.cases.get(case_id).cloned().unwrap_or_default()
    }

    /// Every reload file a magazine case can select, in cycling order.
    pub fn reload_paths_for(&self, case_id: Option<&str>) -> Vec<PathBuf> {
        if !self.reloads.is_empty() {
            return self.reloads.clone();
        }
        if let Some(case_id) = case_id {
            if let Some(files) = self.reload_cases.get(case_id) {
                if !files.is_empty() {
                    return files.clone();
                }
            }
        }
        self.reload_base.iter().cloned().collect()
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

    /// Pick a reload file for the fitted magazine. A PistolReloads override
    /// still wins. Without one, the magazine's generated case plays; with no
    /// magazine recipe the shipped base reload plays.
    pub fn reload_path_for(&self, case_id: Option<&str>, variant: usize) -> Option<PathBuf> {
        if !self.reloads.is_empty() {
            let index = (variant.max(1) - 1) % self.reloads.len();
            return Some(self.reloads[index].clone());
        }
        if let Some(case_id) = case_id {
            if let Some(files) = self.reload_cases.get(case_id) {
                if !files.is_empty() {
                    let index = (variant.max(1) - 1) % files.len();
                    return Some(files[index].clone());
                }
            }
        }
        self.reload_base.clone()
    }
}

/// The first fitted shot recipe in table order.
pub fn shot_spec_for_items(items: &BTreeMap<String, String>) -> Option<&'static SoundSpec> {
    SOUND_TABLE
        .iter()
        .filter(|spec| spec.source == SourceKind::Shot)
        .find(|spec| items.values().any(|item| item == spec.part))
}

/// The fitted magazine recipe, if the loadout has one.
pub fn reload_spec_for_items(items: &BTreeMap<String, String>) -> Option<&'static SoundSpec> {
    SOUND_TABLE
        .iter()
        .filter(|spec| spec.source == SourceKind::Reload)
        .find(|spec| items.values().any(|item| item == spec.part))
}

/// True only when the part has a shot or reload recipe in the sound table.
pub fn part_changes_sound(part: &str) -> bool {
    spec_for_part(part).is_some()
}

/// The shot case for a loadout: the first fitted shot part in the sound table wins.
pub fn shot_case(items: &BTreeMap<String, String>) -> &'static str {
    shot_spec_for_items(items)
        .map(|spec| spec.case_id)
        .unwrap_or("plain")
}

/// The reload case for a loadout: the fitted magazine part, if it has a recipe.
pub fn reload_case(items: &BTreeMap<String, String>) -> Option<&'static str> {
    reload_spec_for_items(items).map(|spec| spec.case_id)
}
