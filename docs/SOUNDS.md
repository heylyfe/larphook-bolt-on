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

On Windows PowerShell (use `python3` instead of `py -3` on Linux):

```text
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

## Each gun's own shot, in the editor

The twelve files above are one set for every gun. The editor now makes a shot
for the gun that is picked instead, from numbers measured for that gun. It
carries no audio to do it.

**The numbers.** `assets/guns/guns.json` holds, for 54 of the 63 guns, the band
shares (20-200 Hz, 200-1000 Hz, 1-4 kHz, 4 kHz and up), the centroid and the
decay to -20 dB, measured from gameplay video in two rounds (`R1`: 25 guns;
`R2`: 29 more, with Duke 556 and Kozlov KZ-59 measured again, and the second
numbers kept). A decay that ran into the next shot is a lower bound and is
marked `decay_censored`. The other nine guns (the flasher, the three
`generic-*` guns, the bullhead and the four thrown items) were in neither
recording; they use their class's `sound_fallback`, which is the mean of the
measured guns of that class and says `basis: "class-average"`. The thrown class
has no measured gun at all, so its fallback is the mean of every measured gun,
`basis: "all-measured-average"`. The editor says when a gun's shot is an
average. No audio from the video is in this repository.

**The rules.** No recording pairs one gun with and without a suppressor, a
compensator or a long barrel, so the other three cases are fixed rules applied
to the gun's measured plain shot, and they are labelled as rules, not
measurements (`sound_transforms` in `guns.json`):

| case | 20-200 Hz | 200-1000 Hz | 1-4 kHz | 4 kHz+ | decay | level |
| --- | --- | --- | --- | --- | --- | --- |
| `shot.plain` | ×1 | ×1 | ×1 | ×1 | ×1 | 1 |
| `shot.suppressed` | ×1 | ×0.85 | ×0.3 | ×0.15 | ×0.8 | 0.35 |
| `shot.compensated` | ×0.9 | ×1 | ×1.3 | ×1.5 | ×0.85 | 1.12 |
| `shot.long-barrel` | ×1.2 | ×1.1 | ×0.9 | ×0.85 | ×1.15 | 1 |

The band shares are multiplied and then scaled back to sum to 1. The centroid
moves by the ratio of the band means (110, 600, 2500 and 8000 Hz) weighted by
the new and the old shares. The same arithmetic is in `logic.js` and in
`main.lua` (`BoltOn.shot_target`), and `fit-fixture.json` checks that both give
the same numbers for every gun and every case.

**Which case.** `sound_rules` in `guns.json`, first match wins: a suppressor or
an oil can is suppressed, a compensator or a brake is compensated, a long barrel
is long-barrel, anything else is plain. `embed.js` writes this one table into
`main.lua` and the page, so the mod and the editor cannot pick differently. A
sound picked by hand in the editor is an override saved with the build; builds
saved with one still load and keep it.

**The synth.** `tools/bolt-on-gui/synth.js` is a port of the recipe in
`tools/make_sounds.py` to the page, seeded so the same gun, case and take give
the same samples every time, in Node and in the browser. A shot is four bands of
noise, each shaped in the frequency domain to its band (30-160 Hz,
220-950 Hz, 1.1-3.8 kHz, and 4.3 kHz up to a top edge set by the centroid), each
with its own attack and fall, a falling low tone in the bottom band, and a room
tail. The gain of each band and the length of the tail are set by measuring the
clip the same way the target was measured and correcting it, twelve passes, and
the best of up to six seeded noise draws is kept. A clip is 44,100 samples a
second, 0.3 to 1.8 s long; one takes about 35 ms to make in Node (170 ms at
worst), and the editor makes each clip only when it is first played and keeps
it.

**The check.** `test-sound-bands.js` makes every case and every take for every
gun and every family, 828 clips, and measures each one. The margins are wider
than for the twelve files because a synthesised shot has to land on 54
different targets, not one window: **0.08 on a share, 25% on the centroid, 40%
on the decay**; a censored decay is a lower bound, and the clip must reach at
least 60% of it. It also checks that the suppressed shot is darker, shorter and
has less crack than the plain one, that the compensated shot is brighter where
the rule moves it by 5% or more, that the long-barrel shot is not shorter or
thinner in the low band than the plain one (allowing for the spread between
takes), and that the takes differ while each take is the same on every run.
`test-sounds.js` checks in the browser that the page makes the same samples as
Node.

## What it costs the page

Nothing is packed. The page used to carry the twelve clips as one compressed
block of about 358 KB; that block and its loader, `sounds.js`, are gone, and
`synth.js` adds about 17 KB of source (less in the page, where comments are
stripped). Each page is about 323 KB smaller: `bolt-on-3d.html` went from
985,079 to 661,949 bytes and `bolt-on-editor.html` from 629,209 to 306,188
(`docs/LOADING.md`). The WAVs in `assets/sounds/` are unchanged; the mod still
ships and asks for them.

## What was not checked

There is no audio output on the machine that rendered these files, so nobody
has heard them yet: the numbers above are measurements, not listening. The
clips should be listened to on Nate's PC before they are called good. Nothing
was checked on Windows.

The per-gun shots have not been listened to against the game either. They
land inside the measured numbers; whether they sound like the gun is for a
listener to say, and the rules for the suppressor, the compensator and the long
barrel are a guess at the direction and the size of the change.

The mod cannot play these files yet: the loader's only audio backend records
the request and plays nothing. `main.lua` reads `index.json` and asks
`Larp.Audio` for the file that matches the fitted parts. There is no generated
reload or mechanical sound in `main.lua` to change: the mod has no such sound,
so the third part of the request had nothing to do.
