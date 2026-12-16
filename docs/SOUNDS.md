# Attachment sounds

The plugin has two sound sources. Real recorded clips ship in `sound-clips/`
and install under `assets/` in the same layout: 54 shot clips at the root,
53 reload clips in `reloads/`, and 863 attachment variants in
`attachment_sounds/` (618 shot variants across 58 guns, 245 magazine variants
across 49 guns). All recorded clips are mono 16-bit PCM at a content-optimized
sample rate: 22,050 Hz for proven-dull variants, 32,000 Hz otherwise, or
44,100 Hz where the clip's top end needs the full band. Startup scans filenames
only and logs one line per gun with its clip
names and variant count. Startup does not read the clip bytes. When a fitted
part is attached or swapped, the runtime resolves and preloads that part's
shot and reload clips once, logging `sound preload: preloaded <n> clip(s) for
fitted parts: ...`, so the first firing tick does not read or decode a WAV.
The process cache in `audio.rs` holds at most **8 MiB (8,388,608 bytes)** of
WAV bytes with least-recently-used eviction; each eviction logs
`sound cache: evicted <clip> (<bytes> bytes) to load <new clip>; cache ...`.
Steady warm ticks allocate nothing. On the optimized layout the fake-host test that loads and plays all 970 clips measured a worst clip tick of **345.75 µs** and an average of **35.94 µs** (16 ms budget), with the cache holding 8,369,282 of 8,388,608 bytes (51 entries, 919 evictions, 970 disk reads). No runtime pitch/gain transform was added, so its tick cost is 0.

All 970 recorded clips are mono 16-bit PCM. Each clip is trimmed of edge
silence at -20 dB below its own peak, keeps 2 ms of leading pad, and gets a 5 ms
linear fade on the tail after the last audible frame. Stock shot and reload
clips are normalized to a peak of 16384 (-6.02 dBFS, half scale) and are not
changed by the loudness pass. Attachment variants are gain-matched to the
stock clip for the same gun: non-suppressor shot clips stay within 1 dB, brakes
sit 1 to 2 dB louder, suppressors and oil cans sit 8 to 14 dB quieter, and
magazine reload clips stay within 1 dB of the stock reload. Their peaks stay at
or below -1 dBFS, with no clipping. The trim pass cut the recorded bank from
100,338,114 to 79,620,140 unpacked bytes (79.3%).

A content pass then lowers the sample rate only where the spectrum allows it.
Each clip's Hann-windowed spectrum is measured in 4096-sample frames (50%
overlap):

- Dull variants (`suppressor`, `oilcan`, `long-barrel`, `heavy-barrel`) with
  at most **0.05%** of their energy above 10 kHz drop to **22,050 Hz** (215
  clips; 22,050 Hz Nyquist is 11,025 Hz, and the selected clips have under
  0.04% of their energy above 11,025 Hz).
- Any clip with more than **0.50%** of its energy above 15 kHz stays at
  **44,100 Hz** (85 clips with the brightest top end).
- All other clips use **32,000 Hz** (670 clips; Nyquist 16 kHz; windowed-sinc
  resampling low-pass filters at 0.97 of the new Nyquist).

Only the four dull variant families may go below 32,000 Hz, so every
sharp-crack clip keeps at least 32 kHz. Resampled clips are re-trimmed and
re-normalized to the common 16384 peak, then the loudness pass
(`python3 tools/sound_audit.py --fix`) applies the per-part targets. Raw
recorded bytes drop from 79,620,140 to **59,454,748** bytes (saved
**20,165,392 bytes, 25.3%**). The
built package is **63,918,535 bytes**, saving **15,661,197 bytes** from the
previous 79,579,732-byte package. The pack limit is **79,000,000 bytes**,
leaving **15,081,465 bytes (15.1 MB)** of headroom. `docs/SOUND-AUDIT.md` has
the size table, rate distribution and largest clips.

