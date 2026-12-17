"""Make the Bolt-On gunshot sounds.

    py -3 tools/make_sounds.py

Writes three variants of each of the four shot cases to assets/sounds/ as
44.1 kHz mono 16-bit WAV files, and writes assets/sounds/index.json from the
same data, so the index cannot drift from the files.

Each shot is three layers added together, each with its own envelope and its
own pitch:

1. A crack: 0 to 15 ms, broadband, most of its energy between 1 and 5 kHz. The
   gas leaving the muzzle.
2. A body: peaks 5 to 20 ms after the crack, most of its energy between 150 and
   900 Hz, gone in 60 to 150 ms. The chest punch. A low roar (45 to 190 Hz,
   noise with a falling sine under it) carries the bottom of it.
3. A tail: the room, 300 to 450 ms, falling away smoothly.

The numbers this aims at came from two recordings of a real sidearm that Nate
supplied, measured with tools/measure_sounds.py: 20-200 Hz 0.10-0.41,
200-1000 Hz 0.22-0.55, 1-4 kHz 0.16-0.30, 4 kHz and up 0.05-0.11, centroid
1000-1600 Hz, decay to -20 dB 200-700 ms. No part of those recordings is used
in the build: the clips below are synthesised from fixed seeds.

A case is one of plain, suppressed, compensated or long barrel. The three
variants of a case share the length and the shape, and differ in their noise
seeds and their pitch, so repeated fire does not sound identical. Every seed is
fixed, so the same script gives the same bytes on every run.

The legacy LarpHook mod cannot play these files: its loader's only audio backend
records the request and plays nothing. Legacy main.lua reads index.json and asks
Larp.Audio for the file that matches the fitted parts. The primary BBC-mods
plugin plays its recorded clips directly with PlaySoundW and does not use this
index.
"""

import hashlib
import json
import math
import os
import random
import struct
import wave

RATE = 44100
CHANNELS = 1
BITS = 16
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(ROOT, "assets", "sounds")
MAX_BYTES = 204800

# Three variants per case. The pitch moves the crack, the body filters and the
# roar, so a burst of fire does not repeat one sound. The seed keeps every file
# fixed.
VARIANTS = [
    {"n": 1, "pitch": 1.00},
    {"n": 2, "pitch": 1.05},
    {"n": 3, "pitch": 0.95},
]

