// SPDX-License-Identifier: GPL-3.0-or-later
//! Lower the sample rate of recorded clips only where their content allows it.
//!
//! The input clips are 44.1 kHz mono PCM16. Each clip's Hann-windowed spectrum
//! is measured in 4096-sample frames:
//! - Dull variants (`suppressor`, `oilcan`, `long-barrel`, `heavy-barrel`) with
//!   at most 0.05% of their energy above 10 kHz become 22.05 kHz.
//! - Any other clip with more than 0.50% of its energy above 15 kHz stays at
//!   44.1 kHz.
//! - All remaining clips become 32 kHz, which is also the hard floor for
//!   every clip that is not one of the dull variants. No sharp-crack clip is
//!   ever lowered below 32 kHz.
//!
//! Resampling uses a windowed-sinc low-pass filter so no energy folds back
//! into the passband. The common 16384 peak is kept. Already-lowered clips
//! are left untouched, so a repeated run changes nothing.

use std::fs;
use std::path::{Path, PathBuf};

use bolt_on_mod::sound::{
    is_dull_clip_variant, trim_and_normalize_clip, CLIP_RATE_BRIGHT_CUTOFF_PERCENT, CLIP_RATE_DULL,
    CLIP_RATE_DULL_MAX_PERCENT, CLIP_RATE_FULL, CLIP_RATE_MIN_CRACK, RECORDED_CLIP_PEAK,
};

const FFT_SIZE: usize = 4096;
const FFT_HOP: usize = FFT_SIZE / 2;
const RESAMPLE_TAPS: i64 = 32;
const RESAMPLE_CUTOFF: f64 = 0.97;

struct Wav {
    rate: u32,
    samples: Vec<i16>,
}

fn read_wav(path: &Path) -> Result<Wav, String> {
    let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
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
            fmt = Some((channels, rate, bits));
        } else if id == b"data" {
            if size == 0 || body + size > data.len() {
                return Err(format!("{}: bad data chunk", path.display()));
            }
            pcm = Some(&data[body..body + size]);
        }
        let advance = 8usize.saturating_add(size).saturating_add(size & 1);
        if advance == 0 || at + advance > data.len() {
            break;
        }
        at += advance;
    }
    let (channels, rate, bits) = fmt.ok_or_else(|| format!("{}: no fmt chunk", path.display()))?;
    let pcm = pcm.ok_or_else(|| format!("{}: no data chunk", path.display()))?;
    if channels != 1 || bits != 16 {
        return Err(format!(
            "{}: expected mono PCM16, got {channels} channel(s), {bits}-bit",
            path.display()
        ));
    }
    if pcm.len() & 1 != 0 {
        return Err(format!("{}: odd data byte count", path.display()));
    }
    let samples = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect();
    Ok(Wav { rate, samples })
}

fn write_wav(path: &Path, samples: &[i16], rate: u32) -> Result<(), String> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut data = Vec::with_capacity(44 + data_bytes as usize);
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    data.extend_from_slice(b"WAVE");
    data.extend_from_slice(b"fmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&rate.to_le_bytes());
    data.extend_from_slice(&(rate * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in samples {
        data.extend_from_slice(&sample.to_le_bytes());
    }
    fs::write(path, data).map_err(|error| format!("{}: {error}", path.display()))
}

/// In-place radix-2 fast Fourier transform. `re` and `im` must have the same
/// power-of-two length.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let angle = -2.0 * std::f64::consts::PI / len as f64;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        for start in (0..n).step_by(len) {
            let mut w_re = 1.0f64;
            let mut w_im = 0.0f64;
            for offset in 0..len / 2 {
                let a = start + offset;
                let b = a + len / 2;
                let t_re = w_re * re[b] - w_im * im[b];
                let t_im = w_re * im[b] + w_im * re[b];
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
        }
        len <<= 1;
    }
}