Duplicate and pitch/gain checks found no safe merges. All 970 clips have unique
SHA-256 PCM hashes. An equal-rate, equal-frame near-identical scan with a
tolerance of 8 int16 LSB found 0 groups. The five base-less fallback guns use a
small pitch offset, but their variants are not pure pitch/gain copies of the
fallback base's variants: best pitch+gain alignment still leaves 8.7-30%
residual waveform error, so merging them would change the sound. No clip was
merged and no runtime pitch/gain transform was added (0 bytes saved, 0 tick
cost). All 970 files stay individually addressable.

A gun with no attachments, or with only optic or cosmetic parts, keeps the
game's own shot and reload sound and the mod plays nothing. When a fitted
muzzle, barrel or magazine part that has a sound recipe changes the sound, the
plugin identifies the held gun at runtime and picks that gun's variant clip for
the fitted part. Every gun that supports a sound-changing slot (58 of 59;
Coil Shocker supports none) has a clip for every part in that slot, so no
supported loadout uses a recipe fallback. If the gun cannot be matched or a
clip file is missing, the safe fallback is the recipe WAVs described below.

The runtime gets the current weapon entity from `GetCurWpnEnt` and matches the
gun to one of the 59 ids in `assets/guns/guns.json`. Matching is exact and uses
the game display name (including the shipped `[gun_ids]` table in `config.toml`),
the gun's model key, or the exact game weapon hash. A model key shared by more
than one variant is never guessed: the mod keeps the recipe fallback. Each gun
change logs once `sound clip: matched <game name> -> <gun id>`, or
`sound clip: no gun match for "<game name>", using recipes`. A hand-written
`gun = "<id>"` line in `config.toml` still works as an override.

Startup logs the summary: 58 guns have an attachment clip, 1 has no clip and
uses recipes (Coil Shocker, which supports no sound-changing slot), and any
gun-name matches that failed. The shipped `config.toml` maps all 59 list names
to their gun ids in `[gun_ids]`, so clips work even before runtime matching runs.
Five guns with no own base recording (`Arras Flasher`, `Pistol*`,
`Assault Rifle*`, `Shotgun*`, `Arras Bullhead`) use a class-equivalent base
with a small pitch offset for their variants; `docs/SOUND-AUDIT.md` lists
them and says why their per-gun base clips cannot be filled.

The recipe fallback ships two base WAVs and builds every attachment case from
them:

- `assets/sounds/base/shot.wav` — the one base shot, 0.25 s, 22.05 kHz mono 16-bit.
- `assets/sounds/base/reload.wav` — the one base reload, 0.10 s, 22.05 kHz mono 16-bit.

At load time Rust reads the base files, builds one plain 16-bit PCM WAV per
attachment case into `assets/sounds/generated/`, and the playback code reads
those files. The base files are never changed. No AI, no new recording and no
extra crate are used.

Every shot recipe is **three layers added together**:

1. **Body** — the base shot, filtered and (for the long barrel) pitched.
2. **Action** — the base shot's short mechanical click (its first 35 ms in the
   click band), with its own level. It stays audible when the body is filtered
   down, so suppressed parts still sound like a real gun.
3. **Signature** — one unique element for that part: gas hiss, a narrow peak,
   an echo, a slap, a snap, a tick, a thump, or the magazine clunk, tick and
   drum rattle.

Magazine recipes start from `reload.wav` instead of the shot: the reload is the
body, then a heavy low clunk, a small part tick and, for the drum, a metallic
rattle. The reload sound is kept, not replaced.

Every generated sound is normalised to a loudness target within **2 LU of the
base shot** (K-weighted, mono), held at or below **-1 dBFS peak** with a soft
limiter, given a **10 ms cosine fade** at the end, and written without clipping.
The table below is `SOUND_TABLE` in `native/bolt-on-mod/src/sound.rs`.

## Recipes and filter chain

The filter chain runs on the body first, then the action click is mixed in,
then the signature is added. "2 poles" means two passes of the one-pole filter.
High-pass removes lows; low-pass removes highs; high lift adds a filtered copy
of the highs at the listed dB.

