// The sounds in `assets/sounds/` must be real, playable WAV files that match
// `index.json`, and each case must have three variants that differ. The mod
// cannot play them yet, so this test is the only proof that the files are
// sound. It has no dependencies beyond serde_json.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

const MAX_BYTES: usize = 204800;
const RATE: u32 = 44100;
const CHANNELS: u16 = 1;
const BITS: u16 = 16;
/// Every shot stays inside this length band, in seconds.
const SHORTEST: f64 = 0.40;
const LONGEST: f64 = 1.20;
const VARIANTS: usize = 3;

struct Wav {
    data_offset: usize,
    data_len: u32,
}

impl Wav {
    fn frames(&self) -> u32 {
        self.data_len / u32::from(CHANNELS) / (u32::from(BITS) / 8)
    }

    fn seconds(&self) -> f64 {
        f64::from(self.frames()) / f64::from(RATE)
    }

    /// The average number of times the wave crosses zero in one frame. A higher
    /// number is a brighter, sharper sound; a lower number is deeper or duller.
    fn zero_crossing_rate(&self, bytes: &[u8]) -> f64 {
        let data = &bytes[self.data_offset..self.data_offset + self.data_len as usize];
        let mut crossings = 0_u64;
        let mut previous = 0_i16;
        let mut first = true;
        let (samples, _) = data.as_chunks::<2>();
        for pair in samples {
            let sample = i16::from_le_bytes(*pair);
            if !first && ((sample < 0) != (previous < 0)) {
                crossings += 1;
            }
            previous = sample;
            first = false;
        }
        crossings as f64 / f64::from(self.frames())
    }

    /// The decay to -20 dB, in seconds: the time until the loudest sample in a
    /// 5 ms block first falls to a tenth of the loudest block. This is the tail
    /// the docs promise (`docs/GUIDE.md#sounds`), so it is measured here and not
    /// taken from the file length. Plain and compensated now store the same
    /// number of samples and differ in how fast they fall.
    fn decay_to_minus_20db(&self, bytes: &[u8]) -> f64 {
        let data = &bytes[self.data_offset..self.data_offset + self.data_len as usize];
        let block = ((f64::from(RATE) * 0.005).round() as usize).max(1);
        let (samples, _) = data.as_chunks::<2>();
        let mut envelope: Vec<f64> = Vec::new();
        for chunk in samples.chunks(block) {
            if chunk.len() < block {
                break;
            }
            let mut peak = 0.0_f64;
            for pair in chunk {
                let sample = f64::from(i16::from_le_bytes(*pair));
                peak = peak.max(sample.abs());
            }
            envelope.push(peak);
        }
        let top = envelope.iter().copied().fold(0.0_f64, f64::max);
        let gate = top * 0.1;
        for (index, peak) in envelope.iter().enumerate() {
            if *peak <= gate {
                return index as f64 * 0.005;
            }
        }
        envelope.len() as f64 * 0.005
    }
}

/// Reads the RIFF header and the `fmt ` and `data` chunks. Panics with a reason
/// when the file is not a 44.1 kHz mono 16-bit PCM file.
fn read_wav(name: &str, bytes: &[u8]) -> Wav {
    assert!(
        bytes.len() > 44,
        "{name}: the file is too short to be a WAV"
    );
    assert_eq!(&bytes[0..4], b"RIFF", "{name}: no RIFF header");
    assert_eq!(&bytes[8..12], b"WAVE", "{name}: no WAVE tag at byte 8");
    let riff_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(
        riff_len + 8,
        bytes.len(),
        "{name}: the RIFF size does not match the file size"
    );

    let mut fmt = None;
    let mut data = None;
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body = at + 8;
        assert!(
            body + size <= bytes.len(),
            "{name}: a chunk runs past the end"
        );
        match id {
            b"fmt " => {
                assert!(size >= 16, "{name}: the fmt chunk is short");
                let format = u16::from_le_bytes(bytes[body..body + 2].try_into().unwrap());
                let channels = u16::from_le_bytes(bytes[body + 2..body + 4].try_into().unwrap());
                let rate = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().unwrap());
                let bits = u16::from_le_bytes(bytes[body + 14..body + 16].try_into().unwrap());
                assert_eq!(format, 1, "{name}: the audio is not PCM");
                assert_eq!(channels, CHANNELS, "{name}: the channel count");
                assert_eq!(rate, RATE, "{name}: the sample rate");
                assert_eq!(bits, BITS, "{name}: the sample size");
                fmt = Some(());
            }
            b"data" => data = Some((body, size as u32)),
            _ => {}
        }
        at = body + size + (size % 2);
    }
    assert!(fmt.is_some(), "{name}: no fmt chunk");
    let (data_offset, data_len) = data.unwrap_or_else(|| panic!("{name}: no data chunk"));
    assert!(data_len > 0, "{name}: the data chunk is empty");
    Wav {
        data_offset,
        data_len,
    }
}

/// `shot.suppressed.2` becomes `shot.suppressed`.
fn case_of(id: &str) -> &str {
    match id.rsplit_once('.') {
        Some((case, number)) if number.chars().all(|c| c.is_ascii_digit()) => case,
        _ => id,
    }
}

