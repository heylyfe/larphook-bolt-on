// SPDX-License-Identifier: GPL-3.0-or-later
//! Sound recipe tests: every part must differ from every other part in
//! spectral centroid and spectral shape, the suppressor must keep its click
//! band, loudness must stay within 2 LU of the base, peaks must stay under
//! -1 dBFS and the last 10 ms must fade out.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use bolt_on_mod::config::{filter_for_gun, parse_config};
use bolt_on_mod::sound::{
    gun_clip_file_stem, gun_id_for_game_name, gun_name_for_id, loudness_lu, reload_case, shot_case,
    SoundBank, SourceKind, CLICK_HIGH_HZ, CLICK_LOW_HZ, PEAK_CEILING_DB, SOUND_TABLE,
};

const WINDOW: usize = 1024;
const HOP: usize = 512;
/// Every pair of parts must differ by at least this many Hz in centroid.
const MIN_CENTROID_GAP_HZ: f32 = 60.0;
/// Every pair of parts must differ by at least this much total-variation
/// distance between their normalised averaged magnitude spectra.
const MIN_SPECTRAL_DIFF: f32 = 0.08;
/// A recipe may be deliberately mild against the stock sound (match barrel is
/// a slight high lift), so its distance from the base only has to be audible.
const MIN_BASE_SPECTRAL_DIFF: f32 = 0.06;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn read_wav_samples(path: &Path) -> Vec<f32> {
    let data = fs::read(path).unwrap();
    assert_eq!(&data[0..4], b"RIFF");
    assert_eq!(&data[8..12], b"WAVE");
    let mut at = 12usize;
    while at + 8 <= data.len() {
        let id = &data[at..at + 4];
        let size = u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) as usize;
        if id == b"data" {
            return data[at + 8..at + 8 + size]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| i16::from_le_bytes(*pair) as f32 / 32768.0)
                .collect();
        }
        at += 8 + size + (size & 1);
    }
    panic!("no data chunk in {}", path.display());
}

fn fft(real: &mut [f32], imag: &mut [f32]) {
    let n = real.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let angle = -2.0 * std::f32::consts::PI / len as f32;
        let wlen_r = angle.cos();
        let wlen_i = angle.sin();
        let half = len / 2;
        for start in (0..n).step_by(len) {
            let mut w_r = 1.0f32;
            let mut w_i = 0.0f32;
            for k in 0..half {
                let a = start + k;
                let b = a + half;
                let t_r = real[b] * w_r - imag[b] * w_i;
                let t_i = real[b] * w_i + imag[b] * w_r;
                real[b] = real[a] - t_r;
                imag[b] = imag[a] - t_i;
                real[a] += t_r;
                imag[a] += t_i;
                let next_r = w_r * wlen_r - w_i * wlen_i;
                w_i = w_r * wlen_i + w_i * wlen_r;
                w_r = next_r;
            }
        }
        len <<= 1;
    }
}

/// Average power spectrum over the whole clip, normalised to sum to 1.
fn spectrum(samples: &[f32]) -> Vec<f32> {
    let mut power = vec![0.0f32; WINDOW / 2 + 1];
    let mut frames = 0usize;
    let mut start = 0usize;
    while start < samples.len() {
        let mut real = vec![0.0f32; WINDOW];
        let mut imag = vec![0.0f32; WINDOW];
        for (index, slot) in real.iter_mut().enumerate() {
            let value = samples.get(start + index).copied().unwrap_or(0.0);
            let hann = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * index as f32 / (WINDOW - 1) as f32).cos();
            *slot = value * hann;
        }
        fft(&mut real, &mut imag);
        for bin in 1..=WINDOW / 2 {
            power[bin] += real[bin] * real[bin] + imag[bin] * imag[bin];
        }
        frames += 1;
        start += HOP;
    }
    let total: f32 = power.iter().sum();
    let scale = if total > 0.0 { 1.0 / total } else { 0.0 };
    for value in &mut power {
        *value *= scale;
    }
    let _ = frames;
    power
}

