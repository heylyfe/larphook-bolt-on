"""Measure the Bolt-On gunshot sounds the way the target numbers were measured.

    py -3 tools/measure_sounds.py

Prints, for every file in assets/sounds/, the numbers in docs/GUIDE.md#sounds:

1. The energy share of four bands (20-200 Hz, 200-1000 Hz, 1-4 kHz, 4 kHz and
   up) inside a 1024-sample window that starts at the shot.
2. The centroid: the mean frequency of that window, weighted by energy.
3. The decay to -20 dB: the time from the shot until the envelope of the file
   falls 20 dB below its peak.
4. Whether the file has a second hit: a loud peak after 90 ms that is a copy
   of the shot and not the room.

The numbers come from the files themselves, so this script works on the WAV
files in assets/sounds/ (44.1 kHz) and on the packed copies the page carries
(32 kHz). It reads only files: it changes nothing.
"""

import cmath
import math
import os
import struct
import sys
import wave

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(ROOT, "assets", "sounds")

# The window the target numbers were measured in.
WINDOW = 1024

# Band edges in Hz. The last band runs to Nyquist.
BANDS = [
    (20.0, 200.0),
    (200.0, 1000.0),
    (1000.0, 4000.0),
    (4000.0, None),
]

# A block is 5 ms. The envelope is the largest sample in each block.
BLOCK = 0.005

# A second hit is a peak after 90 ms that comes back above -12 dB of the first.
SECOND_HIT_AFTER = 0.090
SECOND_HIT_DB = -12.0


def read_wav(path):
    """Return (samples, rate) for a 16-bit mono WAV file."""
    with wave.open(path, "rb") as handle:
        rate = handle.getframerate()
        width = handle.getsampwidth()
        channels = handle.getnchannels()
        frames = handle.readframes(handle.getnframes())
    if width != 2 or channels != 1:
        raise SystemExit(f"{path}: wants 16-bit mono, got {width * 8}-bit {channels}")
    count = len(frames) // 2
    samples = [value / 32768.0 for value in struct.unpack("<%dh" % count, frames)]
    return samples, rate


def fft(values):
    """A radix-2 FFT. The window is a power of two, so this is enough."""
    size = len(values)
    if size & (size - 1):
        raise SystemExit(f"{size} is not a power of two")
    data = [complex(value, 0.0) for value in values]
    # Bit-reversed order first, so the butterflies below land in the right bins.
    target = 0
    for index in range(1, size):
        bit = size >> 1
        while target & bit:
            target ^= bit
            bit >>= 1
        target |= bit
        if index < target:
            data[index], data[target] = data[target], data[index]
    length = 2
    while length <= size:
        step = cmath.exp(-2j * math.pi / length)
        for start in range(0, size, length):
            turn = 1.0 + 0j
            for index in range(start, start + length // 2):
                even = data[index]
                odd = data[index + length // 2] * turn
                data[index] = even + odd
                data[index + length // 2] = even - odd
                turn *= step
        length *= 2
    return data


def onset(samples):
    """The index of the shot: the first sample within 40 dB of the peak."""
    peak = max(abs(value) for value in samples) or 1.0
    gate = peak * 0.05
    for index, value in enumerate(samples):
        if abs(value) >= gate:
            return index
    return 0


def spectrum_window(samples):
    """A Hann-windowed 1024-sample slice that starts at the shot."""
    start = onset(samples)
    slice_ = samples[start : start + WINDOW]
    if len(slice_) < WINDOW:
        slice_ = slice_ + [0.0] * (WINDOW - len(slice_))
    return [
        value * (0.5 - 0.5 * math.cos(2.0 * math.pi * index / (WINDOW - 1)))
        for index, value in enumerate(slice_)
    ]


def band_shares(samples, rate):
    """Energy share per band and the centroid, from the 1024-sample window."""
    bins = fft(spectrum_window(samples))
    half = WINDOW // 2
    power = [abs(value) ** 2 for value in bins[: half + 1]]
    width = rate / WINDOW
    total = sum(power[1:])
    shares = []
    for low, high in BANDS:
        top = half if high is None else min(half, int(high / width))
        bottom = max(1, int(math.ceil(low / width)))
        shares.append(sum(power[bottom : top + 1]) / total if total else 0.0)
    centroid = sum(index * width * value for index, value in enumerate(power)) / total
    return shares, centroid


def envelope(samples, rate):
    """The largest sample in each 5 ms block, and the block length."""
    size = max(1, int(rate * BLOCK))
    return [
        max(abs(value) for value in samples[index : index + size])
        for index in range(0, len(samples) - size + 1, size)
    ]


def decay_to(env, rate, db=-20.0):
    """Seconds from the peak of the envelope until it falls by db."""
    size = max(1, int(rate * BLOCK))
    peak = max(env) or 1.0
    at = env.index(max(env))
    gate = peak * 10.0 ** (db / 20.0)
    for index in range(at, len(env)):
        if env[index] <= gate:
            return index * size / rate
    return len(env) * size / rate


def second_hit(env, rate):
    """The largest rise after 90 ms over 30 ms, in dB.

    A second copy of the shot shows as the level coming back up; a falling room
    only ripples. Thirty milliseconds smooth the ripples out.
    """
    size = max(1, int(rate * BLOCK))
    peak = max(env) or 1.0
    start = int(SECOND_HIT_AFTER * rate / size)
    span = 6
    best = 0.0
    for index in range(start, len(env) - span):
        if env[index] > peak * 0.25 and env[index] > 0.0:
            best = max(best, 20.0 * math.log10(env[index + span] / env[index]))
    return best


def measure(path):
    samples, rate = read_wav(path)
    shares, centroid = band_shares(samples, rate)
    env = envelope(samples, rate)
    return {
        "rate": rate,
        "seconds": round(len(samples) / rate, 3),
        "shares": shares,
        "centroid": centroid,
        "decay": decay_to(env, rate),
        "second": second_hit(env, rate),
    }


def main():
    paths = sorted(
        os.path.join(OUT_DIR, name)
        for name in os.listdir(OUT_DIR)
        if name.endswith(".wav")
    )
    if len(sys.argv) > 1:
        paths = sys.argv[1:]
    print(
        f"{'clip':24} {'rate':>6} {'s':>5} {'20-200':>7} {'200-1k':>7} "
        f"{'1-4k':>6} {'4k+':>6} {'centroid':>9} {'decay':>7} {'2nd':>6}"
    )
    for path in paths:
        row = measure(path)
        name = os.path.basename(path).replace(".wav", "")
        print(
            f"{name:24} {row['rate']:6d} {row['seconds']:5.2f} "
            f"{row['shares'][0]:7.3f} {row['shares'][1]:7.3f} "
            f"{row['shares'][2]:6.3f} {row['shares'][3]:6.3f} "
            f"{row['centroid']:7.0f}Hz {row['decay'] * 1000:5.0f}ms "
            f"{row['second']:6.1f}dB"
        )


if __name__ == "__main__":
    main()