#[test]
fn every_sound_listed_exists_and_is_a_valid_wav() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let folder = root.join("assets/sounds");
    let text =
        fs::read_to_string(folder.join("index.json")).expect("read assets/sounds/index.json");
    let json: Value = serde_json::from_str(&text).expect("parse assets/sounds/index.json");

    assert_eq!(
        json["schema_version"].as_u64(),
        Some(1),
        "the schema version"
    );
    assert!(
        json["playback"]
            .as_str()
            .is_some_and(|text| text.contains("none")),
        "the index must say that the mod cannot play the sounds yet"
    );
    let sounds = json["sounds"].as_array().expect("a sounds array");

    let cases = [
        "shot.plain",
        "shot.suppressed",
        "shot.compensated",
        "shot.long-barrel",
    ];
    assert_eq!(
        sounds.len(),
        cases.len() * VARIANTS,
        "the index lists three variants of each of the four cases"
    );

    let mut ids = BTreeSet::new();
    let mut files = BTreeSet::new();
    // Case id to (bytes of the file, the parsed WAV).
    let mut by_case: BTreeMap<String, Vec<(Vec<u8>, Wav)>> = BTreeMap::new();

    for sound in sounds {
        let id = sound["id"].as_str().expect("id");
        let file = sound["file"].as_str().expect("file");
        assert!(ids.insert(id.to_owned()), "{id}: two entries use this id");
        assert!(
            files.insert(file.to_owned()),
            "{id}: {file} is listed twice"
        );
        assert_eq!(
            sound["channels"].as_u64(),
            Some(CHANNELS as u64),
            "{id}: channels"
        );
        assert_eq!(
            sound["sample_rate"].as_u64(),
            Some(RATE as u64),
            "{id}: sample rate"
        );
        assert_eq!(sound["bits"].as_u64(), Some(BITS as u64), "{id}: bits");
        assert!(
            sound["use"]
                .as_str()
                .is_some_and(|use_text| !use_text.is_empty()),
            "{id}: no use text"
        );
        assert_eq!(
            file,
            format!("{id}.wav"),
            "{id}: the file must be named after the id"
        );

        let path = folder.join(file);
        let bytes = fs::read(&path)
            .unwrap_or_else(|error| panic!("{id}: read {}: {error}", path.display()));
        assert!(
            bytes.len() < MAX_BYTES,
            "{id}: {} bytes is over the limit",
            bytes.len()
        );
        assert_eq!(
            sound["bytes"].as_u64(),
            Some(bytes.len() as u64),
            "{id}: the bytes field does not match the file"
        );

        let wav = read_wav(id, &bytes);
        let seconds = (wav.seconds() * 1000.0).round() / 1000.0;
        let listed = sound["seconds"].as_f64().expect("seconds");
        let measured = format!("{:.3}", wav.seconds());
        assert!(
            (listed - seconds).abs() < 0.0005,
            "{id}: index.json says {listed} s, the file is {measured} s"
        );
        by_case
            .entry(case_of(id).to_owned())
            .or_default()
            .push((bytes, wav));
    }

    // Every case has three variants, and the variants are the same length.
    for case in cases {
        let variants = by_case
            .get(case)
            .unwrap_or_else(|| panic!("{case}: the index lists no file for this case"));
        assert_eq!(
            variants.len(),
            VARIANTS,
            "{case}: {} variants, not {VARIANTS}",
            variants.len()
        );
        let seconds = variants[0].1.seconds();
        let band = format!("{:.2}", seconds);
        assert!(
            (SHORTEST..=LONGEST).contains(&seconds),
            "{case}: {band} s is outside the {SHORTEST} to {LONGEST} s band"
        );
        for (index, (_, wav)) in variants.iter().enumerate() {
            let variant = format!("{:.3}", wav.seconds());
            let first = format!("{:.3}", seconds);
            assert!(
                (wav.seconds() - seconds).abs() < 0.0005,
                "{case}: variant {} is {variant} s, variant 1 is {first} s",
                index + 1
            );
        }
    }

    // The variants of a case differ from each other in their samples.
    for case in cases {
        let variants = &by_case[case];
        for left in 0..variants.len() {
            for right in (left + 1)..variants.len() {
                assert_ne!(
                    variants[left].0,
                    variants[right].0,
                    "{case}: variant {} and variant {} are the same sound",
                    left + 1,
                    right + 1
                );
            }
        }
    }

    // The shapes must stay in the order the docs promise. A duller sound crosses
    // zero less often; a sharper one crosses more often; a deeper one less.
    let brightness = |case: &str| -> f64 {
        let variants = &by_case[case];
        variants
            .iter()
            .map(|(bytes, wav)| wav.zero_crossing_rate(bytes))
            .sum::<f64>()
            / variants.len() as f64
    };
    let seconds = |case: &str| by_case[case][0].1.seconds();
    let decay = |case: &str| -> f64 {
        let variants = &by_case[case];
        variants
            .iter()
            .map(|(bytes, wav)| wav.decay_to_minus_20db(bytes))
            .sum::<f64>()
            / variants.len() as f64
    };

    assert!(
        brightness("shot.suppressed") < brightness("shot.plain"),
        "the suppressed shot must be duller than the plain shot"
    );
    assert!(
        brightness("shot.compensated") > brightness("shot.plain"),
        "the compensated shot must be sharper than the plain shot"
    );
    assert!(
        brightness("shot.long-barrel") < brightness("shot.plain"),
        "the long-barrel shot must be deeper than the plain shot"
    );
    assert!(
        seconds("shot.suppressed") > seconds("shot.plain"),
        "the suppressed shot must have a longer tail than the plain shot"
    );
    assert!(
        decay("shot.compensated") < decay("shot.plain"),
        "the compensated shot must fall to -20 dB sooner than the plain shot"
    );

    let expected: Vec<String> = cases
        .iter()
        .flat_map(|case| (1..=VARIANTS).map(move |n| format!("{case}.{n}")))
        .collect();
    let order: Vec<String> = sounds
        .iter()
        .map(|sound| sound["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(order, expected, "the index lists the cases in order");

    for entry in fs::read_dir(&folder).expect("read assets/sounds") {
        let path = entry.expect("a folder entry").path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("wav") {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            assert!(
                files.contains(&name),
                "{name} is in assets/sounds but not in index.json"
            );
        }
    }
}