fn centroid(power: &[f32], rate: f32) -> f32 {
    let width = rate / WINDOW as f32;
    power
        .iter()
        .enumerate()
        .map(|(bin, value)| bin as f32 * width * value)
        .sum()
}

fn spectral_distance(left: &[f32], right: &[f32]) -> f32 {
    0.5
        * left
            .iter()
            .zip(right.iter())
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
}

fn band_share(power: &[f32], rate: f32, low: f32, high: f32) -> f32 {
    let width = rate / WINDOW as f32;
    power
        .iter()
        .enumerate()
        .filter(|(bin, _)| {
            let hz = *bin as f32 * width;
            hz >= low && hz < high
        })
        .map(|(_, value)| *value)
        .sum()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max)
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

#[test]
fn every_part_pair_differs_in_centroid_and_spectrum_and_suppressor_keeps_click_band() {
    let root = repo_root();
    let bank = SoundBank::load(&root, None);
    let rate = 22050.0f32;
    let base_shot = read_wav_samples(&root.join("assets/sounds/base/shot.wav"));
    let base_reload = read_wav_samples(&root.join("assets/sounds/base/reload.wav"));
    let base_lu = loudness_lu(&base_shot, rate as u32);
    let base_power = spectrum(&base_shot);
    let base_reload_power = spectrum(&base_reload);
    let ceiling = 10f32.powf(PEAK_CEILING_DB / 20.0);

    struct Case {
        id: &'static str,
        samples: Vec<f32>,
        power: Vec<f32>,
        centroid: f32,
        loudness: f32,
        source: SourceKind,
    }

    let mut cases = Vec::new();
    for spec in SOUND_TABLE {
        let path = match spec.source {
            SourceKind::Shot => bank.shot_path(spec.case_id, 1).unwrap(),
            SourceKind::Reload => bank.reload_path_for(Some(spec.case_id), 1).unwrap(),
        };
        let samples = read_wav_samples(&path);
        let power = spectrum(&samples);
        let loudness = loudness_lu(&samples, rate as u32);
        let peak = peak(&samples);
        let centroid = centroid(&power, rate);
        assert!(
            peak <= ceiling + 1e-4,
            "{}: peak {:.3} dB over ceiling",
            spec.case_id,
            20.0 * peak.log10()
        );
        assert!(
            (loudness - base_lu).abs() <= 2.0,
            "{}: {:.2} LU is more than 2 LU from base {:.2} LU",
            spec.case_id,
            loudness,
            base_lu
        );
        assert!(
            samples.last().unwrap().abs() < 0.002,
            "{}: did not fade out on the last 10 ms",
            spec.case_id
        );
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        assert!(
            mean.abs() <= 0.001,
            "{}: DC offset {mean:+.5} is above 0.1% of full scale",
            spec.case_id
        );
        assert_eq!(
            samples.len(),
            (spec.seconds * rate).round() as usize,
            "{}: length changed from the recipe",
            spec.case_id
        );
        println!(
            "recipe: {:<24} centroid {:>6.0} Hz  loud {:>6.2} LU  peak {:>6.2} dB  len {:.3} s",
            spec.case_id,
            centroid,
            loudness - base_lu,
            20.0 * peak.log10(),
            samples.len() as f32 / rate
        );
        cases.push(Case {
            id: spec.case_id,
            samples,
            power,
            centroid,
            loudness,
            source: spec.source,
        });
    }

    // Every pair of parts must be clearly different, in centroid AND in shape.
    let mut min_gap = f32::MAX;
    let mut min_gap_pair = String::new();
    let mut min_diff = f32::MAX;
    let mut min_diff_pair = String::new();
    let mut bad = Vec::new();
    for left in 0..cases.len() {
        for right in (left + 1)..cases.len() {
            let gap = (cases[left].centroid - cases[right].centroid).abs();
            let diff = spectral_distance(&cases[left].power, &cases[right].power);
            if gap < min_gap {
                min_gap = gap;
                min_gap_pair = format!("{} vs {}", cases[left].id, cases[right].id);
            }
            if diff < min_diff {
                min_diff = diff;
                min_diff_pair = format!("{} vs {}", cases[left].id, cases[right].id);
            }
            if gap < MIN_CENTROID_GAP_HZ || diff < MIN_SPECTRAL_DIFF {
                bad.push(format!(
                    "{} vs {}: centroid gap {:.0} Hz, spectral diff {:.3}",
                    cases[left].id, cases[right].id, gap, diff
                ));
            }
        }
    }
    println!(
        "pairs: {} pairs, smallest centroid gap {:.0} Hz ({min_gap_pair}), smallest spectral distance {:.3} ({min_diff_pair})",
        cases.len() * (cases.len() - 1) / 2,
        min_gap,
        min_diff
    );
    assert!(
        bad.is_empty(),
        "pairs not clearly different:\n{}",
        bad.join("\n")
    );

    // Each shot recipe must also differ from the plain base shot, and each
    // magazine recipe from the base reload.
    let mut base_bad = Vec::new();
    for case in &cases {
        let (reference_power, reference_centroid, reference_name) = match case.source {
            SourceKind::Shot => (&base_power, centroid(&base_power, rate), "base shot"),
            SourceKind::Reload => (
                &base_reload_power,
                centroid(&base_reload_power, rate),
                "base reload",
            ),
        };
        let diff = spectral_distance(&case.power, reference_power);
        let gap = (case.centroid - reference_centroid).abs();
        if diff < MIN_BASE_SPECTRAL_DIFF || gap < MIN_CENTROID_GAP_HZ {
            base_bad.push(format!(
                "{} vs {reference_name}: centroid gap {:.0} Hz, spectral diff {:.3}",
                case.id, gap, diff
            ));
        }
    }
    assert!(
        base_bad.is_empty(),
        "recipes not clearly different from base:\n{}",
        base_bad.join("\n")
    );

    // The suppressor must keep energy in the click band (1-2.5 kHz), even
    // with the low-pass body and the very low gas hiss.
    let suppressor = cases
        .iter()
        .find(|case| case.id == "suppressed")
        .expect("suppressor case");
    let click_share = band_share(&suppressor.power, rate, CLICK_LOW_HZ, CLICK_HIGH_HZ);
    let click_rms = rms(&suppressor.samples) * click_share.sqrt();
    println!(
        "suppressor click band {:.0}-{:.0} Hz: share {:.4}, rms {:.4}",
        CLICK_LOW_HZ, CLICK_HIGH_HZ, click_share, click_rms
    );
    assert!(
        click_share >= 0.005,
        "suppressor click band share {click_share:.4} is too low"
    );
    assert!(
        click_rms >= 0.01,
        "suppressor click band rms {click_rms:.4} is too low"
    );

    // The oil can is the suppressor recipe plus a narrow 1.2 kHz peak, weak
    // echoes and a little more level. It must be clearly louder than the can
    // and stay within the same 2 LU window.
    let oilcan = cases.iter().find(|case| case.id == "oilcan").expect("oilcan");
    let louder = oilcan.loudness - suppressor.loudness;
    println!("oilcan vs suppressor: {louder:.2} LU louder");
    assert!(
        louder >= 0.5,
        "oilcan {louder:.2} LU louder than suppressor; must be clearly louder"
    );
    assert!((oilcan.loudness - base_lu).abs() <= 2.0);
}