# The same five layers, balanced four ways: the crack sets the top end, the body
# and the roar set 150-900 Hz, the tail sets the room.
#
#   crack_amp   level of the crack, a band of noise 1.1-5 kHz
#   body_amp    level of the body noise, 155-900 Hz
#   roar_amp    level of the low roar noise, 45-190 Hz
#   roar_hz     the sine under the roar, and its fall in pitch
#   tail_amp    level of the room, low-passed noise
CASES = [
    {
        "case": "shot.plain",
        "seeds": [1450, 1350, 1100],
        "seconds": 0.55,
        "level": 0.20,
        "crack_amp": 2.60,
        "crack_low": 1100,
        "crack_high": 9000,
        "crack_tilt": 3800,
        "crack_tau": 0.0030,
        "body_amp": 0.60,
        "body_low": 155,
        "body_high": 900,
        "body_delay": 0.005,
        "body_attack": 0.007,
        "body_tau": 0.045,
        "roar_amp": 1.00,
        "roar_tau": 0.060,
        "roar_hz": 108,
        "roar_slide": 0.55,
        "roar_sine": 0.05,
        "ring_amp": 0.0,
        "ring_hz": 4200,
        "ring_tau": 0.010,
        "tail_amp": 1.00,
        "tail_tau": 0.160,
        "tail_cut": 3000,
        "use": "Every gun with no muzzle part and no barrel part.",
    },
    {
        # The can takes the crack and the top end, and holds the gas, so the
        # room lasts longer. Darker than plain on every layer.
        "case": "shot.suppressed",
        "seeds": [1700, 1200, 1225],
        "seconds": 0.62,
        "level": 0.11,
        "crack_amp": 2.40,
        "crack_low": 800,
        "crack_high": 6000,
        "crack_tilt": 3600,
        "crack_tau": 0.0036,
        "body_amp": 0.95,
        "body_low": 145,
        "body_high": 820,
        "body_delay": 0.006,
        "body_attack": 0.008,
        "body_tau": 0.046,
        "roar_amp": 1.15,
        "roar_tau": 0.070,
        "roar_hz": 96,
        "roar_slide": 0.45,
        "roar_sine": 0.05,
        "ring_amp": 0.0,
        "ring_hz": 3000,
        "ring_tau": 0.008,
        "tail_amp": 1.00,
        "tail_tau": 0.190,
        "tail_cut": 2200,
        "use": "muzzle.suppressor or muzzle.oilcan.",
    },
    {
        # The ports throw the gas out: the crack stays and gets a short high
        # ring, the body is quicker and the room dies fast.
        "case": "shot.compensated",
        "seeds": [1300, 1650, 1350],
        "seconds": 0.52,
        "level": 0.20,
        "crack_amp": 2.40,
        "crack_low": 1250,
        "crack_high": 9000,
        "crack_tilt": 2000,
        "crack_tau": 0.0026,
        "body_amp": 0.80,
        "body_low": 170,
        "body_high": 980,
        "body_delay": 0.004,
        "body_attack": 0.006,
        "body_tau": 0.032,
        "roar_amp": 0.85,
        "roar_tau": 0.048,
        "roar_hz": 116,
        "roar_slide": 0.60,
        "roar_sine": 0.05,
        "ring_amp": 0.10,
        "ring_hz": 4600,
        "ring_tau": 0.011,
        "tail_amp": 0.70,
        "tail_tau": 0.120,
        "tail_cut": 3600,
        "use": "muzzle.compensator or muzzle.brake.",
    },
    {
        # More body and a longer tail: the long barrel swings the gas down
        # slowly, so the low layers carry the shot.
        "case": "shot.long-barrel",
        "seeds": [1350, 1000, 1200],
        "seconds": 0.60,
        "level": 0.20,
        "crack_amp": 2.80,
        "crack_low": 1000,
        "crack_high": 8000,
        "crack_tilt": 4400,
        "crack_tau": 0.0032,
        "body_amp": 0.70,
        "body_low": 145,
        "body_high": 820,
        "body_delay": 0.006,
        "body_attack": 0.008,
        "body_tau": 0.050,
        "roar_amp": 1.10,
        "roar_tau": 0.072,
        "roar_hz": 92,
        "roar_slide": 0.50,
        "roar_sine": 0.05,
        "ring_amp": 0.0,
        "ring_hz": 3800,
        "ring_tau": 0.009,
        "tail_amp": 1.00,
        "tail_tau": 0.180,
        "tail_cut": 2400,
        "use": "barrel.long.",
    },
]

# A short fade at the end, so a file does not stop on a click.
END_FADE = 0.04

# The roar band: a low noise band and the sine that falls under it.
ROAR_LOW = 45
ROAR_HIGH = 190

# How many independent draws each narrow layer averages, so one 23 ms window
# lands near the band's share and not 60% away from it.
ROAR_THROWS = 4


def low_pass(samples, cutoff, rate=RATE, poles=1):
    """One or more one-pole low passes: lowers the top end."""
    out = list(samples)
    for _ in range(poles):
        step = 1.0 - math.exp(-2.0 * math.pi * cutoff / rate)
        value = 0.0
        filtered = [0.0] * len(out)
        for index, sample in enumerate(out):
            value += step * (sample - value)
            filtered[index] = value
        out = filtered
    return out


def high_pass(samples, cutoff, rate=RATE, poles=1):
    """Everything the low pass leaves behind: the bright part."""
    out = list(samples)
    for _ in range(poles):
        low = low_pass(out, cutoff, rate)
        out = [sample - deep for sample, deep in zip(out, low)]
    return out


