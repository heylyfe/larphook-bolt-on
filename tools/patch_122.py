"""One-off patch for 1.2.2: the rotation test and the design doc.

Runs in CI, where the repository can be written. Every anchor must match, or the
script stops before it changes anything.
"""

import pathlib
import sys


def swap(text, old, new):
    if old not in text:
        raise SystemExit(f"anchor missing: {old[:70]!r}")
    return text.replace(old, new, 1)


TESTS = pathlib.Path("tests/bolt_on.rs")
DOC = pathlib.Path("docs/ATTACHMENTS_MOD.md")

tests = TESTS.read_text()

# 1. The play request now asks for the first variant of the case.
tests = swap(
    tests,
    'name: "assets/sounds/shot.suppressed.wav".to_owned(),',
    'name: "assets/sounds/shot.suppressed.1.wav".to_owned(),',
)

# 2. The index now lists three files per case, so the check accepts any of them.
tests = swap(
    tests,
    """        let file = index_files.get(sound).expect("the index lists the sound");
        assert_eq!(
            pair.1,
            format!("assets/sounds/{file}"),
            "{sound}: the mod must use the file in assets/sounds/index.json"
        );
""",
    """        // The index lists three files per case, so the mod may use any of them.
        let case_files: Vec<&str> = index_files
            .iter()
            .filter(|(id, _)| id.rsplit_once('.').map(|(case, _)| case) == Some(sound))
            .map(|(_, file)| file.as_str())
            .collect();
        assert!(
            !case_files.is_empty(),
            "{sound}: the index lists no file for this case"
        );
        let name = pair
            .1
            .strip_prefix("assets/sounds/")
            .expect("a package path");
        assert!(
            case_files.contains(&name),
            "{sound}: the mod asked for {name}, which is not one of {case_files:?}"
        );
""",
)

# 3. A new test: four shots use the three variants of the case, then wrap.
NEW_TEST = """/// Each shot asks for the next variant of its case, and the fourth wraps back
/// to the first, so a burst of fire does not repeat one file.
#[test]
fn repeated_shots_cycle_through_the_variants() {
    let harness = Harness::new(Rc::new(RefCell::new(HashMap::new())));
    harness.load();
    for shot in 1..=4 {
        let out = harness.eval(
            r#"local handle, why = BoltOn.fire({ muzzle = "muzzle.suppressor" })
return tostring(handle ~= nil) .. "|" .. tostring(why)"#,
        );
        assert_eq!(out, "true|nil", "shot {shot} asked the host for its sound");
    }
    let names: Vec<String> = harness
        .audio
        .calls()
        .iter()
        .map(|call| match call {
            AudioCall::Play { name, .. } => name.clone(),
            other => panic!("a shot must only play a sound, got {other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        [
            "assets/sounds/shot.suppressed.1.wav",
            "assets/sounds/shot.suppressed.2.wav",
            "assets/sounds/shot.suppressed.3.wav",
            "assets/sounds/shot.suppressed.1.wav",
        ],
        "four shots use the three variants, then wrap around"
    );
    assert!(
        (harness.audio.master_volume() - 1.0).abs() < f32::EPSILON,
        "the master volume stays where the player left it"
    );
    assert!(
        harness.errors.borrow().is_empty(),
        "{:?}",
        harness.errors.borrow()
    );
}

"""
tests = swap(
    tests,
    "#[test]\nfn a_missing_prompt_permission_registers_nothing() {",
    NEW_TEST + "#[test]\nfn a_missing_prompt_permission_registers_nothing() {",
)

TESTS.write_text(tests)