/// Energy above 10 kHz and 15 kHz as percentages of total energy, measured
/// with Hann-windowed 4096-sample frames (50% overlap).
fn spectral_bands(samples: &[i16], rate: u32) -> (f64, f64) {
    let window: Vec<f64> = (0..FFT_SIZE)
        .map(|index| {
            let phase = 2.0 * std::f64::consts::PI * index as f64 / (FFT_SIZE - 1) as f64;
            0.5 - 0.5 * phase.cos()
        })
        .collect();
    let mut total = 0.0f64;
    let mut above_10k = 0.0f64;
    let mut above_15k = 0.0f64;
    let mut re = vec![0.0f64; FFT_SIZE];
    let mut im = vec![0.0f64; FFT_SIZE];
    let mut add_frame = |start: usize, available: usize| {
        re.fill(0.0);
        im.fill(0.0);
        for (index, &sample) in samples[start..start + available].iter().enumerate() {
            re[index] = sample as f64 / 32768.0 * window[index];
        }
        fft(&mut re, &mut im);
        for bin in 1..=FFT_SIZE / 2 {
            let power = re[bin] * re[bin] + im[bin] * im[bin];
            if power == 0.0 {
                continue;
            }
            let frequency = bin as f64 * rate as f64 / FFT_SIZE as f64;
            total += power;
            if frequency >= 10_000.0 {
                above_10k += power;
            }
            if frequency >= 15_000.0 {
                above_15k += power;
            }
        }
    };
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    if samples.len() <= FFT_SIZE {
        add_frame(0, samples.len());
    } else {
        let mut start = 0usize;
        while start + FFT_SIZE <= samples.len() {
            add_frame(start, FFT_SIZE);
            start += FFT_HOP;
        }
        let tail = samples.len() - FFT_SIZE;
        if tail > 0 && tail != start.saturating_sub(FFT_HOP) {
            add_frame(tail, FFT_SIZE);
        }
    }
    if total <= 0.0 {
        return (0.0, 0.0);
    }
    (
        above_10k / total * 100.0,
        above_15k / total * 100.0,
    )
}

/// Band-limited windowed-sinc conversion to a lower sample rate.
fn resample(samples: &[i16], in_rate: u32, out_rate: u32) -> Vec<i16> {
    let ratio = out_rate as f64 / in_rate as f64;
    let cutoff = ratio.min(1.0) * RESAMPLE_CUTOFF;
    let out_len = (samples.len() as f64 * ratio).round().max(1.0) as usize;
    let mut out = Vec::with_capacity(out_len);
    for index in 0..out_len {
        let position = index as f64 * in_rate as f64 / out_rate as f64;
        let center = position.floor() as i64;
        let mut value = 0.0f64;
        let mut weight_sum = 0.0f64;
        for offset in (-RESAMPLE_TAPS + 1)..=RESAMPLE_TAPS {
            let source_index = center + offset;
            if source_index < 0 || source_index as usize >= samples.len() {
                continue;
            }
            let x = position - source_index as f64;
            if x.abs() > RESAMPLE_TAPS as f64 {
                continue;
            }
            let scaled = std::f64::consts::PI * x * cutoff;
            let sinc = if scaled.abs() < 1e-12 {
                1.0
            } else {
                scaled.sin() / scaled
            };
            let window = 0.5 + 0.5 * (std::f64::consts::PI * x / RESAMPLE_TAPS as f64).cos();
            let weight = sinc * cutoff * window;
            value += samples[source_index as usize] as f64 * weight;
            weight_sum += weight;
        }
        let normalized = if weight_sum.abs() > 1e-12 {
            value / weight_sum
        } else {
            0.0
        };
        out.push(normalized.round().clamp(-32768.0, 32767.0) as i16);
    }
    let peak = out
        .iter()
        .map(|&sample| (sample as i32).abs())
        .max()
        .unwrap_or(0);
    if peak > 0 && peak != RECORDED_CLIP_PEAK as i32 {
        let scale = RECORDED_CLIP_PEAK as f64 / peak as f64;
        for sample in &mut out {
            let scaled = (*sample as f64 * scale).round();
            *sample = scaled.clamp(-32768.0, 32767.0) as i16;
        }
    }
    out
}