def band_pass(samples, low, high, rate=RATE, poles=2):
    """A band of noise between two corners, with steep-ish edges."""
    return high_pass(low_pass(samples, high, rate, poles), low, rate, poles)


def ramp(index, rate, length):
    """A raised-cosine attack, so a layer starts with a burst, not a click."""
    count = max(1, int(rate * length))
    if index >= count:
        return 1.0
    return 0.5 - 0.5 * math.cos(math.pi * index / count)


def fade_out(index, total, rate, length):
    """A cosine fade at the end, so the file does not stop on a click."""
    count = max(1, int(rate * length))
    left = total - index
    if left >= count:
        return 1.0
    return 0.5 - 0.5 * math.cos(math.pi * left / count)


def layer(samples, rate, total, delay, attack, tau, amp):
    """One layer: silence, an attack, then an exponential fall."""
    out = [0.0] * total
    start = int(rate * delay)
    for index in range(start, total):
        time = (index - start) / rate
        env = ramp(index - start, rate, attack) * math.exp(-time / tau)
        out[index] = amp * samples[index] * env
    return out


def render(case, variant):
    """Build one shot: the crack, the body and the tail, added together."""
    rate = RATE
    total = int(rate * case["seconds"])
    pitch = variant["pitch"]
    rng = random.Random(case["seeds"][variant["n"] - 1])

    # Each draw has its own generator, seeded from the clip's seed and the
    # number of the draw. One stream for the whole file would make every layer
    # depend on the file's length: a longer clip would draw more numbers and
    # the crack under it would come out different.
    draws = [0]

    def noise():
        draws[0] += 1
        source = random.Random(case["seeds"][variant["n"] - 1] * 1000 + draws[0])
        return [source.uniform(-1.0, 1.0) for _ in range(total)]

    def steady(band, count=ROAR_THROWS):
        """Noise from several independent draws, added and scaled back.

        A narrow band of noise measured in a 23 ms window has few independent
        values, so one draw can land 60% away from the band's share. Four draws
        put the realised share much closer to the target, on every variant, and
        do not change the spectrum's shape.
        """
        out = [0.0] * total
        for _ in range(count):
            for index, value in enumerate(band(noise())):
                out[index] += value
        scale = 1.0 / math.sqrt(count)
        return [value * scale for value in out]

    parts = []

    # 1. The crack: broadband, most of it 1 to 5 kHz, gone in 15 ms. The tilt
    #    leans the crack onto the low side, so it has weight and not only hiss.
    def band_block(source):
        return low_pass(
            band_pass(source, case["crack_low"] * pitch, case["crack_high"] * pitch),
            case["crack_tilt"] * pitch,
        )

    crack = band_block(noise())
    parts.append(layer(crack, rate, total, 0.0, 0.0006, case["crack_tau"], case["crack_amp"]))

    # 2. The body: 155-900 Hz noise that peaks just after the crack.
    body = steady(
        lambda source: band_pass(source, case["body_low"] * pitch, case["body_high"] * pitch),
        2,
    )
    parts.append(
        layer(
            body,
            rate,
            total,
            case["body_delay"],
            case["body_attack"],
            case["body_tau"],
            case["body_amp"],
        )
    )

    # 3. The roar under the body: 45-190 Hz noise, and a sine that falls in
    #    pitch, so the low end has a voice and not just a hum.
    roar = steady(lambda source: band_pass(source, ROAR_LOW, ROAR_HIGH * pitch))
    parts.append(layer(roar, rate, total, 0.002, 0.005, case["roar_tau"], case["roar_amp"]))

    thump = [0.0] * total
    phase = 0.0
    for index in range(total):
        time = index / rate
        frequency = case["roar_hz"] * pitch * (
            1.0 + case["roar_slide"] * math.exp(-time / 0.02)
        )
        phase += 2.0 * math.pi * frequency / rate
        thump[index] = math.sin(phase)
    parts.append(
        layer(
            thump,
            rate,
            total,
            0.002,
            0.004,
            case["roar_tau"],
            case["roar_amp"] * case["roar_sine"],
        )
    )

    # 4. The tail: the room after the shot, quiet, low and long.
    tail = steady(lambda source: low_pass(source, case["tail_cut"] * pitch, poles=2), 2)
    parts.append(layer(tail, rate, total, 0.012, 0.012, case["tail_tau"], case["tail_amp"]))

    # 5. The ring: a compensator's short high whistle, added to the crack.
    if case["ring_amp"]:
        ring = high_pass(noise(), case["ring_hz"] * pitch, poles=2)
        parts.append(
            layer(ring, rate, total, 0.0015, 0.0008, case["ring_tau"], case["ring_amp"])
        )

    out = [0.0] * total
    for part in parts:
        for index, value in enumerate(part):
            out[index] += value

    # Set the loudness by the level, not by the peak. The crack is a single
    # tall sample and the body under it is not, so a peak normalisation makes
    # one variant 4 dB louder than the next and moves every band share with it.
    # The level is fixed on the first 300 ms; then the peak is held under 0.98.
    head = out[: int(rate * 0.3)] or out
    level = math.sqrt(sum(sample * sample for sample in head) / len(head)) or 1.0
    scale = case["level"] / level
    peak = max(abs(sample) for sample in out) * scale
    if peak > 0.98:
        scale *= 0.98 / peak
    return [
        out[index] * scale * fade_out(index, total, rate, END_FADE)
        for index in range(total)
    ]


