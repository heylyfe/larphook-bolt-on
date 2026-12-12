# The shot sounds

Nate listened to the twelve shot clips on his PC and said they sound fake. He
sent two recordings as the target: real sidearm shots and real pistol reloads,
and measured both. This page holds the numbers, how each clip is built, and the
check that keeps the sound where it is.

**Where the numbers come from.** The target numbers below are measured from the
two recordings Nate supplied. Those recordings are not in this repository and
no part of them is in the build: every clip here is synthesised by
`tools/make_sounds.py` from fixed seeds, and the mod's `assets/sounds/` holds
nothing but those synthesised files. The recordings gave the shape to aim at,
nothing more.

## What was wrong

A real shot is a broad crack over a full body. Ours was a low thump with a thin
click on top: at the page's old 15,000 Hz rate almost all of the clip's energy
sat under 200 Hz, and the 200-1000 Hz band — the chest of the shot — carried
one to seven percent of the energy against 22 to 55 percent in Nate's
recording. The high rate cut was also throwing away everything above 7.5 kHz,
which is where the crack lives.

Measured on a 1024-sample window at the shot, energy share by band, the twelve
clips at 44.1 kHz before this change:

| clip | 20-200 Hz | 200-1000 Hz | 1-4 kHz | 4 kHz+ | centroid | decay to -20 dB |
| --- | --- | --- | --- | --- | --- | --- |
| `shot.plain.1` | 0.585 | 0.015 | 0.067 | 0.334 | 4340 Hz | 155 ms |
| `shot.plain.2` | 0.532 | 0.010 | 0.081 | 0.376 | 4984 Hz | 160 ms |
| `shot.plain.3` | 0.530 | 0.013 | 0.087 | 0.369 | 4888 Hz | 155 ms |
| `shot.suppressed.1` | 0.876 | 0.034 | 0.056 | 0.034 | 564 Hz | 239 ms |
| `shot.suppressed.2` | 0.875 | 0.039 | 0.050 | 0.036 | 597 Hz | 279 ms |
| `shot.suppressed.3` | 0.860 | 0.065 | 0.046 | 0.029 | 525 Hz | 229 ms |
| `shot.compensated.1` | 0.391 | 0.008 | 0.059 | 0.542 | 7280 Hz | 100 ms |
| `shot.compensated.2` | 0.410 | 0.007 | 0.056 | 0.527 | 7245 Hz | 95 ms |
| `shot.compensated.3` | 0.427 | 0.002 | 0.054 | 0.517 | 7220 Hz | 100 ms |
| `shot.long-barrel.1` | 0.811 | 0.015 | 0.067 | 0.106 | 1427 Hz | 190 ms |
| `shot.long-barrel.2` | 0.787 | 0.038 | 0.072 | 0.104 | 1334 Hz | 205 ms |
| `shot.long-barrel.3` | 0.829 | 0.019 | 0.056 | 0.095 | 1248 Hz | 195 ms |

In the page itself the clips were packed at 15,000 Hz, so the top band was cut
at 7.5 kHz and the numbers moved a little further the wrong way; the same
window on the old packed copies read 0.297 for the 4 kHz+ band on
`shot.plain.1`.

## The target

From Nate's recordings, one shot at a time:

| measure | window |
| --- | --- |
| 20-200 Hz | 0.10 to 0.41 |
| 200-1000 Hz | 0.22 to 0.55 |
| 1-4 kHz | 0.16 to 0.30 |
| 4 kHz and up | 0.05 to 0.11 |
| centroid | 1000 to 1600 Hz |
| decay to -20 dB | 200 to 700 ms |

## How a clip is built

Five parts, added together, each with its own envelope and its own pitch:

1. **The crack.** A band of noise from 1.1 kHz to 9 kHz with a one-pole tilt at
   3.8 kHz, which leans it onto the low side and gives it weight. Attack 0.6 ms,
   then a fall in 3 ms: gone inside 15 ms. This is the part a page at 15 kHz
   could not carry.
2. **The body.** A band of noise from 155 to 900 Hz, starting 5 ms after the
   crack, peaking with a 7 ms attack and falling in 40 ms. This is the 200-1000
   Hz chest.
3. **The roar under the body.** A band of noise from 45 to 190 Hz with a sine
   under it that falls in pitch, 92 to 116 Hz by case, at a tenth of the roar's
   level. The sine alone would be one low line; the roar is what a room hears.
4. **The tail.** Low-passed noise to 2.2-3.6 kHz, starting 12 ms in, falling in
   120-190 ms: the room.
5. **The ring.** Only the compensator: a short band above 4.6 kHz, gone in
   11 ms, a quarter of the crack's level.

Each narrow band is the sum of several independent noise draws, scaled back, so
one 23 ms window lands near the band's share and not 60% away from it. Every
layer is pitched by the variant: 1.00, 1.05 and 0.95, which moves the filters
and the roar. Each case is a different balance of the same five parts, not a
different sound:

| case | crack | body | roar | tail | ring |
| --- | --- | --- | --- | --- | --- |
| `plain` | 2.6, above 1.1 kHz | 0.60 | 1.00, 108 Hz | 1.00, 160 ms | none |
| `suppressed` | 2.4, above 0.8 kHz, darker | 0.95 | 1.15, 96 Hz | 1.00, 190 ms | none |
| `compensated` | 2.4, above 1.25 kHz, brighter | 0.80 | 0.85, 116 Hz | 0.70, 120 ms | 0.10 |
| `long-barrel` | 2.8, above 1.0 kHz | 0.70 | 1.10, 92 Hz | 1.00, 180 ms | none |