fn target_rate(suffix: Option<&str>, e10: f64, e15: f64) -> u32 {
    if suffix.is_some_and(is_dull_clip_variant) && e10 <= CLIP_RATE_DULL_MAX_PERCENT {
        CLIP_RATE_DULL
    } else if e15 > CLIP_RATE_BRIGHT_CUTOFF_PERCENT {
        CLIP_RATE_FULL
    } else {
        CLIP_RATE_MIN_CRACK
    }
}

fn suffix_of(path: &Path, root: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let first = relative.components().next()?.as_os_str().to_string_lossy();
    if first == "attachment_sounds" {
        let stem = path.file_stem()?.to_string_lossy();
        let (_, suffix) = stem.rsplit_once('_')?;
        Some(suffix.to_string())
    } else if first == "reloads" {
        Some("reload".to_string())
    } else if relative.components().count() == 1 {
        Some("shot".to_string())
    } else {
        None
    }
}

fn collect_wavs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == "reloads" || name == "attachment_sounds")
            {
                continue;
            }
            collect_wavs(&path, out);
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
        {
            out.push(path);
        }
    }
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
        })
        .join("sound-clips");
    let mut paths = Vec::new();
    collect_wavs(&root, &mut paths);
    let mut counts = [0usize; 3];
    let mut bytes_before = 0u64;
    let mut bytes_after = 0u64;
    let mut kept_already = 0usize;
    for path in &paths {
        let suffix = suffix_of(path, &root);
        let wav = read_wav(path).unwrap_or_else(|error| panic!("{error}"));
        if wav.rate != CLIP_RATE_FULL {
            kept_already += 1;
            continue;
        }
        let (e10, e15) = spectral_bands(&wav.samples, wav.rate);
        let target = target_rate(suffix.as_deref(), e10, e15);
        let before_bytes = wav.samples.len() * 2 + 44;
        if target == CLIP_RATE_FULL {
            counts[2] += 1;
            bytes_before += before_bytes as u64;
            bytes_after += before_bytes as u64;
            continue;
        }
        let mut resampled = resample(&wav.samples, wav.rate, target);
        if !trim_and_normalize_clip(&mut resampled) {
            panic!("{}: resampled clip is silent", path.display());
        }
        write_wav(path, &resampled, target).unwrap_or_else(|error| panic!("{error}"));
        counts[if target == CLIP_RATE_DULL { 0 } else { 1 }] += 1;
        bytes_before += before_bytes as u64;
        bytes_after += (resampled.len() * 2 + 44) as u64;
    }
    let saved = bytes_before.saturating_sub(bytes_after);
    println!(
        "sound rate: {} clips scanned; {} -> {} Hz: {}; {} -> {} Hz: {}; kept {} Hz: {}; already lowered: {}; raw bytes {} -> {} (saved {}, {:.1}%)",
        paths.len(),
        CLIP_RATE_FULL,
        CLIP_RATE_DULL,
        counts[0],
        CLIP_RATE_FULL,
        CLIP_RATE_MIN_CRACK,
        counts[1],
        CLIP_RATE_FULL,
        counts[2],
        kept_already,
        bytes_before,
        bytes_after,
        saved,
        100.0 * saved as f64 / bytes_before.max(1) as f64
    );
    println!(
        "sound rate policy: dull variants with >10 kHz energy <= {}% -> {} Hz; other clips with >15 kHz energy > {}% -> {} Hz; minimum for non-dull clips {} Hz",
        CLIP_RATE_DULL_MAX_PERCENT,
        CLIP_RATE_DULL,
        CLIP_RATE_BRIGHT_CUTOFF_PERCENT,
        CLIP_RATE_FULL,
        CLIP_RATE_MIN_CRACK
    );
}
