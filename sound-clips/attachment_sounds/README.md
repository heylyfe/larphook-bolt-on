# Bolt-On game audio

The shipped set now has 863 variants across every gun and supported sound part (44.1 kHz mono PCM16, matching each base clip). Use `cargo run --release --manifest-path native/bolt-on-mod/Cargo.toml --example generate_sound_clips` to fill or re-render missing variants from the base clips with the `SOUND_TABLE` recipes; `python3 tools/sound_audit.py` checks the result. The legacy scripts below document the original 8-part measurements.

Run .\make-all-variants.ps1 in PowerShell. The script reads the parent folder by default and writes beside itself. Requires Python with numpy and scipy, plus FFmpeg on PATH or the imageio-ffmpeg package. Reruns overwrite matching renders. Use a clean output folder if changing the source roster, since unrelated or stale files are never automatically deleted.

Every row uses Python/SciPy for all three layers and FFmpeg ebur128 for integrated loudness and true peak. The tick is a 20 ms window around the strongest 2–3.1 kHz transient 30–90 ms into that source. It may contain shot energy. No isolated mechanical tracks or listening test were available. Tick levels below are linear fractions of normalized source peak before mastering.

Part | Body | Tick | Signature | LU change
---|---|---|---|---
suppressor | 700 Hz low-pass, fade by 400 ms | .21 | .12 gas hiss at 2.5–6 kHz | -9
oilcan | suppressed, fade by 510 ms | .21 | same hiss, .47 ring at 1260 Hz falling 20 dB in 191 ms, 35/70 ms taps | -6
brake | 120 Hz high-pass, tanh compression, 80% length | .09 | .53 crack at 2.1–4.7 kHz, 20 ms slap | +4.5
compensator | 200 Hz high-pass, 59 ms envelope | .09 | .85 crack at 3.8–6.8 kHz | +2.4
flashhider | original plus .24 treble above 4.5 kHz | .045 | 6.8–10.5 kHz air raised in .025 steps for separation | 0
long-barrel | 96% playback rate, 3 kHz low-pass | .07 | 250 Hz bass layer with 90 ms echo | +1.7
short-barrel | subtract .38 of lows under 150 Hz, 180 ms envelope | .08 | .55 snap at 6.5–9.8 kHz | +3.4
match-barrel | fade to zero by 70%, .12 treble lift | .06 | .13 presence at 3.2–4.3 kHz | 0

Edit waves in render.py in table order. Change burst frequency limits and exponential time constants in seconds, delay in milliseconds, and delta targets in the zip loop. Noise is seeded by display name. Check REPORT.md after changes. The output ceiling starts at .875 and is reduced for true peaks. Gain iteration uses sample limiting, so strong boosts may compress transients. Targets are -1 dBFS maximum and below -0.5 dBTP. Silence is appended only for metering short clips. No front padding. Duration is preserved and clips export at 44.1 kHz to match the base gun clips, with a final 10 ms fade. All tails fit inside the render.

## Exclusions

- Klose K17 MCD, Wortham W-10 and Zhang Wu Type 9 have truncated bursts.
- Duke 1922 and Schlamm DRX have censored decay at the cut.
- Duke Mustang .357 has high final 20 ms energy.
- Coil Shocker, Deever Tech GLR40, Hauners H-AT and Hillinger Boomer have uncertain effect isolation.

## Magazine reloads

The same PowerShell command runs magazines.py on the reloads subfolder after the shot build. For reloads alone run python -B .\magazines.py ..\reloads from this folder. See EXTENDED-MAG-REPORT.md for measurements. Shot exclusions above apply only to shots.

Both versions keep the original audio starting at sample zero. Python with NumPy and SciPy adds these layers. Percentages are layer energy relative to the full recording before mixing, not volume settings.

- Extended-mag adds a clunk 60 ms before the end. A tone falls from 254 to 165 Hz with a 60 ms decay (14.5% energy). A click filtered below 950 Hz decays in 12 ms (1.2%). The tail adds 190 ms.
- Drum keeps that clunk and adds a rattle at the original end (7.8% energy). Four fading bursts combine filtered noise and three ringing tones in the less prominent upper band, either 2–3.1 or 4.2–5 kHz. Total extension is 280 ms.

Both remove DC, fade the final 10 ms and export mono 44.1 kHz PCM16 to match the base gun clips. FFmpeg ebur128 checks loudness and true peak.

### Skipped reloads

- AdB M350 — dirty, sustained background rises during cycle
- Coil Shocker — No separate reload recording
- Deever Tech GLR40 — dirty, residual effect at start and nearby next event
- Duke 1922 — partial, final decay close to next event
- Fairview Kalinga .50 — partial, next event limits tail
- Fortune & Son Gorse 425 — dirty, prior effect tail near start
- Fortune & Son Laird 350 — dirty, repeated sounds and handling overlap
- Girardi ES9 — partial, early movement difficult to separate from previous burst
- Girardi Super400 — dirty, raised background under repeated sounds
- Goodwin Comshot 12 — dirty, sustained noise obscures final decay
- Hauners H-AT — partial/dirty, effect tail masks early movement
- Hillinger Boomer — partial/dirty, overlapping impact masks start
- Klose K17 — dirty, nearby opening transient
- Schlamm DRX — partial, next event limits tail
- Shrewsbury SMS-01 — partial, weak opening movement
- Wortham WCR1 — dirty, faint first movement against background
