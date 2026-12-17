// SPDX-License-Identifier: GPL-3.0-or-later
//! Fill every supported attachment sound slot with a recorded clip.
//!
//! Existing 48 kHz clips are converted to 44.1 kHz PCM16. Existing clips that
//! already use the content-optimized 22.05, 32 or 44.1 kHz rates are kept
//! untouched. Missing clips are rendered with the same `SOUND_TABLE` recipe
//! DSP as the fallback sounds, at the base clip's exact length.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use bolt_on_mod::sound::{
    gun_clip_file_stem, loudness_lu, render_recipe_frames, trim_and_normalize_clip, SoundSpec,
    SourceKind, SOUND_TABLE,
};

const RATE: u32 = 44100;

/// Guns with no recorded shot or reload clip use a class base with a small
/// pitch offset so every generated clip stays unique. The base recording is
/// missing in the source audio, so these variants cannot use their own base.
const FALLBACK_BASES: &[(&str, &str, f32)] = &[
    ("Arras Flasher", "Girardi ES18", 0.985),
    ("Pistol*", "Scorpio Nipper .38", 1.015),
    ("Assault Rifle*", "AdB FRA", 0.975),
    ("Shotgun*", "Girardi AZ1200", 1.025),
    ("Arras Bullhead", "Deever Tech GLR40", 0.990),
];

struct Wav {
    channels: u16,
    bits: u16,
    rate: u32,
    samples: Vec<f32>,
}

fn read_wav(path: &Path) -> Result<Wav, String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(format!("{}: not a RIFF/WAVE file", path.display()));
    }
    let mut at = 12usize;
    let mut fmt: Option<(u16, u32, u16)> = None;
    let mut pcm: Option<&[u8]> = None;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size = u32::from_le_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = at + 8;
        if id == b"fmt " && size >= 16 && body + 16 <= data.len() {
            let format = u16::from_le_bytes(data[body..body + 2].try_into().unwrap());
            let channels = u16::from_le_bytes(data[body + 2..body + 4].try_into().unwrap());
            let rate = u32::from_le_bytes(data[body + 4..body + 8].try_into().unwrap());
            let bits = u16::from_le_bytes(data[body + 14..body + 16].try_into().unwrap());
            if format != 1 {
                return Err(format!("{}: not PCM", path.display()));
            }
            let _ = format;
            fmt = Some((channels, rate, bits));
        } else if id == b"data" {
            if body + size > data.len() {
                return Err(format!("{}: short data chunk", path.display()));
            }
            pcm = Some(&data[body..body + size]);
        }
        let advance = 8usize
            .saturating_add(size)
            .saturating_add(size & 1);
        if advance == 0 || at + advance > data.len() {
            break;
        }
        at += advance;
    }
    let (channels, rate, bits) =
        fmt.ok_or_else(|| format!("{}: no fmt chunk", path.display()))?;
    let pcm = pcm.ok_or_else(|| format!("{}: no data chunk", path.display()))?;
    if channels != 1 || bits != 16 {
        return Err(format!(
            "{}: expected mono PCM16, got {channels} channel(s), {bits}-bit",
            path.display()
        ));
    }
    let samples = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair) as f32 / 32768.0)
        .collect();
    Ok(Wav {
        channels,
        bits,
        rate,
        samples,
    })
}