doc = DOC.read_text()
doc = swap(doc, "The Bolt-On suite has 33 tests", "The Bolt-On suite has 34 tests")
doc = swap(
    doc,
    "| `a_shot_is_requested_through_the_audio_host` | one play request at the default volume, and no master-volume change |",
    "| `a_shot_is_requested_through_the_audio_host` | one play request at the default volume, and no master-volume change |\n"
    "| `repeated_shots_cycle_through_the_variants` | four shots use the three variants of the case in turn, then wrap, and the volume stays |",
)
doc = swap(
    doc,
    """`tools/make_sounds.py` makes four gunshot sounds with the standard library
only, and it is deterministic: the same bytes on every run. Each file is 44.1
kHz, mono, 16-bit PCM and under 200 KB, and its tail fades to zero.

| File | Bytes | Use |
|---|---|---|
| `shot.plain.wav` | 54,728 | no muzzle or barrel part |
| `shot.suppressed.wav` | 79,424 | `muzzle.suppressor` or `muzzle.oilcan` |
| `shot.compensated.wav` | 48,554 | `muzzle.compensator` or `muzzle.brake` |
| `shot.long-barrel.wav` | 68,840 | `barrel.long` |

`assets/sounds/index.json` lists each sound and where it is used. `BoltOn.fire`
reads that index and asks `Larp.Audio.play` for the matching file, at the
default volume; it never changes the master volume. A shot with a suppressor or
an oil can is suppressed, a compensator or a brake is compensated, a long
barrel has its own sound, and every other part or no part at all keeps the
plain shot. A refused permission or capability is not an error: the mod stays
quiet.

**Nothing is heard yet.** The loader has no audio hook, so the only backend is
a null one that records the request. The mod does not pretend to play anything.
The test `every_sound_listed_exists_and_is_a_valid_wav` in `tests/sounds.rs`
checks that each listed file exists, is a valid 44.1 kHz mono 16-bit WAV,
matches its declared size and length, and that the folder holds no unlisted
`.wav`.""",
    """`tools/make_sounds.py` makes the gunshot sounds with the standard library only,
and it is deterministic: the same bytes on every run. Each shot is three layers
added together: a short mechanical click, a body of filtered noise with a fast
attack and a low thump, and a quiet room tail. Each file is 44.1 kHz, mono,
16-bit PCM and under 200 KB, and it ends on a fade.

Each of the four cases has three variants. The variants of a case share the
length and the shape and differ in their noise seeds and their body pitch, so a
burst of fire does not sound identical. The script writes `index.json` too, so
the list cannot drift from the files.

| Files | Bytes each | Seconds | Use |
|---|---|---|---|
| `shot.plain.1-3.wav` | 54,728 | 0.62 | no muzzle or barrel part |
| `shot.suppressed.1-3.wav` | 83,834 | 0.95 | `muzzle.suppressor` or `muzzle.oilcan` |
| `shot.compensated.1-3.wav` | 44,144 | 0.50 | `muzzle.compensator` or `muzzle.brake` |
| `shot.long-barrel.1-3.wav` | 70,604 | 0.80 | `barrel.long` |

The suppressed shot is duller than the plain shot and its tail is longer. The
compensated shot is sharper and its tail is shorter. The long-barrel shot is
deeper. `docs/SOUNDS.md` gives a row for every muzzle and barrel part.

`assets/sounds/index.json` lists each file and where it is used. `BoltOn.fire`
reads that index and asks `Larp.Audio.play` for the next variant of the case, at
the default volume; it never changes the master volume. A shot with a suppressor
or an oil can is suppressed, a compensator or a brake is compensated, a long
barrel has its own sound, and every other part or no part at all keeps the
plain shot. A refused permission or capability is not an error: the mod stays
quiet.

**Nothing is heard yet.** The loader has no audio hook, so the only backend is
a null one that records the request. The mod does not pretend to play anything.
The test `every_sound_listed_exists_and_is_a_valid_wav` in `tests/sounds.rs`
checks that each listed file exists, is a valid 44.1 kHz mono 16-bit WAV,
matches its declared size and length, that the three variants of a case differ
and share one length band, and that the folder holds no unlisted `.wav`. It
also measures the zero-crossing rate of each case, so the dull, sharp and deep
shapes above are measured and not only claimed.""",
)
doc = swap(
    doc,
    """`tests/sounds.rs` holds one more test,
`every_sound_listed_exists_and_is_a_valid_wav`, which checks the four shot
sounds and `assets/sounds/index.json`.""",
    """`tests/sounds.rs` holds one more test,
`every_sound_listed_exists_and_is_a_valid_wav`, which checks the twelve shot
files, the three variants of each case and `assets/sounds/index.json`.""",
)
DOC.write_text(doc)

print("patched tests/bolt_on.rs and docs/ATTACHMENTS_MOD.md")