| Part | Case | Length | Filter chain on the body | Action click | Signature layer | Plain words |
| --- | --- | --- | --- | --- | --- | --- |
| `muzzle.suppressor` | `suppressed` | 0.40 s | low-pass 700 Hz, 2 poles, body -5 dB | -14 dB | gas hiss 2.5–6 kHz, -30 dBFS, 0.11 s decay | Dull low thump with a kept action click and a very low gas hiss. Short 0.4 s tail. |
| `muzzle.oilcan` | `oilcan` | 0.40 s | low-pass 700 Hz, 2 poles, body -5 dB | -14 dB | hiss 2.5–6 kHz at -27 dBFS; narrow 1.2 kHz peak at -2 dBFS, 25 ms decay; echoes at 35 ms (0.20 gain) and 70 ms (0.12 gain) | The suppressor recipe plus an obvious 1.2 kHz ring and two weak echoes. 1.47 LU louder than the suppressor. |
| `muzzle.brake` | `brake` | 0.21 s | high-pass 120 Hz, 2 poles, body +5 dB, light 2:1 compression | -14 dB | 20 ms slap echo, 0.30 gain | Loud, sharp crack with the low body trimmed, a short slap and a shorter tail than base. |
| `muzzle.compensator` | `compensated` | 0.17 s | high-pass 200 Hz, 3 poles, body +2 dB | -5 dB | forward crack from the base shot's first 30 ms above 1.5 kHz, -1 dBFS, 4 ms decay | Tighter and brighter than the brake. Almost no low end, the crack is pushed forward, minimal tail. |
| `muzzle.flashhider` | `hider` | 0.25 s | high lift +6 dB above 2.2 kHz, body 0 dB | -10 dB | high air noise 5–8 kHz, -28 dBFS, 0.06 s decay | The base shot with a brighter top end, same level and length, mild. |
| `muzzle.choke` | `choke` | 0.24 s | low-pass 6 kHz, 1 pole, high-pass 160 Hz, 1 pole, body +1 dB, pitch +15% | -9 dB | tight band noise 1.1–2.6 kHz, -8 dBFS, 30 ms decay | Tighter bore than a plain muzzle: slightly muffled top end with higher pitch and a short tight choke burst; no suppressor hiss. |
| `barrel.long` | `long-barrel` | 0.36 s | pitch down 4% (ratio 0.96), low-pass 3 kHz, 2 poles, body +2 dB | -18 dB | soft echo at 90 ms, 0.22 gain | Deeper and slower, with a soft 90 ms echo for a longer boom. |
| `barrel.short` | `short-barrel` | 0.20 s | high-pass 150 Hz, 1 pole, body +3 dB | -12 dB | short noise snap 0.7–3.5 kHz, -6 dBFS, 20 ms decay | Cuts a little below 150 Hz, louder, snappier, with a shorter tail than base. |
| `barrel.match` | `match-barrel` | 0.175 s | high lift +1.5 dB above 4.5 kHz, body 0 dB | -20 dB | short clean ring at 1.6 kHz, -6 dBFS, 20 ms decay | Trims the tail about 30%, adds a slight high lift, same level, with a clean match ring. |
| `barrel.heavy` | `heavy-barrel` | 0.25 s | low-pass 1.9 kHz, 2 poles, body 0 dB | -11 dB | low thump at 80 Hz, -8 dBFS, 35 ms decay | Duller and heavier than the base, with a soft low thump. |
| `barrel.light` | `light-barrel` | 0.22 s | high-pass 400 Hz, 2 poles, high lift +6 dB above 3.5 kHz, body 0 dB | -9 dB | high air noise 4.5–8 kHz, -26 dBFS, 0.035 s decay | Thin and bright, with a short high sizzle. |
| `magazine.extended` | `reload-extended` | 0.30 s | base reload unchanged | — | low clunk 118 Hz at 30 ms, -9 dBFS, 50 ms decay; tick 3.6 kHz at -11 dBFS, 15 ms | Reload plus a deep clunk and a short high tick. |
| `magazine.drum` | `reload-drum` | 0.38 s | base reload unchanged | — | low clunk 90 Hz at 25 ms, -8 dBFS, 60 ms decay; tick 3.8 kHz at -16 dBFS; metallic rattle 2.1/3.17/4.43/5.62 kHz, -3 dBFS, 55 Hz flutter | Reload plus a deep clunk and an obvious metallic drum rattle. |
| `magazine.quickdraw` | `reload-quickdraw` | 0.22 s | base reload unchanged | — | low clunk 135 Hz at 12 ms, -11 dBFS, 32 ms decay; tick 3.6 kHz at -12 dBFS, 7 ms | Quick, light clunk and a very short tick. |
| `magazine.taped` | `reload-taped` | 0.27 s | base reload unchanged | — | low clunk 98 Hz at 28 ms, -10 dBFS, 60 ms decay; dull tick 850 Hz at -28 dBFS, 12 ms | Reload plus a full low clunk and a muted tick. |
| `magazine.belt` | `reload-belt` | 0.33 s | base reload unchanged | — | low clunk 112 Hz at 38 ms, -9 dBFS, 55 ms decay; tick 3.5 kHz at -9 dBFS, 30 ms | Reload plus a clunk and a longer light metal tick. |