#[test]
fn all_59_guns_and_sound_parts_map_to_their_own_recorded_clips() {
    let root = repo_root();
    let bank = SoundBank::load(&root, None);
    let config = parse_config(&fs::read_to_string(root.join("config.toml")).unwrap()).unwrap();
    assert_eq!(config.guns.len(), 59, "gun list");
    let mut root_own = 0usize;
    let mut reload_own = 0usize;
    let mut variants_checked = 0usize;
    let mut support_guns = 0usize;
    for gun in &config.guns {
        let id = gun_id_for_game_name(&gun.name)
            .unwrap_or_else(|| panic!("no gun id for {}", gun.name));
        let stem = gun_clip_file_stem(&gun.name);
        if let Some(path) = bank.clips.shots.get(id) {
            assert_eq!(
                path.file_stem().and_then(|name| name.to_str()),
                Some(stem.as_str()),
                "{} root shot clip belongs to another gun: {}",
                gun.name,
                path.display()
            );
            root_own += 1;
        }
        if let Some(path) = bank.clips.reloads.get(id) {
            assert_eq!(
                path.file_stem().and_then(|name| name.to_str()),
                Some(stem.as_str()),
                "{} reload clip belongs to another gun: {}",
                gun.name,
                path.display()
            );
            reload_own += 1;
        }
        let mut gun_variants = 0usize;
        for spec in SOUND_TABLE {
            let variant = spec.clip_variant.expect("recorded variant suffix");
            let slot = spec.part.split('.').next().expect("part slot prefix");
            let mut items = BTreeMap::new();
            items.insert(slot.to_string(), spec.part.to_string());
            match spec.source {
                SourceKind::Shot => assert_eq!(shot_case(&items), spec.case_id, "{}", spec.part),
                SourceKind::Reload => assert_eq!(
                    reload_case(&items),
                    Some(spec.case_id),
                    "{}",
                    spec.part
                ),
            }
            let (kept, _) = filter_for_gun(&items, &config.family, Some(&gun.slots));
            let fits = gun.slots.iter().any(|supported| supported == slot);
            assert_eq!(!kept.is_empty(), fits, "{} fit mismatch for {}", gun.name, spec.part);
            let clip = bank.clip_variant(id, variant);
            if !fits {
                assert!(
                    clip.is_none(),
                    "{} has a {} clip for a part it does not take",
                    gun.name,
                    spec.part
                );
                continue;
            }
            let path = clip.unwrap_or_else(|| {
                panic!("{} ({id}) has no {variant} clip for {}", gun.name, spec.part)
            });
            let expected = format!("{stem}_{variant}.wav");
            assert_eq!(
                path.file_name().and_then(|name| name.to_str()),
                Some(expected.as_str()),
                "{} variant belongs to another gun or part: {}",
                gun.name,
                path.display()
            );
            gun_variants += 1;
            variants_checked += 1;
        }
        if gun_variants > 0 {
            support_guns += 1;
        }
    }
    assert_eq!(root_own, 54, "own recorded root shot clips");
    assert_eq!(reload_own, 53, "own recorded reload clips");
    assert_eq!(variants_checked, 863, "supported sound-part variant clips");
    assert_eq!(support_guns, 58, "guns supporting a sound-changing slot");

    // Every indexed clip is stored under the gun id and variant its filename
    // names, so no lookup can silently return another gun's recorded clip.
    for (id, path) in &bank.clips.shots {
        let stem = gun_clip_file_stem(gun_name_for_id(id).unwrap());
        assert_eq!(path.file_stem().and_then(|name| name.to_str()), Some(stem.as_str()));
    }
    for (id, path) in &bank.clips.reloads {
        let stem = gun_clip_file_stem(gun_name_for_id(id).unwrap());
        assert_eq!(path.file_stem().and_then(|name| name.to_str()), Some(stem.as_str()));
    }
    for (id, map) in &bank.clips.variants {
        let stem = gun_clip_file_stem(gun_name_for_id(id).unwrap());
        for (variant, path) in map {
            let expected = format!("{stem}_{variant}.wav");
            assert_eq!(
                path.file_name().and_then(|name| name.to_str()),
                Some(expected.as_str()),
                "variant index mismatch for {id}/{variant}"
            );
        }
    }
    assert_eq!(bank.clips.variants.get("coil-shocker"), None);
}