fn write_wav(path: &Path, samples: &[f32]) -> Result<(), String> {
    let mut pcm: Vec<i16> = samples
        .iter()
        .map(|sample| (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16)
        .collect();
    if !trim_and_normalize_clip(&mut pcm) {
        return Err(format!("{}: clip is silent", path.display()));
    }
    let mut data = Vec::with_capacity(44 + pcm.len() * 2);
    let bytes = (pcm.len() * 2) as u32;
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + bytes).to_le_bytes());
    data.extend_from_slice(b"WAVE");
    data.extend_from_slice(b"fmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&RATE.to_le_bytes());
    data.extend_from_slice(&(RATE * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&bytes.to_le_bytes());
    for value in &pcm {
        data.extend_from_slice(&value.to_le_bytes());
    }
    fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
}

/// Band-limited 48 kHz -> 44.1 kHz conversion, preserving the clip length.
fn resample(samples: &[f32], in_rate: u32, out_rate: u32, out_len: usize) -> Vec<f32> {
    if in_rate == out_rate && samples.len() == out_len {
        return samples.to_vec();
    }
    let ratio = out_rate as f64 / in_rate as f64;
    let cutoff = ratio.min(1.0);
    const TAPS: i64 = 16;
    let mut out = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let position = index as f64 * in_rate as f64 / out_rate as f64;
        let center = position.floor() as i64;
        let mut value = 0.0f64;
        let mut weight_sum = 0.0f64;
        for k in (center - TAPS + 1)..=(center + TAPS) {
            let x = position - k as f64;
            if x.abs() > TAPS as f64 {
                continue;
            }
            let scaled = std::f64::consts::PI * x * cutoff;
            let sinc = if scaled.abs() < 1e-12 {
                1.0
            } else {
                scaled.sin() / scaled
            };
            let window =
                0.5 + 0.5 * (std::f64::consts::PI * x / TAPS as f64).cos();
            let weight = sinc * cutoff * window;
            let sample = if k >= 0 && (k as usize) < samples.len() {
                samples[k as usize] as f64
            } else {
                0.0
            };
            value += sample * weight;
            weight_sum += weight;
        }
        out.push((value / weight_sum.max(1e-12)) as f32);
    }
    out
}

/// Shift the pitch of a fallback base without changing its frame count.
fn repitch(samples: &[f32], ratio: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(samples.len());
    for index in 0..samples.len() {
        let position = index as f32 * ratio;
        let at = position.floor() as usize;
        if at >= samples.len() {
            out.push(0.0);
            continue;
        }
        let next = (at + 1).min(samples.len() - 1);
        let frac = position - at as f32;
        out.push(samples[at] * (1.0 - frac) + samples[next] * frac);
    }
    out
}

fn parse_config(path: &Path) -> (BTreeMap<String, String>, BTreeMap<String, Vec<String>>) {
    let text = fs::read_to_string(path).expect("read config.toml");
    let mut guns = BTreeMap::new();
    let mut gun_slots = BTreeMap::new();
    let mut section = "";
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().trim_matches('"').to_string();
            let value = value.trim();
            if section == "guns" {
                guns.insert(key, value.trim_matches('"').to_string());
            } else if section == "gun_slots" {
                let values = value
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .map(|item| item.trim().trim_matches('"').to_string())
                    .filter(|item| !item.is_empty())
                    .collect::<Vec<_>>();
                gun_slots.insert(key, values);
            }
        }
    }
    (guns, gun_slots)
}

fn fallback_base(gun: &str) -> Option<(&'static str, f32)> {
    FALLBACK_BASES
        .iter()
        .find(|(name, _, _)| *name == gun)
        .map(|(_, base, ratio)| (*base, *ratio))
}

fn load_base(root: &Path, gun: &str, reload: bool) -> Result<(Vec<f32>, bool), String> {
    let own = if reload {
        root.join("sound-clips")
            .join("reloads")
            .join(format!("{gun}.wav"))
    } else {
        root.join("sound-clips").join(format!("{gun}.wav"))
    };
    let (path, is_fallback, pitch) = if own.is_file() {
        (own, false, 1.0f32)
    } else {
        let (base, pitch) =
            fallback_base(gun).ok_or_else(|| format!("no base clip for {gun}"))?;
        let path = if reload {
            root.join("sound-clips")
                .join("reloads")
                .join(format!("{base}.wav"))
        } else {
            root.join("sound-clips").join(format!("{base}.wav"))
        };
        (path, true, pitch)
    };
    let wav = read_wav(&path)?;
    if wav.channels != 1 || wav.bits != 16 {
        return Err(format!("{}: base must be mono PCM16", path.display()));
    }
    let mut samples = wav.samples;
    if wav.rate != RATE {
        let out_len = (samples.len() as f64 * RATE as f64 / wav.rate as f64).round() as usize;
        samples = resample(&samples, wav.rate, RATE, out_len);
    }
    if is_fallback && (pitch - 1.0).abs() > 1e-6 {
        samples = repitch(&samples, pitch);
    }
    Ok((samples, is_fallback))
}

