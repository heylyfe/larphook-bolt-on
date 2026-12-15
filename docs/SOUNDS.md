# Attachment sounds

The plugin ships two WAVs:

- `assets/sounds/base/shot.wav` — the one base shot.
- `assets/sounds/base/reload.wav` — the one base reload.

At load time Rust reads the base shot, applies one row of the filter table in
`native/bolt-on-mod/src/sound.rs`, and writes a plain 16-bit PCM WAV for each
attachment case into `assets/sounds/generated/`. The existing playback code
reads those generated files. The base files are 22.05 kHz mono 16-bit WAV and
are never changed. No AI, no new recording and no extra crate are used.

## What each filter does

| Part | Filter | Plain words |
| --- | --- | --- |
| `muzzle.suppressor` | low-pass 1200 Hz, gain 0.85, 0.30 s tail | Cuts the sharp top and adds a quiet decay: a dull thump with a soft room tail. |
| `muzzle.oilcan` | low-pass 800 Hz, gain 0.70, 0.35 s tail | Darker and quieter than the suppressor, with a longer tail. |
| `muzzle.brake` | high-pass 1400 Hz, gain 1.35, 0.04 s tail | Keeps the crack, throws away the low body and makes it louder. |
| `muzzle.compensator` | high-pass 900 Hz, gain 1.18, 0.06 s tail | A little brighter and louder, with a short tail. |
| `muzzle.flashhider` | high-pass 500 Hz, low-pass 3800 Hz, gain 1.05, 0.02 s tail | Trims the very low and very high edges: a tight, slightly forward shot. |
| `barrel.long` | low-pass 2500 Hz, gain 1.05, 0.22 s tail | Deeper, with a longer decay. |
| `barrel.short` | high-pass 700 Hz, gain 1.16, 0.03 s tail | Brighter and louder, with almost no tail. |
| `barrel.heavy` | low-pass 3000 Hz, gain 1.00, 0.10 s tail | A small low-pass and a short tail. |
| `barrel.light` | high-pass 1100 Hz, gain 1.08, no tail | Brighter, with no added decay. |
| `barrel.match` | high-pass 400 Hz, low-pass 5000 Hz, gain 1.00, 0.04 s tail | A light edge trim and a very short tail. |

The first fitted part in the table wins when a loadout has more than one. A
loadout with no listed part uses the base shot unchanged. `SideArmSounds` and
`PistolReloads` folders still override the generated shot or the base reload
when a user adds them.

## Add a part

1. Add the part id and its numbers to `FILTER_TABLE` in
   `native/bolt-on-mod/src/sound.rs`. Use an existing `case_id` to share a
   sound, or a new one to get its own generated WAV.
2. Add the part to `config.toml` (or a set file) like any other part. No new
   WAV file is needed.
3. Run `cargo test --manifest-path native/bolt-on-mod/Cargo.toml`. The filter
   test checks that each row writes a valid WAV, that low-pass rows are darker,
   high-pass rows are brighter, louder rows have more level, and long tails are
   longer than the base.

The filter is a one-pole low-pass or high-pass, a gain, and a quiet decaying
copy of the filtered shot for the tail. It runs once at load and writes plain
WAV, so the playback path does not change.