The loudness is set by the level of the first 300 ms, not by the peak. A crack
is one tall sample and the body under it is not, so a peak setting made one
variant 4 dB louder than the next and moved every band share with it. The peak
is then held under 0.98.

Seeds are fixed, so the same script writes the same bytes on every run. Each
variant's seed was picked from a scan of 16 so that the clip's measured shape
sits inside the windows below, on that variant's pitch.

## The command

```bash
py -3 tools/make_sounds.py        # writes the twelve WAVs and index.json
py -3 tools/measure_sounds.py     # the table below, from the files
node tools/bolt-on-gui/test-sound-bands.js   # the check, and the same table
```

`make_sounds.py` writes no file it did not change; `index.json` is written from
the same data, so it cannot drift from the WAVs. `measure_sounds.py` reads files
only.

## What the clips measure now

| clip | 20-200 Hz | 200-1000 Hz | 1-4 kHz | 4 kHz+ | centroid | decay to -20 dB |
| --- | --- | --- | --- | --- | --- | --- |
| `shot.plain.1` | 0.264 | 0.407 | 0.243 | 0.085 | 1346 Hz | 339 ms |
| `shot.plain.2` | 0.284 | 0.367 | 0.262 | 0.087 | 1395 Hz | 284 ms |
| `shot.plain.3` | 0.315 | 0.387 | 0.214 | 0.084 | 1298 Hz | 289 ms |
| `shot.suppressed.1` | 0.249 | 0.445 | 0.257 | 0.049 | 1077 Hz | 324 ms |
| `shot.suppressed.2` | 0.189 | 0.487 | 0.268 | 0.056 | 1175 Hz | 344 ms |
| `shot.suppressed.3` | 0.336 | 0.393 | 0.218 | 0.054 | 1024 Hz | 334 ms |
| `shot.compensated.1` | 0.268 | 0.391 | 0.264 | 0.077 | 1481 Hz | 284 ms |
| `shot.compensated.2` | 0.253 | 0.461 | 0.219 | 0.067 | 1343 Hz | 239 ms |
| `shot.compensated.3` | 0.208 | 0.482 | 0.252 | 0.057 | 1342 Hz | 254 ms |
| `shot.long-barrel.1` | 0.291 | 0.366 | 0.249 | 0.094 | 1393 Hz | 274 ms |
| `shot.long-barrel.2` | 0.265 | 0.394 | 0.253 | 0.089 | 1415 Hz | 299 ms |
| `shot.long-barrel.3` | 0.319 | 0.372 | 0.230 | 0.079 | 1292 Hz | 299 ms |

Every clip is inside every window; none of them needs the margin. The four
cases still differ: suppressed is the darkest (mean centroid 1092 Hz against
plain's 1346), compensated the brightest (1389 Hz), suppressed rings on longest
(332 ms against compensated's 267 ms), and the long barrel has the most body in
the low band (0.292 against compensated's 0.243).

## The repeated hit

A shot is one hit and then a tail. The clips were checked for a second copy of
the sound about 120 ms in: after 90 ms, the level never comes back up by more
than 3.4 dB over 30 ms on any of the twelve. There was no copy of the sound in
the old clips or in the new ones; the check is in `test-sound-bands.js` so one
cannot come in later.

## The check

`tools/bolt-on-gui/test-sound-bands.js` reads the twelve files, measures them
the same way as `measure_sounds.py`, and fails if a clip leaves a window. The
margin is written down in the test: **0.03 on a share, 100 Hz on the centroid,
40 ms on the decay**, because the three variants move the pitch by 5% either
way. With this build no clip needs the margin: all twelve are inside the plain
windows. The test also checks that the four cases still differ, that each clip
is one hit, and that the files are 44.1 kHz.

The measurement is the one the target was measured with: the window starts at
the first sample within 40 dB of the peak, is 1024 samples long and carries a
Hann window; the band shares are the summed power of the bins in each band over
the summed power of every bin above 20 Hz; the centroid is the mean bin
frequency weighted by that power; the envelope is the largest sample in each
5 ms block and the decay is the time from the envelope's peak until it falls to
a tenth of it.

## What it costs the page

The WAVs in `assets/sounds/` stay at 44.1 kHz mono, 16-bit, 0.52 to 0.62 s:
that is what the mod ships. The page packs a copy of each clip at
**32,000 Hz, cut to 0.38 s** with a 60 ms fade, because twelve clips at 44.1 kHz
would not fit the page's 1,000,000-byte budget: 0.38 s at 32 kHz puts the sound
block at 358,268 bytes against 169,392 for the old 15 kHz clips, and the page at
982,862 bytes, which is 17,138 bytes under the budget.

The 0.38 s cut is after the end of the shot: every clip reaches -20 dB by
0.344 s. The rest of the room, from -20 dB down, is in the mod's WAV and not in
the page copy. The page rate went back up from 15,000 Hz to 32,000 Hz, because
the crack lives between 1 and 8 kHz and the old rate cut it off.

## What was not checked

There is no audio output on the machine that rendered these files, so nobody
has heard them yet: the numbers above are measurements, not listening. The
clips should be listened to on Nate's PC before they are called good. Nothing
was checked on Windows.

The mod cannot play these files yet: the loader's only audio backend records
the request and plays nothing. `main.lua` reads `index.json` and asks
`Larp.Audio` for the file that matches the fitted parts. There is no generated
reload or mechanical sound in `main.lua` to change: the mod has no such sound,
so the third part of the request had nothing to do.