fn main() {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .to_path_buf()
        });
    let (guns, gun_slots) = parse_config(&root.join("config.toml"));
    let out = root.join("sound-clips").join("attachment_sounds");
    fs::create_dir_all(&out).expect("create attachment_sounds");

    let mut expected: BTreeMap<(String, String), &'static SoundSpec> = BTreeMap::new();
    for (gun, family) in &guns {
        let slots = gun_slots.get(family).expect("family slots");
        for spec in SOUND_TABLE {
            let slot = spec.part.split('.').next().unwrap_or("");
            let suffix = spec
                .clip_variant
                .unwrap_or_else(|| panic!("{} has no clip_variant", spec.part));
            if slots.iter().any(|candidate| candidate == slot) {
                expected.insert((gun.clone(), suffix.to_string()), spec);
            }
        }
    }

    // Remove stale clips that no supported gun+slot uses.
    let stem_to_gun: BTreeMap<String, String> = guns
        .keys()
        .map(|gun| (gun_clip_file_stem(gun), gun.clone()))
        .collect();
    let mut deleted = 0usize;
    for entry in fs::read_dir(&out).expect("read attachment_sounds") {
        let path = entry.expect("entry").path();
        if !path.is_file()
            || !path
                .extension()
                .map(|ext| ext.to_string_lossy().eq_ignore_ascii_case("wav"))
                .unwrap_or(false)
        {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let key = stem.rsplit_once('_').and_then(|(stem_gun, suffix)| {
            stem_to_gun
                .get(stem_gun)
                .map(|gun| (gun.clone(), suffix.to_string()))
        });
        if !key.map(|k| expected.contains_key(&k)).unwrap_or(false) {
            fs::remove_file(&path).expect("remove stale clip");
            deleted += 1;
        }
    }

    let mut converted = 0usize;
    let mut kept = 0usize;
    let mut generated = 0usize;
    let mut fallback_guns = BTreeSet::new();
    let mut base_cache: BTreeMap<(String, bool), Vec<f32>> = BTreeMap::new();

    for ((gun, suffix), spec) in &expected {
        let path = out.join(format!("{}_{suffix}.wav", gun_clip_file_stem(gun)));
        if path.is_file() {
            let wav = read_wav(&path).expect("read existing clip");
            if wav.channels == 1
                && wav.bits == 16
                && matches!(wav.rate, 22_050 | 32_000 | 44_100)
            {
                kept += 1;
                continue;
            }
            if wav.channels != 1 || wav.bits != 16 {
                panic!("{}: unexpected format", path.display());
            }
            let out_len =
                (wav.samples.len() as f64 * RATE as f64 / wav.rate as f64).round() as usize;
            let samples = resample(&wav.samples, wav.rate, RATE, out_len);
            write_wav(&path, &samples).expect("write converted clip");
            converted += 1;
            continue;
        }
        let reload = spec.source == SourceKind::Reload;
        let cache_key = (gun.clone(), reload);
        if !base_cache.contains_key(&cache_key) {
            let (samples, is_fallback) = load_base(&root, gun, reload).expect("load base");
            if is_fallback {
                fallback_guns.insert(gun.clone());
            }
            base_cache.insert(cache_key.clone(), samples);
        }
        let base = base_cache.get(&cache_key).unwrap();
        let base_lu = loudness_lu(base, RATE);
        let rendered = render_recipe_frames(spec, base, base_lu, RATE, base.len());
        write_wav(&path, &rendered).expect("write generated clip");
        generated += 1;
    }

    println!(
        "sound clips: expected {} variants; converted {} existing 48 kHz clips; kept {} existing optimized/44.1 kHz clips; generated {} new clips; deleted {} stale clips",
        expected.len(),
        converted,
        kept,
        generated,
        deleted
    );
    if !fallback_guns.is_empty() {
        println!(
            "sound clips: fallback base used for {} guns with no recorded base clip: {}",
            fallback_guns.len(),
            fallback_guns.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
}
