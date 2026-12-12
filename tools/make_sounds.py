"""Make the Bolt-On gunshot sounds.

    py -3 tools/make_sounds.py

Writes three variants of each of the four shot cases to assets/sounds/ as
44.1 kHz mono 16-bit WAV files, and writes assets/sounds/index.json from the
same data, so the index cannot drift from the files.

Each shot is built from three layers:

1. A click: a very short, bright noise tick, the metal of the chamber.
2. A body: a burst of filtered noise with a fast attack and a fast decay,
   mixed with a low sine that falls in pitch, the chest punch.
3. A tail: a quiet, low room decay after the shot.

A case is one of plain, suppressed, compensated or long barrel. The three
variants of a case share the length and the shape, and differ in their noise
seeds and their body pitch, so repeated fire does not sound identical. Every
seed is fixed, so the same script gives the same bytes on every run.

The mod cannot play these files yet: the loader's only audio backend records
the request and plays nothing. main.lua reads index.json and asks Larp.Audio
for the file that matches the fitted parts.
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

# Three variants per case. The pitch moves the body filters and the thump, so a
# burst of fire does not repeat one sound. The seed keeps every file fixed.
VARIANTS = [
    {"n": 1, "seed": 0, "pitch": 1.00},
    {"n": 2, "seed": 500, "pitch": 1.06},
    {"n": 3, "seed": 1000, "pitch": 0.94},
]

CASES = [
    {
        "case": "shot.plain",
        "seed": 1101,
        "seconds": 0.62,
        "peak": 0.90,
        "attack": 0.003,
        "end_fade": 0.04,
        "click_amp": 0.55,
        "click_tau": 0.004,
        "click_cut": 3800,
        "body_amp": 1.00,
        "body_tau": 0.048,
        "body_cut": 9000,
        "bright_cut": 5000,
        "bright_mix": 0.30,
        "thump_hz": 88,
        "thump_slide": 0.60,
        "thump_tau": 0.075,
        "thump_amp": 0.55,
        "tail_amp": 0.16,
        "tail_tau": 0.20,
        "tail_cut": 2400,
        "use": "Every gun with no muzzle part and no barrel part.",
    },
    {
        # Duller than plain: less bright mix and a low body filter. Longer tail:
        # the can holds the gas, so the room decays for longer.
        "case": "shot.suppressed",
        "seed": 2202,
        "seconds": 0.95,
        "peak": 0.55,
        "attack": 0.004,
        "end_fade": 0.06,
        "click_amp": 0.30,
        "click_tau": 0.005,
        "click_cut": 2000,
        "body_amp": 0.85,
        "body_tau": 0.060,
        "body_cut": 1200,
        "bright_cut": 3500,
        "bright_mix": 0.06,
        "thump_hz": 66,
        "thump_slide": 0.45,
        "thump_tau": 0.090,
        "thump_amp": 0.50,
        "tail_amp": 0.30,
        "tail_tau": 0.45,
        "tail_cut": 900,
        "use": "muzzle.suppressor or muzzle.oilcan.",
    },
    {
        # Sharper than plain: more bright mix and a higher body filter. Shorter
        # tail: the ports throw the gas out and the room dies fast.
        "case": "shot.compensated",
        "seed": 3303,
        "seconds": 0.50,
        "peak": 0.90,
        "attack": 0.001,
        "end_fade": 0.03,
        "click_amp": 0.75,
        "click_tau": 0.003,
        "click_cut": 6000,
        "body_amp": 1.00,
        "body_tau": 0.028,
        "body_cut": 14000,
        "bright_cut": 3000,
        "bright_mix": 0.65,
        "thump_hz": 96,
        "thump_slide": 0.70,
        "thump_tau": 0.055,
        "thump_amp": 0.42,
        "tail_amp": 0.12,
        "tail_tau": 0.12,
        "tail_cut": 5200,
        "use": "muzzle.compensator or muzzle.brake.",
    },
    {
        # Deeper than plain: a low body filter, a low thump and a strong one.
        "case": "shot.long-barrel",
        "seed": 4404,
        "seconds": 0.80,
        "peak": 0.90,
        "attack": 0.003,
        "end_fade": 0.05,
        "click_amp": 0.45,
        "click_tau": 0.004,
        "click_cut": 3200,
        "body_amp": 0.95,
        "body_tau": 0.060,
        "body_cut": 3800,
        "bright_cut": 2200,
        "bright_mix": 0.12,
        "thump_hz": 52,
        "thump_slide": 0.50,
        "thump_tau": 0.105,
        "thump_amp": 0.78,
        "tail_amp": 0.20,
        "tail_tau": 0.30,
        "tail_cut": 1300,
        "use": "barrel.long.",
    },
]


def one_pole_low_pass(samples, cutoff, rate=RATE):
    """A one-pole low pass. Lowers the top end, so the shot sounds dull."""
    step = 1.0 - math.exp(-2.0 * math.pi * cutoff / rate)
    out = [0.0] * len(samples)
    value = 0.0
    for index, sample in enumerate(samples):
        value += step * (sample - value)
        out[index] = value
    return out


def high_pass(samples, cutoff, rate=RATE):
    """Everything the low pass leaves behind: the bright part."""
    low = one_pole_low_pass(samples, cutoff, rate)
    return [sample - deep for sample, deep in zip(samples, low)]


def attack(index, rate, ramp):
    """A short linear ramp, so a layer starts with a burst and not a click."""
    length = max(1, int(rate * ramp))
    if index >= length:
        return 1.0
    return index / length


def fade_out(index, total, rate, tail):
    """A cosine fade at the end, so the file does not stop on a click."""
    length = max(1, int(rate * tail))
    left = total - index
    if left >= length:
        return 1.0
    return 0.5 - 0.5 * math.cos(math.pi * left / length)


def render(case, variant):
    """Build one shot: the click, the body and the tail, added together."""
    rate = RATE
    total = int(rate * case["seconds"])
    pitch = variant["pitch"]
    seed = case["seed"] + variant["seed"]
    rng = random.Random(seed)

    noise = [rng.uniform(-1.0, 1.0) for _ in range(total)]
    body = one_pole_low_pass(noise, case["body_cut"] * pitch)
    bright = high_pass(noise, case["bright_cut"] * pitch)

    click_noise = [rng.uniform(-1.0, 1.0) for _ in range(total)]
    click = high_pass(click_noise, case["click_cut"])

    tail_noise = [rng.uniform(-1.0, 1.0) for _ in range(total)]
    tail = one_pole_low_pass(tail_noise, case["tail_cut"])

    out = [0.0] * total
    phase = 0.0
    for index in range(total):
        time = index / rate

        # 1. The click: a metal tick that is gone in a few milliseconds.
        click_env = attack(index, rate, 0.0005) * math.exp(-time / case["click_tau"])
        layer_click = click[index] * click_env

        # 2. The body: filtered noise with a fast attack, plus the thump.
        body_env = attack(index, rate, case["attack"]) * math.exp(-time / case["body_tau"])
        burst = body[index] * (1.0 - case["bright_mix"]) + bright[index] * case["bright_mix"]
        layer_body = case["body_amp"] * burst * body_env

        frequency = case["thump_hz"] * pitch * (
            1.0 + case["thump_slide"] * math.exp(-time / 0.02)
        )
        phase += 2.0 * math.pi * frequency / rate
        thump_env = attack(index, rate, 0.002) * math.exp(-time / case["thump_tau"])
        layer_body += case["thump_amp"] * math.sin(phase) * thump_env

        # 3. The tail: the room after the shot, quiet and low.
        tail_env = attack(index, rate, 0.004) * math.exp(-time / case["tail_tau"])
        layer_tail = case["tail_amp"] * tail[index] * tail_env

        out[index] = case["click_amp"] * layer_click + layer_body + layer_tail

    # Normalise the peak, then fade the end.
    peak = max(abs(sample) for sample in out) or 1.0
    scale = case["peak"] / peak
    return [
        out[index] * scale * fade_out(index, total, rate, case["end_fade"])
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
            "none: LarpHook has no audio API with a real backend yet, so the mod "
            "cannot play these files"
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
