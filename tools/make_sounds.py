"""Make the Bolt-On gunshot sounds.

    py -3 tools/make_sounds.py

Writes four 44.1 kHz mono 16-bit WAV files to assets/sounds/. The sounds are
synthesised here, so the repo needs no recorded audio and no extra package: a
shaped noise burst, a low sine thump and a short noise tail. The seed is fixed,
so the same bytes come out on every run.

The mod cannot play them yet: LarpHook has no audio API with a real backend, so
nothing in main.lua reads this folder. assets/sounds/index.json lists the files
and the part that chooses each one.
"""

import math
import os
import random
import struct
import wave

RATE = 44100
CHANNELS = 1
BITS = 16
OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "sounds")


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
    """A short linear ramp, so the sound starts with a burst and not a click."""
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


def render(spec):
    """Build one shot from a spec dict."""
    rate = RATE
    total = int(rate * spec["seconds"])
    rng = random.Random(spec["seed"])

    noise = [rng.uniform(-1.0, 1.0) for _ in range(total)]
    body = one_pole_low_pass(noise, spec["body_cut"])
    bright = high_pass(noise, spec["bright_cut"])

    tail_noise = [rng.uniform(-1.0, 1.0) for _ in range(total)]
    tail = one_pole_low_pass(tail_noise, spec["tail_cut"])

    out = [0.0] * total
    phase = 0.0
    for index in range(total):
        time = index / rate

        # The burst: noise that dies away fast, shaped so it starts hard.
        burst_env = attack(index, rate, spec["attack"]) * math.exp(-time / spec["burst_tau"])
        burst = body[index] * (1.0 - spec["bright_mix"]) + bright[index] * spec["bright_mix"]

        # The thump: a low sine that falls in pitch, like a chest hit.
        frequency = spec["thump_hz"] * (1.0 + spec["thump_slide"] * math.exp(-time / 0.02))
        phase += 2.0 * math.pi * frequency / rate
        thump_env = attack(index, rate, 0.002) * math.exp(-time / spec["thump_tau"])
        thump = math.sin(phase) * thump_env

        # The tail: the room and the metal ringing after the shot.
        tail_env = attack(index, rate, 0.004) * math.exp(-time / spec["tail_tau"])

        out[index] = (
            spec["burst_amp"] * burst * burst_env
            + spec["thump_amp"] * thump
            + spec["tail_amp"] * tail[index] * tail_env
        )

    # Normalise the peak, then fade the end.
    peak = max(abs(sample) for sample in out) or 1.0
    scale = spec["peak"] / peak
    length = max(1, int(rate * spec["end_fade"]))
    return [out[index] * scale * fade_out(index, total, rate, spec["end_fade"]) for index in range(total)]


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


SPECS = [
    {
        "file": "shot.plain.wav",
        "seed": 1101,
        "seconds": 0.62,
        "peak": 0.90,
        "attack": 0.005,
        "end_fade": 0.04,
        "burst_tau": 0.045,
        "burst_amp": 1.0,
        "body_cut": 9000,
        "bright_cut": 6500,
        "bright_mix": 0.35,
        "thump_hz": 88,
        "thump_slide": 0.6,
        "thump_tau": 0.075,
        "thump_amp": 0.55,
        "tail_tau": 0.20,
        "tail_amp": 0.16,
        "tail_cut": 2400,
    },
    {
        "file": "shot.suppressed.wav",
        "seed": 2202,
        "seconds": 0.90,
        "peak": 0.55,
        "attack": 0.006,
        "end_fade": 0.06,
        "burst_tau": 0.060,
        "burst_amp": 0.85,
        "body_cut": 1500,
        "bright_cut": 4000,
        "bright_mix": 0.08,
        "thump_hz": 68,
        "thump_slide": 0.45,
        "thump_tau": 0.085,
        "thump_amp": 0.50,
        "tail_tau": 0.45,
        "tail_amp": 0.30,
        "tail_cut": 900,
    },
    {
        "file": "shot.compensated.wav",
        "seed": 3303,
        "seconds": 0.55,
        "peak": 0.90,
        "attack": 0.002,
        "end_fade": 0.03,
        "burst_tau": 0.030,
        "burst_amp": 1.0,
        "body_cut": 14000,
        "bright_cut": 3500,
        "bright_mix": 0.60,
        "thump_hz": 96,
        "thump_slide": 0.7,
        "thump_tau": 0.055,
        "thump_amp": 0.42,
        "tail_tau": 0.12,
        "tail_amp": 0.12,
        "tail_cut": 5200,
    },
    {
        "file": "shot.long-barrel.wav",
        "seed": 4404,
        "seconds": 0.78,
        "peak": 0.90,
        "attack": 0.005,
        "end_fade": 0.05,
        "burst_tau": 0.060,
        "burst_amp": 0.95,
        "body_cut": 4500,
        "bright_cut": 2500,
        "bright_mix": 0.15,
        "thump_hz": 56,
        "thump_slide": 0.5,
        "thump_tau": 0.10,
        "thump_amp": 0.78,
        "tail_tau": 0.30,
        "tail_amp": 0.20,
        "tail_cut": 1300,
    },
]


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    for spec in SPECS:
        samples = render(spec)
        path = os.path.join(OUT_DIR, spec["file"])
        size, peak = write_wav(path, samples)
        if size >= 204800:
            raise SystemExit(f"{spec['file']} is {size} bytes; the limit is 204800")
        print(
            f"{spec['file']}: {size} bytes, {len(samples) / RATE:.3f} s, "
            f"peak {peak:.2f}, {RATE} Hz mono {BITS}-bit"
        )


if __name__ == "__main__":
    main()
