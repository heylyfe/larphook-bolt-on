// The sounds in `assets/sounds/` must be real, playable WAV files that match
// `index.json`. The mod cannot play them yet, so this test is the only proof
// that the files are sound. It has no dependencies beyond serde_json.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

const MAX_BYTES: usize = 204800;
const RATE: u32 = 44100;
const CHANNELS: u16 = 1;
const BITS: u16 = 16;

struct Wav {
    data_len: u32,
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
    let mut data_len = None;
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
            b"data" => data_len = Some(size as u32),
            _ => {}
        }
        at = body + size + (size % 2);
    }
    assert!(fmt.is_some(), "{name}: no fmt chunk");
    let data_len = data_len.unwrap_or_else(|| panic!("{name}: no data chunk"));
    assert!(data_len > 0, "{name}: the data chunk is empty");
    Wav { data_len }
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
    assert_eq!(sounds.len(), 4, "the index lists four sounds");

    let mut ids = BTreeSet::new();
    let mut files = BTreeSet::new();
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
        let seconds = (f64::from(wav.data_len)
            / f64::from(RATE * u32::from(CHANNELS) * (u32::from(BITS) / 8))
            * 1000.0)
            .round()
            / 1000.0;
        let listed = sound["seconds"].as_f64().expect("seconds");
        assert!(
            (listed - seconds).abs() < 0.0005,
            "{id}: index.json says {listed} s, the file is {seconds} s"
        );
    }

    let expected = [
        "shot.plain",
        "shot.suppressed",
        "shot.compensated",
        "shot.long-barrel",
    ];
    let order: Vec<&str> = sounds
        .iter()
        .map(|sound| sound["id"].as_str().unwrap())
        .collect();
    assert_eq!(order, expected, "the index lists the four sounds in order");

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