The `muzzle` and `barrel` parts set the shot sound; the fitted part is chosen
from the shot table in table order (first match wins). The `magazine` parts set
the reload sound; without a matching magazine the shipped reload plays. A
loaded shot with no listed part uses the base shot unchanged.

## How to change one

All numbers are in `SOUND_TABLE` in `native/bolt-on-mod/src/sound.rs`. Edit the
one `SoundSpec` row for that part and rebuild the plugin with
`powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1`.
No new file or crate is needed.

- Change the **body** with `low_pass_hz`, `low_pass_poles`, `high_pass_hz`,
  `high_pass_poles`, `high_lift_hz`, `high_lift_db`, `body_gain_db`, `pitch`
  and `compress`.
- Change the **action click** with `action_db` (dBFS peak; `-14.0` is the
  suppressor level).
- Change the **signature** with the fields in `signature`: for example change
  `Signature::Oilcan { peak_hz: 1200.0, peak_db: -2.0, .. }` to move or soften
  the oil can ring, or `rattle_db: Some(-3.0)` in `magazine.drum` to make the
  rattle louder or quieter (`None` removes it).
- Change the **length** with `seconds`. The base shot is 0.25 s and the base
  reload is 0.10 s; use a longer value only when the recipe adds a tail.
- `loudness_offset_lu` is the target relative to the base shot and is clamped
  to ±2 LU. `finalize` keeps the peak under -1 dBFS and applies the 10 ms fade.

After editing, run
`cargo test --manifest-path native/bolt-on-mod/Cargo.toml --test sound_recipes`
to regenerate and check every part. The test measures the averaged magnitude
spectrum of each generated WAV, its spectral centroid, its peak, its loudness,
its final fade, and that the suppressor keeps energy in the 1–2.5 kHz click
band. Every pair of the 16 parts must differ by at least 60 Hz in centroid and
0.08 in spectral distance; every shot must differ from the base shot and every
magazine from the base reload. Missing recorded variants can be filled from the
base clips with `cargo run --release --manifest-path native/bolt-on-mod/Cargo.toml --example generate_sound_clips`, then
`cargo run --release --manifest-path native/bolt-on-mod/Cargo.toml --example optimize_sound_clips` lowers any newly generated 44.1 kHz clip with the same content policy, then `python3 tools/sound_audit.py --fix` (or `python tools\sound_audit.py --fix` on Windows) re-applies the loudness targets to the attachment variants; `python3 tools/sound_audit.py` checks full coverage, the content-optimized sample-rate policy, the loudness rule and the 16-bit format gate and writes `docs/SOUND-AUDIT.md`.

A user can also override a sound without touching the code: put your own WAVs
in a `SideArmSounds` folder (shots) or a `PistolReloads` folder (reloads). Those
files win over the generated cases when present.