def write_wav(path, samples):
    """Write 16-bit PCM with the standard library, and return (bytes, peak)."""
    frames = bytearray()
    for sample in samples:
        value = int(round(max(-1.0, min(1.0, sample)) * 32767))
        frames += struct.pack("<h", value)
    with wave.open(path, "wb") as handle:
        handle.setnchannels(CHANNELS)
        handle.setsampwidth(BITS // 8)
        handle.setframerate(RATE)
        handle.writeframes(bytes(frames))
    peak = max(abs(sample) for sample in samples)
    return os.path.getsize(path), peak


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    entries = []
    written = []
    for case in CASES:
        for variant in VARIANTS:
            sound_id = f"{case['case']}.{variant['n']}"
            file_name = sound_id + ".wav"
            path = os.path.join(OUT_DIR, file_name)
            samples = render(case, variant)
            size, peak = write_wav(path, samples)
            if size >= MAX_BYTES:
                raise SystemExit(f"{file_name} is {size} bytes; the limit is {MAX_BYTES}")
            seconds = round(len(samples) / RATE, 2)
            entries.append(
                {
                    "id": sound_id,
                    "file": file_name,
                    "channels": CHANNELS,
                    "sample_rate": RATE,
                    "bits": BITS,
                    "seconds": seconds,
                    "bytes": size,
                    "use": case["use"],
                }
            )
            written.append((file_name, size, seconds, peak))
            print(
                f"{file_name}: {size} bytes, {seconds:.2f} s, "
                f"peak {peak:.2f}, {RATE} Hz mono {BITS}-bit"
            )

    index = {
        "schema_version": 1,
        "playback": (
            "none: legacy LarpHook sound list; the BBC-mods plugin does not use this "
            "file and plays recorded clips directly"
        ),
        "sounds": entries,
    }
    index_path = os.path.join(OUT_DIR, "index.json")
    with open(index_path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(index, handle, indent=2)
        handle.write("\n")

    total = sum(size for _, size, _, _ in written)
    digest = hashlib.sha256(open(index_path, "rb").read()).hexdigest()
    print(f"{len(written)} files, {total} bytes, index.json sha256 {digest}")


if __name__ == "__main__":
    main()
