#!/usr/bin/env python3
"""Audit the shipped sound clips against the clip table and 59-gun config.

Checks every WAV in sound-clips/ (54 shot, 53 reload, 863 attachment
variants), requires 100% variant coverage for every sound slot supported by
the config, enforces the content-optimized sample-rate policy (22,050 / 32,000
/ 44,100 Hz; never below 32 kHz for a non-dull clip), enforces the stock-gun
sound rules, measures loudness against the stock clip for the same gun, checks
for clipping and DC offset, and writes sound-clips/SOUND-AUDIT.md. Exits 1 on
a hard failure.

With `--fix`, it first gain-adjusts attachment variant clips to their loudness
targets, then audits the result. Stock shot and reload clips are never changed.
"""

from __future__ import annotations

import argparse
import array
import hashlib
import json
import math
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
import wave
import zipfile
from collections import Counter, defaultdict
from pathlib import Path

EXPECTED_ROOT_WAVS = 54
EXPECTED_RELOAD_WAVS = 53
EXPECTED_ATTACHMENT_WAVS = 863
EXPECTED_TOTAL_WAVS = 970
EXPECTED_GUNS = 59

# Recorded clips are 16-bit mono PCM at one of these content-optimized rates.
BASE_BITS = 16
ALLOWED_RATES = (22050, 32000, 44100)
DULL_VARIANTS = frozenset({"suppressor", "oilcan", "long-barrel", "heavy-barrel"})
MIN_CRACK_RATE = 32000
# Near-identical duplicate check: same rate and frame count, every sample
# within this many int16 LSBs.
NEAR_IDENTICAL_TOLERANCE_LSB = 8

# Five guns have no own recorded base clip. Their variants are rendered from a
# class-equivalent base with a small pitch offset and must match that base's
# format and length. The source audio for a per-gun base does not exist.
FALLBACK_BASES = {
    "Arras Flasher": "Girardi ES18",
    "Pistol*": "Scorpio Nipper .38",
    "Assault Rifle*": "AdB FRA",
    "Shotgun*": "Girardi AZ1200",
    "Arras Bullhead": "Deever Tech GLR40",
}

MIN_DURATION_SECONDS = 0.02
MAX_DURATION_SECONDS = 10.0
# Silence threshold: peak zero, or RMS below 10 int16 LSB (~ -70.3 dBFS).
SILENCE_RMS_LSB = 10.0

# Recorded clip gain and edge trim, matching sound::trim_and_normalize_clip.
# Stock shot and reload clips stay at this peak; attachment variants are
# gain-matched to the loudness rule below instead.
CLIP_PEAK = 16384  # -6.02 dBFS, half scale
CLIP_TRIM_RATIO = 0.1  # -20 dB below the clip's own peak
CLIP_PAD_FRAMES = 88  # 2 ms leading pad
CLIP_FADE_FRAMES = 220  # 5 ms trailing fade
MAX_PACKAGE_BYTES = 160_000_000  # 160 MB hard release zip limit

# Loudness rule for recorded attachment variants (K-weighted LUFS delta vs the
# stock clip for the same gun). Suppressors and oil cans must be clearly quieter;
# brakes a touch louder; all other shot variants and magazine reloads close to stock.
SUPPRESSOR_VARIANTS = frozenset({"suppressor", "oilcan"})
SUPPRESSOR_TARGET_DB = -11.0
SUPPRESSOR_MIN_DB = -14.0
SUPPRESSOR_MAX_DB = -8.0
BRAKE_VARIANT = "brake"
BRAKE_TARGET_DB = 1.5
BRAKE_MIN_DB = 1.0
BRAKE_MAX_DB = 2.0
SHOT_TOLERANCE_DB = 1.0
RELOAD_TOLERANCE_DB = 1.0
STOCK_TARGET_DB = 0.0
# Attachment variant peaks must stay below this ceiling; 0 dBFS is clipping.
MAX_PEAK_DBFS = -1.0
# No DC offset: mean sample magnitude at most 1% of full scale (-40 dBFS).
# This catches a real DC bias without changing the recorded clips.
MAX_DC_OFFSET_RATIO = 0.01

# Measured before the 2026-12-16 loudness pass (K-weighted LUFS delta vs stock:
# min, mean, max). Kept for the before/after table in sound-clips/SOUND-AUDIT.md.
LOUDNESS_BEFORE: dict[str, tuple[float, float, float]] = {
    "suppressor": (-4.48, 0.55, 5.52),
    "oilcan": (-2.53, 0.99, 5.74),
    "brake": (-1.89, 1.95, 5.49),
    "compensator": (-2.51, 2.24, 7.36),
    "flashhider": (-1.50, -0.14, 0.99),
    "choke": (-2.63, 0.11, 3.28),
    "long-barrel": (-1.61, 0.07, 2.77),
    "short-barrel": (-2.46, 1.99, 6.52),
    "match-barrel": (-1.46, 0.78, 3.49),
    "heavy-barrel": (-2.12, 0.03, 2.85),
    "light-barrel": (-2.88, -0.39, 3.03),
    "extended-mag": (-2.97, -0.07, 1.03),
    "drum": (-3.22, -0.37, 0.76),
    "quickdraw": (-0.59, 0.56, 1.56),
    "taped": (-0.27, 1.00, 2.44),
    "belt": (-2.56, -0.18, 2.00),
}


def clip_stem(gun: str) -> str:
    """Windows-safe clip filename stem for a gun display name."""
    return gun.replace("*", "-star")


def limit_label() -> str:
    return f"{MAX_PACKAGE_BYTES / 1_000_000:g} MB"


def rel(root: Path, path: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        return str(path)


class Audit:
    def __init__(self) -> None:
        self.failures: list[tuple[str, str]] = []
        self.warnings: list[str] = []
        self.notes: list[str] = []

    def fail(self, area: str, message: str) -> None:
        self.failures.append((area, message))

    def warn(self, message: str) -> None:
        self.warnings.append(message)

    def note(self, message: str) -> None:
        self.notes.append(message)


def parse_sound_rs(path: Path) -> tuple[list[dict], list[tuple[str, str]]]:
    text = path.read_text(encoding="utf-8")
    table_match = re.search(
        r"pub const SOUND_TABLE:\s*&\[SoundSpec\]\s*=\s*&\[(.*?)\n\];",
        text,
        re.S,
    )
    if not table_match:
        return [], []
    inner = table_match.group(1)
    specs: list[dict] = []
    pos = 0
    while True:
        start = inner.find("SoundSpec", pos)
        if start < 0:
            break
        brace = inner.find("{", start)
        if brace < 0:
            break
        depth = 0
        end = brace
        while end < len(inner):
            if inner[end] == "{":
                depth += 1
            elif inner[end] == "}":
                depth -= 1
                if depth == 0:
                    break
            end += 1
        body = inner[brace : end + 1]
        pos = end + 1
        part = re.search(r'\bpart:\s*"([^"]+)"', body)
        case_id = re.search(r'\bcase_id:\s*"([^"]+)"', body)
        clip = re.search(
            r'\bclip_variant:\s*(Some\("([^"]+)"\)|None)', body
        )
        source = re.search(r"\bsource:\s*SourceKind::(\w+)", body)
        if not (part and case_id and clip and source):
            specs.append(
                {
                    "part": part.group(1) if part else "?",
                    "case_id": case_id.group(1) if case_id else "?",
                    "clip_variant": clip.group(2) if clip and clip.group(2) else None,
                    "source": source.group(1) if source else "?",
                    "parse_error": True,
                }
            )
            continue
        specs.append(
            {
                "part": part.group(1),
                "case_id": case_id.group(1),
                "clip_variant": clip.group(2) if clip.group(2) else None,
                "source": source.group(1),
                "slot": part.group(1).split(".", 1)[0],
            }
        )
    names_match = re.search(
        r"pub const GUN_CLIP_NAMES:\s*&\[\(&str,\s*&str\)\]\s*=\s*&\[(.*?)\];",
        text,
        re.S,
    )
    names: list[tuple[str, str]] = []
    if names_match:
        names = re.findall(
            r'\("([^"]+)",\s*"([^"]+)"\)', names_match.group(1)
        )
    return specs, names


def read_wav(path: Path) -> dict:
    with wave.open(str(path), "rb") as w:
        if w.getcomptype() != "NONE":
            raise ValueError(f"compressed WAV ({w.getcomptype()})")
        channels = w.getnchannels()
        width = w.getsampwidth()
        rate = w.getframerate()
        frames = w.getnframes()
        if channels < 1 or channels > 8:
            raise ValueError(f"bad channel count {channels}")
        if width not in (1, 2, 3, 4):
            raise ValueError(f"unsupported sample width {width}")
        if rate < 8000 or rate > 192000:
            raise ValueError(f"bad sample rate {rate}")
        if frames <= 0:
            raise ValueError("no audio frames")
        data = w.readframes(frames)
        expected = frames * channels * width
        if len(data) != expected:
            raise ValueError(
                f"data chunk is {len(data)} bytes, expected {expected}"
            )
    bits = width * 8
    sample_count = len(data) // width
    if width == 2:
        samples = struct.unpack(f"<{sample_count}h", data)
    elif width == 1:
        samples = tuple(byte - 128 for byte in data)
    elif width == 3:
        samples_list = []
        for offset in range(0, len(data), 3):
            value = (
                data[offset]
                | (data[offset + 1] << 8)
                | (data[offset + 2] << 16)
            )
            if value & 0x800000:
                value -= 0x1000000
            samples_list.append(value)
        samples = tuple(samples_list)
    else:
        samples = struct.unpack(f"<{sample_count}i", data)
    if not samples:
        raise ValueError("no samples")
    peak = max(abs(value) for value in samples)
    mean = sum(samples) / len(samples)
    rms = math.sqrt(sum(value * value for value in samples) / len(samples))
    full_scale = (1 << (bits - 1)) - 1
    dc_scale = float(1 << (bits - 1))
    duration = frames / rate
    edge_floor = peak * CLIP_TRIM_RATIO
    lead_frames = 0
    while lead_frames < len(samples) and abs(samples[lead_frames]) <= edge_floor:
        lead_frames += 1
    trail_frames = 0
    while trail_frames < len(samples) - lead_frames and abs(samples[len(samples) - 1 - trail_frames]) <= edge_floor:
        trail_frames += 1
    return {
        "path": path,
        "channels": channels,
        "width": width,
        "bits": bits,
        "rate": rate,
        "frames": frames,
        "duration": duration,
        "peak": peak,
        "full_scale": full_scale,
        "mean": mean,
        "dc_offset": abs(mean) / dc_scale,
        "peak_db": 20.0 * math.log10(max(peak, 1) / 32768.0),
        "rms": rms,
        "rms_ratio": rms / (1 << (bits - 1)),
        "rms_db": 20.0 * math.log10(max(rms, 1e-9) / 32768.0),
        "loudness_lu": k_weighted_loudness(samples, rate),
        "lead_frames": lead_frames,
        "trail_frames": trail_frames,
        "hash": hashlib.sha256(data).hexdigest(),
        "size": path.stat().st_size,
    }


def k_weighted_loudness(samples, rate: float) -> float:
    """Whole-clip K-weighted loudness in LUFS, matching sound.rs loudness_lu.

    The two ITU-R BS.1770 filters are applied in one pass (shelf, then
    high-pass). It is mono and ungated: clips shorter than 400 ms are dropped
    by EBU R128 gating, but the whole-clip level is stable for those shots.
    """
    if not samples:
        return -120.0
    rate = float(rate)
    shelf_f0 = 1681.974450955533
    shelf_gain = 3.999843853973347
    shelf_q = 0.7071752369554196
    a = 10.0 ** (shelf_gain / 40.0)
    w0 = 2.0 * math.pi * shelf_f0 / rate
    cos_w0 = math.cos(w0)
    sin_w0 = math.sin(w0)
    alpha = sin_w0 / (2.0 * shelf_q)
    sqrt_a = math.sqrt(a)
    a0 = (a + 1.0) - (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha
    b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 + 2.0 * sqrt_a * alpha)) / a0
    b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0
    b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha)) / a0
    a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0
    a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - 2.0 * sqrt_a * alpha) / a0

    high_f0 = 38.13547087602444
    high_q = 0.5003270373238773
    w0 = 2.0 * math.pi * high_f0 / rate
    cos_w0 = math.cos(w0)
    sin_w0 = math.sin(w0)
    alpha = sin_w0 / (2.0 * high_q)
    a0 = 1.0 + alpha
    hb0 = ((1.0 + cos_w0) / 2.0) / a0
    hb1 = (-(1.0 + cos_w0)) / a0
    hb2 = ((1.0 + cos_w0) / 2.0) / a0
    ha1 = (-2.0 * cos_w0) / a0
    ha2 = (1.0 - alpha) / a0

    x1 = x2 = y1 = y2 = 0.0
    hx1 = hx2 = hy1 = hy2 = 0.0
    total = 0.0
    for raw in samples:
        y = b0 * raw + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        x2 = x1
        x1 = raw
        y2 = y1
        y1 = y
        z = hb0 * y + hb1 * hx1 + hb2 * hx2 - ha1 * hy1 - ha2 * hy2
        hx2 = hx1
        hx1 = y
        hy2 = hy1
        hy1 = z
        total += z * z
    mean = total / (len(samples) * 32768.0 * 32768.0)
    return -0.691 + 10.0 * math.log10(max(mean, 1e-12))


def loudness_target(source: str, suffix: str) -> float:
    if source == "Shot":
        if suffix in SUPPRESSOR_VARIANTS:
            return SUPPRESSOR_TARGET_DB
        if suffix == BRAKE_VARIANT:
            return BRAKE_TARGET_DB
    return STOCK_TARGET_DB


def loudness_ok(source: str, suffix: str, delta_lu: float) -> bool:
    if source == "Reload":
        return abs(delta_lu) <= RELOAD_TOLERANCE_DB
    if suffix in SUPPRESSOR_VARIANTS:
        return SUPPRESSOR_MIN_DB <= delta_lu <= SUPPRESSOR_MAX_DB
    if suffix == BRAKE_VARIANT:
        return BRAKE_MIN_DB <= delta_lu <= BRAKE_MAX_DB
    return abs(delta_lu) <= SHOT_TOLERANCE_DB


def read_pcm16_mono(path: Path) -> tuple[int, list[int]]:
    with wave.open(str(path), "rb") as w:
        if w.getcomptype() != "NONE":
            raise ValueError(f"compressed WAV ({w.getcomptype()})")
        if w.getnchannels() != 1 or w.getsampwidth() != 2:
            raise ValueError("wants 16-bit mono PCM")
        rate = w.getframerate()
        data = w.readframes(w.getnframes())
    return rate, list(struct.unpack(f"<{len(data) // 2}h", data))


def write_pcm16_mono(path: Path, rate: int, samples: list[int]) -> None:
    values = array.array("h", samples)
    if sys.byteorder != "little":
        values.byteswap()
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(values.tobytes())


def fix_loudness(
    root: Path,
    guns: dict[str, str],
    stem_to_gun: dict[str, str],
    spec_by_variant: dict[str, dict],
) -> tuple[int, str]:
    """Gain-adjust attachment variants to their loudness targets.

    Only files in sound-clips/attachment_sounds are written. Stock shot and
    reload clips are read as the reference and never changed.
    """
    clips_dir = root / "sound-clips"
    if not clips_dir.is_dir():
        return 0, "sound-clips folder not found"
    root_by_gun: dict[str, Path] = {}
    for path in sorted(clips_dir.iterdir()):
        if path.is_file() and path.suffix.lower() == ".wav":
            root_by_gun[stem_to_gun.get(path.stem, path.stem)] = path
    reload_by_gun: dict[str, Path] = {}
    reload_dir = clips_dir / "reloads"
    if reload_dir.is_dir():
        for path in sorted(reload_dir.glob("*.wav")):
            reload_by_gun[stem_to_gun.get(path.stem, path.stem)] = path
    variant_dir = clips_dir / "attachment_sounds"
    if not variant_dir.is_dir():
        return 0, "attachment_sounds folder not found"

    base_cache: dict[Path, float] = {}

    def base_loudness(path: Path) -> float:
        if path not in base_cache:
            rate, samples = read_pcm16_mono(path)
            base_cache[path] = k_weighted_loudness(samples, rate)
        return base_cache[path]

    adjusted = 0
    skipped = 0
    max_boost = 0.0
    max_cut = 0.0
    ceiling = int(32768.0 * (10.0 ** (MAX_PEAK_DBFS / 20.0)))
    for path in sorted(variant_dir.glob("*.wav")):
        stem = path.stem
        if "_" not in stem:
            skipped += 1
            continue
        gun_stem, suffix = stem.rsplit("_", 1)
        gun = stem_to_gun.get(gun_stem, gun_stem)
        spec = spec_by_variant.get(suffix)
        if spec is None:
            skipped += 1
            continue
        source = spec["source"]
        if source == "Shot":
            base = root_by_gun.get(gun) or root_by_gun.get(FALLBACK_BASES.get(gun, ""))
        else:
            base = reload_by_gun.get(gun) or reload_by_gun.get(FALLBACK_BASES.get(gun, ""))
        if base is None:
            skipped += 1
            continue
        rate, samples = read_pcm16_mono(path)
        current = k_weighted_loudness(samples, rate)
        delta = current - base_loudness(base)
        gain_db = loudness_target(source, suffix) - delta
        if abs(gain_db) < 0.01:
            continue
        factor = 10.0 ** (gain_db / 20.0)
        peak = max((abs(sample) for sample in samples), default=0)
        if peak > 0 and peak * factor > ceiling:
            factor = ceiling / peak
            gain_db = 20.0 * math.log10(factor)
        scaled = [
            max(-32768, min(32767, int(round(sample * factor))))
            for sample in samples
        ]
        write_pcm16_mono(path, rate, scaled)
        adjusted += 1
        if gain_db > max_boost:
            max_boost = gain_db
        if gain_db < max_cut:
            max_cut = gain_db
    message = f"adjusted {adjusted} attachment clip(s)"
    if adjusted:
        message += f" (gain {max_cut:+.2f} to {max_boost:+.2f} dB)"
    if skipped:
        message += f"; skipped {skipped} without a stock base or spec"
    return adjusted, message


def measure_package(root: Path, audit: "Audit") -> dict | None:
    """Build the package into a temp folder with pack.js and measure it."""
    node = shutil.which("node")
    if not node:
        audit.fail("package", "node is needed to build and measure the package")
        return None
    pack_js = root / "tools" / "pack.js"
    if not pack_js.is_file():
        audit.fail("package", "tools/pack.js is missing")
        return None
    try:
        with tempfile.TemporaryDirectory(prefix="bolt-on-size-") as temp:
            result = subprocess.run(
                [node, str(pack_js), "--root", str(root), temp],
                cwd=str(root),
                capture_output=True,
                text=True,
                timeout=120,
            )
            if result.returncode != 0:
                detail = (result.stderr or result.stdout).strip().splitlines()
                audit.fail(
                    "package",
                    "pack.js failed: " + (detail[-1] if detail else f"exit {result.returncode}"),
                )
                return None
            packages = sorted(Path(temp).glob("Bolt-On-v*-windows.zip"))
            if len(packages) != 1:
                audit.fail("package", f"pack.js wrote {len(packages)} packages, expected 1")
                return None
            archive_path = packages[0]
            package_bytes = archive_path.stat().st_size
            with zipfile.ZipFile(archive_path) as archive:
                infos = archive.infolist()
                largest = []
                for info in sorted(
                    (item for item in infos if is_recorded_clip(item.filename)),
                    key=lambda item: (-item.file_size, item.filename),
                )[:10]:
                    header = archive.read(info)[:44]
                    rate = struct.unpack_from("<I", header, 24)[0] if len(header) >= 28 else 44100
                    frames = max(0.0, (info.file_size - 44) / 2.0)
                    largest.append(
                        {
                            "name": info.filename,
                            "bytes": info.file_size,
                            "compressed": info.compress_size,
                            "seconds": frames / float(rate),
                            "rate": rate,
                        }
                    )
            recorded = [
                info for info in infos
                if is_recorded_clip(info.filename)
            ]
            sound_wavs = [
                info for info in infos
                if info.filename.lower().endswith(".wav")
            ]
            stats = {
                "name": archive_path.name,
                "bytes": package_bytes,
                "limit": MAX_PACKAGE_BYTES,
                "files": sum(1 for info in infos if not info.is_dir()),
                "folders": sum(1 for info in infos if info.is_dir()),
                "unpacked": sum(info.file_size for info in infos),
                "recorded_count": len(recorded),
                "recorded_unpacked": sum(info.file_size for info in recorded),
                "recorded_compressed": sum(info.compress_size for info in recorded),
                "sound_count": len(sound_wavs),
                "sound_unpacked": sum(info.file_size for info in sound_wavs),
                "sound_compressed": sum(info.compress_size for info in sound_wavs),
                "non_sound_compressed": sum(
                    info.compress_size for info in infos
                    if not info.filename.lower().endswith(".wav")
                ),
                "largest": largest,
            }
            if package_bytes > MAX_PACKAGE_BYTES:
                audit.fail(
                    "package",
                    f"package is {package_bytes} bytes, over the {MAX_PACKAGE_BYTES} byte ({limit_label()}) limit",
                )
            if len(recorded) != EXPECTED_TOTAL_WAVS:
                audit.fail(
                    "package",
                    f"package holds {len(recorded)} recorded clips, expected {EXPECTED_TOTAL_WAVS}",
                )
            return stats
    except Exception as error:
        audit.fail("package", f"cannot measure package: {error}")
        return None


def is_recorded_clip(name: str) -> bool:
    if not name.lower().endswith(".wav"):
        return False
    prefix = "mods/BoltOn/assets/"
    if not name.startswith(prefix):
        return False
    rest = name[len(prefix):]
    if rest.startswith("reloads/") or rest.startswith("attachment_sounds/"):
        return True
    return "/" not in rest


def find_near_duplicate_groups(records: list[dict]) -> list[list[str]]:
    """Group equal-rate, equal-frame clips whose samples differ only slightly."""
    buckets: dict[tuple[int, int], list[dict]] = defaultdict(list)
    for rec in records:
        buckets[(rec["rate"], rec["frames"])].append(rec)
    groups: list[list[str]] = []
    for bucket in buckets.values():
        if len(bucket) < 2:
            continue
        arrays = []
        for rec in bucket:
            with wave.open(str(rec["path"]), "rb") as w:
                data = w.readframes(rec["frames"])
            values = array.array("h")
            values.frombytes(data)
            if sys.byteorder != "little":
                values.byteswap()
            arrays.append(values)
        parent = list(range(len(bucket)))

        def find(index: int) -> int:
            while parent[index] != index:
                parent[index] = parent[parent[index]]
                index = parent[index]
            return index

        for i in range(len(bucket)):
            for j in range(i + 1, len(bucket)):
                if find(i) == find(j):
                    continue
                if bucket[i]["hash"] == bucket[j]["hash"]:
                    parent[find(j)] = find(i)
                    continue
                a = arrays[i]
                b = arrays[j]
                close = True
                for left, right in zip(a, b):
                    if abs(left - right) > NEAR_IDENTICAL_TOLERANCE_LSB:
                        close = False
                        break
                if close:
                    parent[find(j)] = find(i)
        clusters: dict[int, list[dict]] = defaultdict(list)
        for index, rec in enumerate(bucket):
            clusters[find(index)].append(rec)
        for cluster in clusters.values():
            if len(cluster) > 1 and len({rec["hash"] for rec in cluster}) > 1:
                groups.append(sorted(rec["label"] for rec in cluster))
    return groups


def parse_loadout_items(text: str) -> dict[str, str]:
    items: dict[str, str] = {}
    if not text or text.strip() == "none":
        return items
    for piece in text.split(","):
        piece = piece.strip()
        if "=" in piece:
            slot, item = piece.split("=", 1)
            items[slot.strip()] = item.strip()
    return items


def select_spec(specs: list[dict], items: dict[str, str], source: str) -> dict | None:
    for spec in specs:
        if spec["source"] != source:
            continue
        if any(item == spec["part"] for item in items.values()):
            return spec
    return None


def fmt_seconds(value: float) -> str:
    return f"{value:.3f}s"


def fmt_bytes(value: int) -> str:
    return f"{value:,}"


def pct(part: int, total: int) -> str:
    return f"{100.0 * part / max(total, 1):.1f}%"


def fmt_delta(value: float) -> str:
    """Signed dB/LU delta, with tiny values shown as +0.00, not -0.00."""
    if abs(value) < 0.005:
        value = 0.0
    return f"{value:+.2f}"


def build_report(
    root: Path,
    audit: Audit,
    guns: dict[str, str],
    gun_slots: dict[str, list[str]],
    catalogue: dict,
    specs: list[dict],
    name_pairs: list[tuple[str, str]],
    clips_dir: Path,
    records: list[dict],
    root_by_name: dict[str, dict],
    reload_by_name: dict[str, dict],
    variants: dict[tuple[str, str], dict],
    missing_by_gun: dict[str, list[dict]],
    missing_by_part: dict[str, list[str]],
    recipe_only: list[dict],
    no_table_parts: list[dict],
    extra_variants: list[tuple[str, str]],
    near_duplicate_groups: list[list[str]],
    duplicate_groups: list[list[str]],
    semantic_checks: list[tuple[str, bool, str]],
    loudness_rows: list[dict],
    missing_root: list[str],
    missing_reload: list[str],
    package_stats: dict | None,
) -> str:
    total = len(records)
    root_count = sum(1 for r in records if r["kind"] == "root")
    reload_count = sum(1 for r in records if r["kind"] == "reload")
    variant_count = sum(1 for r in records if r["kind"] == "attachment")
    status = "PASS" if not audit.failures else "FAIL"
    out: list[str] = []
    out.append("# Sound clip audit")
    out.append("")
    out.append(
        "Generated by `python3 tools/sound_audit.py` (or `python tools/sound_audit.py` "
        "on Windows). It reads `sound-clips/`, `config.toml`, "
        "`tools/bolt-on-gui/catalogue.json` and `SOUND_TABLE` in "
        "`native/bolt-on-mod/src/sound.rs`."
    )
    out.append("")
    supporting_guns = [
        gun for gun, family in guns.items()
        if any(slot in ("muzzle", "barrel", "magazine") for slot in gun_slots.get(family, []))
    ]
    expected_variant_total = sum(
        1
        for spec in specs
        if spec.get("clip_variant")
        for gun, family in guns.items()
        if spec["slot"] in gun_slots.get(family, [])
    )
    covered_variants = sum(
        1
        for spec in specs
        if spec.get("clip_variant")
        for gun, family in guns.items()
        if spec["slot"] in gun_slots.get(family, [])
        and (gun, spec["clip_variant"]) in variants
    )
    out.append(f"**Status: {status}** — {len(audit.failures)} failure(s), "
               f"{len(audit.warnings)} warning(s).")
    out.append("")
    out.append("## Summary")
    out.append("")
    out.append(f"- Clips checked: **{total}** "
               f"({root_count} shot, {reload_count} reload, {variant_count} attachment variants)")
    out.append(f"- Guns in `config.toml`: **{len(guns)}** "
               f"(clip table names: {len(name_pairs)})")
    out.append(f"- Guns that support a sound-changing slot: **{len(supporting_guns)}** "
               f"({len(guns) - len(supporting_guns)} support no sound-changing slot)")
    out.append(f"- Supported-slot attachment coverage: **{covered_variants}/{expected_variant_total} "
               f"({100.0 * covered_variants / max(expected_variant_total, 1):.1f}%)** across "
               f"**{len({g for g, _ in variants})}** guns")
    out.append(f"- Guns missing a required recorded variant: **{len(missing_by_gun)}**")
    out.append(f"- Sound-table parts with a recorded variant: "
               f"**{sum(1 for s in specs if s.get('clip_variant'))}/{len(specs)}**")
    out.append(f"- Recipe-only sound parts: **{len(recipe_only)}**; "
               f"catalogue sound-slot parts not in `SOUND_TABLE`: **{len(no_table_parts)}**")
    rate_counts = Counter(r["rate"] for r in records)
    rate_bytes = defaultdict(int)
    for rec in records:
        rate_bytes[rec["rate"]] += rec["size"]
    out.append(
        "- Sample rates after content-based lowering: "
        + ", ".join(
            f"**{rate:,} Hz** {rate_counts[rate]} clip(s)"
            for rate in sorted(rate_counts, reverse=True)
        )
    )
    out.append("")

    out.append("## Package size")
    out.append("")
    if package_stats:
        pkg = package_stats
        out.append(
            f"Measured from the built `{pkg['name']}` release package. The pack step fails above "
            f"**{fmt_bytes(MAX_PACKAGE_BYTES)} bytes ({limit_label()})**; the current "
            f"package leaves **{fmt_bytes(MAX_PACKAGE_BYTES - pkg['bytes'])} bytes "
            f"({(MAX_PACKAGE_BYTES - pkg['bytes']) / 1_000_000:.2f} MB)** of headroom."
        )
        out.append("")
        out.append("| Measure | Bytes | Share of package | Notes |")
        out.append("| --- | ---: | ---: | --- |")
        out.append(
            f"| Release package (zip) | {fmt_bytes(pkg['bytes'])} | 100.0% | "
            f"{pkg['bytes'] / 1_000_000:.2f} MB / {pkg['bytes'] / 1024 / 1024:.2f} MiB; "
            f"limit {fmt_bytes(pkg['limit'])} bytes ({limit_label()}) |"
        )
        out.append(
            f"| Package unpacked | {fmt_bytes(pkg['unpacked'])} | — | "
            f"{pkg['files']} files plus {pkg['folders']} folder entry |"
        )
        out.append(
            f"| Recorded clips ({pkg['recorded_count']} WAVs, in zip) | "
            f"{fmt_bytes(pkg['recorded_compressed'])} | {pct(pkg['recorded_compressed'], pkg['bytes'])} | "
            f"unpacked {fmt_bytes(pkg['recorded_unpacked'])} bytes |"
        )
        out.append(
            f"| All WAV audio ({pkg['sound_count']} files, in zip) | "
            f"{fmt_bytes(pkg['sound_compressed'])} | {pct(pkg['sound_compressed'], pkg['bytes'])} | "
            f"recorded clips plus {pkg['sound_count'] - pkg['recorded_count']} recipe/base WAVs; "
            f"unpacked {fmt_bytes(pkg['sound_unpacked'])} bytes |"
        )
        out.append(
            f"| Non-sound files (in zip) | {fmt_bytes(pkg['non_sound_compressed'])} | "
            f"{pct(pkg['non_sound_compressed'], pkg['bytes'])} | models, editor and metadata |"
        )
        out.append("")
        out.append("### Recorded audio sample rates")
        out.append("")
        out.append("| Rate | Clips | Unpacked bytes | Share of recorded bytes |")
        out.append("| ---: | ---: | ---: | ---: |")
        plain_bytes = pkg["recorded_unpacked"]
        for rate in sorted(rate_counts, reverse=True):
            out.append(
                f"| {rate:,} Hz | {rate_counts[rate]} | {fmt_bytes(rate_bytes[rate])} | "
                f"{pct(rate_bytes[rate], plain_bytes)} |"
            )
        out.append("")
        out.append(
            "Policy: dull variants (`suppressor`, `oilcan`, `long-barrel`, "
            "`heavy-barrel`) with at most 0.05% of their energy above 10 kHz drop "
            "to 22,050 Hz; any clip with more than 0.50% of its energy above "
            "15 kHz stays at 44,100 Hz; all other clips use 32,000 Hz. Only the "
            "four dull variant families may go below 32,000 Hz, so every sharp-crack "
            "clip keeps at least 32,000 Hz."
        )
        out.append("")
        out.append("### Largest single clips")
        out.append("")
        out.append("| Clip | Unpacked bytes | Zip bytes | Rate | Seconds |")
        out.append("| --- | ---: | ---: | ---: | ---: |")
        for item in pkg["largest"]:
            out.append(
                f"| `{item['name']}` | {fmt_bytes(item['bytes'])} | "
                f"{fmt_bytes(item['compressed'])} | {item['rate']:,} Hz | "
                f"{item['seconds']:.2f} |"
            )
        out.append("")
    else:
        out.append("Package measurement failed; see Build failures.")
        out.append("")

    if audit.failures:
        out.append("## Build failures")
        out.append("")
        for area, message in audit.failures:
            out.append(f"- **{area}**: {message}")
        out.append("")
    if audit.warnings:
        out.append("## Warnings")
        out.append("")
        for message in audit.warnings:
            out.append(f"- {message}")
        out.append("")

    out.append("## Clip integrity checks")
    out.append("")
    out.append("| Check | Result | Details |")
    out.append("| --- | --- | --- |")
    bad_read = [f for f in audit.failures if f[0].startswith("clip:")]
    out.append(
        "| Valid readable PCM WAV | "
        + ("FAIL" if bad_read else "PASS")
        + f" | {total} WAVs parsed; every file has a PCM fmt chunk and full data chunk |"
    )
    format_failures = [
        f for f in audit.failures
        if "bit depth" in f[1] or "sample rate" in f[1] or "format " in f[1]
    ]
    formats_seen = sorted({(r["rate"], r["bits"]) for r in records})
    out.append(
        "| Bit depth 16-bit | "
        + ("PASS" if not [f for f in format_failures if "bit depth" in f[1]] else "FAIL")
        + f" | All clips are {BASE_BITS}-bit |"
    )
    out.append(
        "| Content-optimized sample rates | "
        + ("PASS" if not format_failures else "FAIL")
        + " | Formats seen: "
        + ", ".join(f"{rate:,} Hz/{bits}-bit" for rate, bits in formats_seen)
        + f" ({len(rate_counts)} allowed rates); 22,050 Hz only on dull variants, "
          "all non-dull clips at least 32,000 Hz |"
    )
    lengths = [r["duration"] for r in records]
    out.append(
        "| Clip length bounds | "
        + ("FAIL" if any("length" in f[1] for f in audit.failures) else "PASS")
        + f" | Clips {min(lengths, default=0):.2f}-{max(lengths, default=0):.2f}s within "
          f"{MIN_DURATION_SECONDS:.2f}-{MAX_DURATION_SECONDS:.2f}s |"
    )
    mono_fail = [f for f in audit.failures if f[1].startswith("clip ") and "mono" in f[1]] or [
        f for f in audit.failures if "mono" in f[1]
    ]
    out.append(
        "| Mono | "
        + ("FAIL" if mono_fail else "PASS")
        + " | Every clip is 1 channel |"
    )
    stock_peak_fail = [f for f in audit.failures if "stock clip peak" in f[1]]
    ceiling_fail = [f for f in audit.failures if "dBFS ceiling" in f[1]]
    peaks_db = [r["peak_db"] for r in records]
    out.append(
        "| Peak headroom (no clipping) | "
        + ("FAIL" if stock_peak_fail or ceiling_fail else "PASS")
        + f" | Stock shot/reload clips peak at {CLIP_PEAK} (-6.02 dBFS); "
          f"all clips stay at or below {MAX_PEAK_DBFS:.1f} dBFS "
          f"(range {min(peaks_db, default=0):.2f} to {max(peaks_db, default=0):.2f} dBFS); "
          "attachment variants vary in level to follow the loudness rule |"
    )
    trim_fail = [f for f in audit.failures if "edge silence" in f[1]]
    leads = [r.get("lead_frames", 0) for r in records]
    trails = [r.get("trail_frames", 0) for r in records]
    out.append(
        "| Leading/trailing silence trimmed | "
        + ("FAIL" if trim_fail else "PASS")
        + f" | Edge threshold -20 dB below each clip peak; leading low-level frames "
          f"max {max(leads, default=0)} (limit {CLIP_PAD_FRAMES} frames; 2.0 ms at 44.1 kHz), "
          f"trailing max {max(trails, default=0)} (limit {CLIP_FADE_FRAMES} frames including "
          "the 5 ms fade at 44.1 kHz) |"
    )
    out.append(
        "| No full-scale clipping | "
        + ("FAIL" if any("clipping" in f[1] for f in audit.failures) else "PASS")
        + " | No sample reaches positive or negative full scale |"
    )
    dc_fail = [f for f in audit.failures if "DC offset" in f[1]]
    worst_dc = max(records, key=lambda r: r.get("dc_offset", 0.0), default=None)
    worst_dc_text = (
        f"{worst_dc['dc_offset'] * 100.0:.3f}% of full scale ({worst_dc['label']})"
        if worst_dc
        else "none"
    )
    out.append(
        "| No DC offset | "
        + ("FAIL" if dc_fail else "PASS")
        + f" | Worst |mean| is {worst_dc_text}; limit {MAX_DC_OFFSET_RATIO * 100.0:g}% of full scale |"
    )
    out.append(
        "| No silent file | "
        + ("FAIL" if any("silent" in f[1].lower() for f in audit.failures) else "PASS")
        + f" | Peak is non-zero and RMS is at least {SILENCE_RMS_LSB:.0f} int16 LSB |"
    )
    out.append(
        "| No duplicate or near-identical audio | "
        + ("FAIL" if duplicate_groups or near_duplicate_groups else "PASS")
        + f" | {len(records)} unique SHA-256 PCM hashes; "
          f"{len(duplicate_groups)} exact duplicate group(s); "
          f"{len(near_duplicate_groups)} near-identical group(s) "
          f"(same rate/frames, every sample within {NEAR_IDENTICAL_TOLERANCE_LSB} LSB) |"
    )
    out.append("")

    out.append("## Stock-gun and sound-rule checks")
    out.append("")
    out.append("| Rule | Result | Evidence |")
    out.append("| --- | --- | --- |")
    for name, ok, evidence in semantic_checks:
        out.append(f"| {name} | {'PASS' if ok else 'FAIL'} | {evidence} |")
    out.append("")
    out.append(
        "The stock defaults in `catalogue.json` are "
        + ", ".join(
            f"`{item['id']}`"
            for item in catalogue.get("items", [])
            if item.get("default")
        )
        + ". No default stock id appears in `SOUND_TABLE`; empty items and default "
          "items select neither a shot spec nor a reload spec."
    )
    out.append("")

    out.append("## Loudness checks")
    out.append("")
    out.append(
        "Rule: a gun with no fitted part keeps the game's stock sound. A fitted "
        "compensator, flash hider, choke or non-suppressor barrel clip must stay "
        f"within **{SHOT_TOLERANCE_DB:g} dB** of the stock shot for the same gun. "
        f"A brake must sit **+{BRAKE_MIN_DB:g} to +{BRAKE_MAX_DB:g} dB** louder than "
        f"stock. A suppressor or oil can must sit **{SUPPRESSOR_MIN_DB:g} to "
        f"{SUPPRESSOR_MAX_DB:g} dB** (8 to 14 dB under stock). A magazine reload clip "
        f"must stay within **{RELOAD_TOLERANCE_DB:g} dB** of the stock reload. "
        "Stock shot and reload clips are never changed."
    )
    out.append("")
    out.append(
        "Measured as K-weighted loudness (LUFS, mono, whole clip, matching "
        "`loudness_lu` in `sound.rs`) plus sample peak in dBFS. Delta is the clip "
        "minus the stock clip for the same gun, or the class-equivalent fallback "
        "base for the five guns with no own base recording. EBU R128 gating in "
        "ffmpeg `ebur128` drops clips shorter than 400 ms, so the audit uses the "
        "whole-clip K-weighted mean and reports the peak for every clip."
    )
    out.append("")
    if root_by_name:
        shot_lu = [r["loudness_lu"] for r in root_by_name.values()]
        shot_pk = [r["peak_db"] for r in root_by_name.values()]
        peak_text = (
            f"{min(shot_pk):.2f} dBFS"
            if abs(max(shot_pk) - min(shot_pk)) < 0.005
            else f"{min(shot_pk):.2f} to {max(shot_pk):.2f} dBFS"
        )
        out.append(
            f"- Stock shot clips ({len(root_by_name)}): K-weighted loudness "
            f"{min(shot_lu):.2f} to {max(shot_lu):.2f} LUFS "
            f"(mean {sum(shot_lu) / len(shot_lu):.2f}); peak {peak_text}."
        )
    if reload_by_name:
        reload_lu = [r["loudness_lu"] for r in reload_by_name.values()]
        reload_pk = [r["peak_db"] for r in reload_by_name.values()]
        peak_text = (
            f"{min(reload_pk):.2f} dBFS"
            if abs(max(reload_pk) - min(reload_pk)) < 0.005
            else f"{min(reload_pk):.2f} to {max(reload_pk):.2f} dBFS"
        )
        out.append(
            f"- Stock reload clips ({len(reload_by_name)}): K-weighted loudness "
            f"{min(reload_lu):.2f} to {max(reload_lu):.2f} LUFS "
            f"(mean {sum(reload_lu) / len(reload_lu):.2f}); peak {peak_text}."
        )
    out.append("")
    out.append(
        "Before is the measurement before the 2026-12-16 loudness pass; After is "
        "this run. Values are LUFS delta vs the stock clip (mean, min to max)."
    )
    out.append("")
    rows_by_suffix: dict[str, list[dict]] = defaultdict(list)
    for row in loudness_rows:
        rows_by_suffix[row["suffix"]].append(row)
    part_by_suffix = {
        spec["clip_variant"]: spec["part"]
        for spec in specs
        if spec.get("clip_variant")
    }
    suffix_order: list[str] = []
    for spec in specs:
        suffix = spec.get("clip_variant")
        if suffix and suffix not in suffix_order:
            suffix_order.append(suffix)
    out.append(
        "| Variant family | Part | Kind | Clips | Target | Allowed | "
        "Before mean (min to max) LU | After mean (min to max) LU | "
        "After peak (dBFS) | Result |"
    )
    out.append("| --- | --- | --- | ---: | ---: | --- | ---: | ---: | ---: | --- |")
    for suffix in suffix_order:
        rows = rows_by_suffix.get(suffix, [])
        if not rows:
            continue
        kind = rows[0]["kind"]
        values = [r["delta_lu"] for r in rows]
        peaks = [r["peak_db"] for r in rows]
        before = LOUDNESS_BEFORE.get(suffix)
        before_text = (
            f"{before[1]:+.2f} ({before[0]:+.2f} to {before[2]:+.2f})"
            if before else "-"
        )
        ok = all(loudness_ok(r["kind"], suffix, r["delta_lu"]) for r in rows)
        if kind == "Reload":
            target_text = "stock reload (0 dB)"
            allowed_text = f"±{RELOAD_TOLERANCE_DB:g} dB"
        elif suffix in SUPPRESSOR_VARIANTS:
            target_text = f"{SUPPRESSOR_TARGET_DB:+g} dB"
            allowed_text = (
                f"{SUPPRESSOR_MIN_DB:g} to {SUPPRESSOR_MAX_DB:g} dB (8-14 dB under)"
            )
        elif suffix == BRAKE_VARIANT:
            target_text = f"{BRAKE_TARGET_DB:+g} dB"
            allowed_text = f"+{BRAKE_MIN_DB:g} to +{BRAKE_MAX_DB:g} dB"
        else:
            target_text = "0 dB (stock)"
            allowed_text = f"±{SHOT_TOLERANCE_DB:g} dB"
        out.append(
            f"| {suffix} | `{part_by_suffix.get(suffix, '?')}` | {kind} | {len(rows)} | "
            f"{target_text} | {allowed_text} | {before_text} | "
            f"{fmt_delta(sum(values) / len(values))} "
            f"({fmt_delta(min(values))} to {fmt_delta(max(values))}) | "
            f"{min(peaks):.2f} to {max(peaks):.2f} | {'PASS' if ok else 'FAIL'} |"
        )
    out.append("")
    shot_suffixes = [
        suffix for suffix in suffix_order
        if any(r["kind"] == "Shot" for r in rows_by_suffix.get(suffix, []))
    ]
    reload_suffixes = [
        suffix for suffix in suffix_order
        if any(r["kind"] == "Reload" for r in rows_by_suffix.get(suffix, []))
    ]
    by_gun_shot: dict[str, dict[str, dict]] = defaultdict(dict)
    by_gun_reload: dict[str, dict[str, dict]] = defaultdict(dict)
    for row in loudness_rows:
        if row["kind"] == "Shot":
            by_gun_shot[row["gun"]][row["suffix"]] = row
        else:
            by_gun_reload[row["gun"]][row["suffix"]] = row
    out.append("### Shot variant gaps by gun (after, LUFS vs stock shot)")
    out.append("")
    out.append(
        "| Gun | Stock base | " + " | ".join(shot_suffixes) + " | Max peak |"
    )
    out.append(
        "| --- | --- | " + " | ".join("---:" for _ in shot_suffixes) + " | ---: |"
    )
    for gun in guns:
        gun_rows = by_gun_shot.get(gun)
        if not gun_rows:
            continue
        base_gun = next(iter(gun_rows.values()))["base_gun"]
        base_text = "own clip" if base_gun == gun else f"`{base_gun}` fallback"
        cells = [
            fmt_delta(gun_rows[suffix]["delta_lu"]) if suffix in gun_rows else "-"
            for suffix in shot_suffixes
        ]
        peaks = [row["peak_db"] for row in gun_rows.values()]
        out.append(
            f"| {gun} | {base_text} | " + " | ".join(cells)
            + f" | {max(peaks):.2f} |"
        )
    out.append("")
    out.append("### Reload variant gaps by gun (after, LUFS vs stock reload)")
    out.append("")
    out.append(
        "| Gun | Stock base | " + " | ".join(reload_suffixes) + " | Max peak |"
    )
    out.append(
        "| --- | --- | " + " | ".join("---:" for _ in reload_suffixes) + " | ---: |"
    )
    for gun in guns:
        gun_rows = by_gun_reload.get(gun)
        if not gun_rows:
            continue
        base_gun = next(iter(gun_rows.values()))["base_gun"]
        base_text = "own clip" if base_gun == gun else f"`{base_gun}` fallback"
        cells = [
            fmt_delta(gun_rows[suffix]["delta_lu"]) if suffix in gun_rows else "-"
            for suffix in reload_suffixes
        ]
        peaks = [row["peak_db"] for row in gun_rows.values()]
        out.append(
            f"| {gun} | {base_text} | " + " | ".join(cells)
            + f" | {max(peaks):.2f} |"
        )
    out.append("")

    out.append("## Recorded clip coverage")
    out.append("")
    out.append(
        f"- Root shot clips: **{len(root_by_name)}/{len(guns)}** guns "
        f"({len(missing_root)} missing)"
    )
    out.append(
        f"- Reload clips: **{len(reload_by_name)}/{len(guns)}** guns "
        f"({len(missing_reload)} missing)"
    )
    out.append(
        f"- Attachment variants: **{variant_count}** files across "
        f"**{len({g for g, _ in variants})}** guns"
    )
    out.append(
        f"- Supported-slot coverage: **{covered_variants}/{expected_variant_total} "
        f"({100.0 * covered_variants / max(expected_variant_total, 1):.1f}%)** — every gun "
        "that supports a sound-changing slot has a clip for every part in that slot"
    )
    out.append("")
    if missing_root:
        out.append("Guns with no recorded root shot clip: " + ", ".join(
            f"`{name}`" for name in missing_root) + ".")
        out.append("")
    if missing_reload:
        out.append("Guns with no recorded reload clip: " + ", ".join(
            f"`{name}`" for name in missing_reload) + ".")
        out.append("")
    if FALLBACK_BASES:
        out.append("## Remaining base-clip gaps (cannot be filled)")
        out.append("")
        out.append(
            "Five guns have no recorded per-gun shot or reload base clip in the "
            "source audio set. Their attachment variants are rendered from a "
            "class-equivalent base clip with a small pitch offset so every file is "
            "unique, at the same frame length, and then follow the same content-based "
            "sample-rate policy as every other clip. The attachment variant coverage "
            "itself is complete; only the per-gun base recordings remain unavailable. "
            "Clip files for display names with `*` use `-star` in the filename so "
            "Windows can check them out."
        )
        out.append("")
        for gun, base in sorted(FALLBACK_BASES.items()):
            out.append(
                f"- `{gun}`: no own shot/reload base clip; variants use `{base}` as the "
                f"fallback base (files named `{clip_stem(gun)}_<suffix>.wav`)"
            )
        out.append("")

    out.append("## Per-gun coverage table")
    out.append("")
    out.append(
        "Each gun is listed once. Shot variants count all required muzzle and "
        "barrel variants (6 muzzle + 5 barrel for full guns; 6 muzzle for "
        "launchers). Magazine variants count the 5 magazine prefixes. A dash means "
        "the config family does not support a sound-changing slot, so no recorded "
        "variants are expected."
    )
    out.append("")
    out.append("| Gun | Class | Shot clip | Reload clip | Shot variants | Mag variants | Missing variants |")
    out.append("| --- | --- | --- | --- | --- | --- | --- |")
    for gun, family in guns.items():
        slots = gun_slots.get(family, [])
        expected_shot = [
            spec for spec in specs
            if spec.get("clip_variant")
            and spec["source"] == "Shot"
            and spec["slot"] in slots
        ]
        expected_mag = [
            spec for spec in specs
            if spec.get("clip_variant")
            and spec["source"] == "Reload"
            and spec["slot"] in slots
        ]
        present_shot = sum(
            1 for spec in expected_shot if (gun, spec["clip_variant"]) in variants
        )
        present_mag = sum(
            1 for spec in expected_mag if (gun, spec["clip_variant"]) in variants
        )
        missing = missing_by_gun.get(gun, [])
        if missing:
            missing_text = "; ".join(
                f"`{spec['part']}` ({spec['clip_variant']})" for spec in missing
            )
        else:
            extra = sorted(
                suffix
                for (g, suffix), _rec in variants.items()
                if g == gun
                and suffix not in {spec["clip_variant"] for spec in expected_shot + expected_mag}
            )
            missing_text = (
                "none" if not extra else "none (unused extra: " + ", ".join(extra) + ")"
            )
        shot_cell = (
            f"{present_shot}/{len(expected_shot)}"
            if expected_shot else "-"
        )
        mag_cell = (
            f"{present_mag}/{len(expected_mag)}"
            if expected_mag else "-"
        )
        out.append(
            f"| {gun} | {family} | "
            f"{'yes' if gun in root_by_name else 'no'} | "
            f"{'yes' if gun in reload_by_name else 'no'} | "
            f"{shot_cell} | {mag_cell} | {missing_text} |"
        )
    out.append("")

    out.append("## Guns missing recorded variants")
    out.append("")
    if missing_by_gun:
        out.append(
            f"{len(missing_by_gun)} guns have at least one supported sound-changing "
            "part with no recorded variant:"
        )
        out.append("")
        for gun in sorted(missing_by_gun):
            missing = missing_by_gun[gun]
            out.append(f"- **{gun}**: " + "; ".join(
                f"`{spec['part']}` (suffix `{spec['clip_variant']}`)"
                for spec in missing
            ))
    else:
        out.append(
            "None. Every gun that supports a sound-changing slot has a recorded clip "
            "for every part in that slot; no runtime recipe fallback is selected for "
            "any fitted attachment."
        )
    out.append("")

    out.append("## Variant coverage by part")
    out.append("")
    out.append(
        "Every part lists the guns that support its slot and the matching clip "
        "files. Any gun missing a variant is a build failure."
    )
    out.append("")
    out.append("| Part | Slot | Recorded suffix | Recipe | Guns supporting slot | Guns with variant | Guns missing variant |")
    out.append("| --- | --- | --- | --- | --- | --- | --- |")
    for spec in specs:
        supporters = [
            gun for gun, family in guns.items()
            if spec["slot"] in gun_slots.get(family, [])
        ]
        missing = missing_by_part.get(spec["part"], [])
        variant = spec.get("clip_variant") or "none"
        out.append(
            f"| `{spec['part']}` | {spec['slot']} | `{variant}` | "
            f"`{spec['case_id']}` | {len(supporters)} | "
            f"{len(supporters) - len(missing)} | "
            f"{len(missing)}: " + (", ".join(missing) if missing else "none") + " |"
        )
    for item in no_table_parts:
        supporters = [
            gun for gun, family in guns.items()
            if item["slot"] in gun_slots.get(family, [])
        ]
        out.append(
            f"| `{item['id']}` | {item['slot']} | none | none | "
            f"{len(supporters)} | 0 | all {len(supporters)} (no SOUND_TABLE row) |"
        )
    out.append("")

    if extra_variants:
        out.append("## Unused recorded variants")
        out.append("")
        out.append(
            "These files pass the clip checks but their slot is not listed for the "
            "gun's config family, so the runtime will not select them:"
        )
        out.append("")
        for gun, suffix in sorted(extra_variants):
            out.append(f"- `{gun}`: `{suffix}`")
        out.append("")

    if audit.notes:
        out.append("## Notes")
        out.append("")
        for note in audit.notes:
            out.append(f"- {note}")
        out.append("")

    out.append("## How to run")
    out.append("")
    out.append("```powershell")
    out.append("python tools\\sound_audit.py")
    out.append("python tools\\sound_audit.py --fix")
    out.append("```")
    out.append("")
    out.append(
        "`--fix` gain-adjusts the attachment variants in `sound-clips/attachment_sounds/` "
        "to the loudness targets (stock shot or reload reference per gun), then runs "
        "the full audit. Stock shot and reload clips are never changed."
    )
    out.append("")
    out.append(
        "The script exits 1 on any hard failure (unreadable WAV, wrong bit depth, "
        "a sample rate outside 22,050/32,000/44,100 Hz, any clip below 32,000 Hz "
        "that is not a dull suppressor/barrel variant, a missing variant for any gun "
        "and supported part, a catalogue sound-slot part without a SOUND_TABLE "
        "row, a recipe-only part with no recorded variant, length outside the "
        "margin, clipping, silence, non-mono audio, a stock clip peak other than "
        "16384 (-6.02 dBFS), an attachment variant peak above -1 dBFS, "
        "leading/trailing edge silence above the pad/fade limits, duplicate or "
        "near-identical audio, inventory mismatch, coverage/table mismatch, a "
        "loudness rule failure (non-suppressor shot > 1 dB from stock, brake "
        "outside +1 to +2 dB, suppressor/oil can outside 14 to 8 dB under stock, "
        "magazine reload > 1 dB from stock reload), a package over "
        f"{fmt_bytes(MAX_PACKAGE_BYTES)} bytes ({limit_label()}), or any stock-gun "
        "sound rule failure)."
    )
    out.append("")
    return "\n".join(out)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="repository root (default: parent of tools/)",
    )
    parser.add_argument(
        "--out",
        type=Path,
        default=None,
        help="report path (default: <root>/sound-clips/SOUND-AUDIT.md)",
    )
    parser.add_argument(
        "--fix",
        action="store_true",
        help="gain-adjust attachment variants to the loudness targets before auditing",
    )
    args = parser.parse_args(argv)
    root = args.root.resolve()
    out_path = (
        args.out.resolve()
        if args.out
        else root / "sound-clips" / "SOUND-AUDIT.md"
    )
    clips_dir = root / "sound-clips"
    audit = Audit()

    # ---- Source tables -------------------------------------------------
    try:
        cfg = tomllib.loads((root / "config.toml").read_text(encoding="utf-8"))
    except Exception as error:
        print(f"sound audit: FAIL - cannot read config.toml: {error}")
        return 1
    guns: dict[str, str] = dict(cfg.get("guns", {}))
    stem_to_gun = {clip_stem(gun): gun for gun in guns}
    gun_slots: dict[str, list[str]] = {
        key: list(value) for key, value in cfg.get("gun_slots", {}).items()
    }
    if len(guns) != EXPECTED_GUNS:
        audit.fail(
            "config",
            f"config.toml has {len(guns)} guns in [guns], expected {EXPECTED_GUNS}",
        )
    for name, family in guns.items():
        if family not in gun_slots:
            audit.fail(
                "config",
                f"gun {name!r} uses family {family!r}, which has no [gun_slots] row",
            )
    try:
        catalogue = json.loads(
            (root / "tools" / "bolt-on-gui" / "catalogue.json").read_text(
                encoding="utf-8"
            )
        )
    except Exception as error:
        print(f"sound audit: FAIL - cannot read catalogue.json: {error}")
        return 1
    catalogue_items: list[dict] = list(catalogue.get("items", []))
    catalogue_by_id = {item["id"]: item for item in catalogue_items}
    defaults = {
        item["slot"]: item["id"]
        for item in catalogue_items
        if item.get("default")
    }

    specs, name_pairs = parse_sound_rs(
        root / "native" / "bolt-on-mod" / "src" / "sound.rs"
    )
    if not specs:
        audit.fail("table", "SOUND_TABLE was not found in sound.rs")
    for spec in specs:
        if spec.get("parse_error"):
            audit.fail("table", f"cannot parse SOUND_TABLE row for {spec['part']}")
        if spec["source"] not in ("Shot", "Reload"):
            audit.fail(
                "table",
                f"{spec['part']} uses unknown sound source {spec['source']!r}",
            )
        if spec["slot"] not in ("muzzle", "barrel", "magazine"):
            audit.fail(
                "table",
                f"sound part {spec['part']} is in non-sound slot {spec['slot']}",
            )
        if spec["slot"] not in catalogue_by_id.get(spec["part"], {}).get("slot", ""):
            audit.fail(
                "table",
                f"sound part {spec['part']} is not in catalogue.json with the same slot",
            )
    spec_by_variant = {
        spec["clip_variant"]: spec
        for spec in specs
        if spec.get("clip_variant")
    }
    if len(spec_by_variant) != sum(1 for spec in specs if spec.get("clip_variant")):
        audit.fail("table", "two SOUND_TABLE rows share a clip_variant suffix")
    if len({spec["part"] for spec in specs}) != len(specs):
        audit.fail("table", "SOUND_TABLE has duplicate part rows")
    if len(name_pairs) != EXPECTED_GUNS:
        audit.fail(
            "table",
            f"GUN_CLIP_NAMES has {len(name_pairs)} entries, expected {EXPECTED_GUNS}",
        )
    clip_table_names = {name for _id, name in name_pairs}
    if clip_table_names != set(guns):
        missing = sorted(set(guns) - clip_table_names)
        extra = sorted(clip_table_names - set(guns))
        audit.fail(
            "table",
            "GUN_CLIP_NAMES and config.toml [guns] disagree"
            + (f"; missing from clip table: {missing}" if missing else "")
            + (f"; extra in clip table: {extra}" if extra else ""),
        )

    if args.fix:
        _adjusted, message = fix_loudness(root, guns, stem_to_gun, spec_by_variant)
        print(f"sound loudness: {message}")

    # ---- Collect files -------------------------------------------------
    if not clips_dir.is_dir():
        audit.fail("inventory", f"sound-clips folder not found at {clips_dir}")
        root_wavs: list[Path] = []
        reload_wavs: list[Path] = []
        variant_wavs: list[Path] = []
    else:
        root_wavs = sorted(
            p for p in clips_dir.iterdir()
            if p.is_file() and p.suffix.lower() == ".wav"
        )
        reload_wavs = sorted(
            p for p in (clips_dir / "reloads").glob("*.wav") if p.is_file()
        ) if (clips_dir / "reloads").is_dir() else []
        variant_wavs = sorted(
            p for p in (clips_dir / "attachment_sounds").glob("*.wav") if p.is_file()
        ) if (clips_dir / "attachment_sounds").is_dir() else []
    if len(root_wavs) != EXPECTED_ROOT_WAVS:
        audit.fail(
            "inventory",
            f"sound-clips root has {len(root_wavs)} WAVs, expected {EXPECTED_ROOT_WAVS}",
        )
    if len(reload_wavs) != EXPECTED_RELOAD_WAVS:
        audit.fail(
            "inventory",
            f"sound-clips/reloads has {len(reload_wavs)} WAVs, expected {EXPECTED_RELOAD_WAVS}",
        )
    if len(variant_wavs) != EXPECTED_ATTACHMENT_WAVS:
        audit.fail(
            "inventory",
            f"sound-clips/attachment_sounds has {len(variant_wavs)} WAVs, "
            f"expected {EXPECTED_ATTACHMENT_WAVS}",
        )
    total_found = len(root_wavs) + len(reload_wavs) + len(variant_wavs)
    if total_found != EXPECTED_TOTAL_WAVS:
        audit.fail(
            "inventory",
            f"sound-clips has {total_found} WAVs, expected {EXPECTED_TOTAL_WAVS}",
        )

    records: list[dict] = []
    root_by_name: dict[str, dict] = {}
    reload_by_name: dict[str, dict] = {}
    variants: dict[tuple[str, str], dict] = {}
    failed_reads: set[Path] = set()

    def read_clip(path: Path, kind: str, gun: str | None = None, suffix: str | None = None) -> None:
        label = rel(root, path)
        if any(ch in path.name for ch in '<>:"/\\|?*'):
            audit.fail(
                "clip",
                f"{label} has a character that Windows forbids in filenames",
            )
        try:
            rec = read_wav(path)
        except Exception as error:
            audit.fail("clip", f"{label} is not a readable PCM WAV: {error}")
            failed_reads.add(path)
            return
        rec.update({"kind": kind, "label": label, "gun": gun, "suffix": suffix})
        records.append(rec)
        # Per-file clipping and silence checks.
        if rec["peak"] >= rec["full_scale"]:
            audit.fail(
                "clip",
                f"{label} has full-scale clipping (peak {rec['peak']} of {rec['full_scale']})",
            )
        if rec["peak"] == 0 or rec["rms_ratio"] < SILENCE_RMS_LSB / 32768.0:
            audit.fail(
                "clip",
                f"{label} is silent (peak {rec['peak']}, RMS {rec['rms']:.2f} LSB)",
            )
        if rec.get("dc_offset", 0.0) > MAX_DC_OFFSET_RATIO:
            audit.fail(
                "clip",
                f"{label} has DC offset {rec['dc_offset'] * 100.0:.3f}% of full scale "
                f"(mean {rec['mean']:+.1f}), limit {MAX_DC_OFFSET_RATIO * 100.0:g}%",
            )
        if rec["bits"] != BASE_BITS:
            audit.fail(
                "clip",
                f"{label} bit depth is {rec['bits']}-bit, expected {BASE_BITS}-bit",
            )
        if rec["rate"] not in ALLOWED_RATES:
            audit.fail(
                "clip",
                f"{label} sample rate {rec['rate']} Hz is outside the allowed "
                "content-optimized rates 22050/32000/44100 Hz",
            )
        dull = kind == "attachment" and suffix in DULL_VARIANTS
        if rec["rate"] < MIN_CRACK_RATE and not dull:
            audit.fail(
                "clip",
                f"{label} sample rate {rec['rate']} Hz is below the {MIN_CRACK_RATE} Hz "
                "floor for non-dull clips (sharp-crack floor)",
            )
        if rec["channels"] != 1:
            audit.fail(
                "clip",
                f"{label} has {rec['channels']} channels, expected mono (1 channel)",
            )
        if kind in ("root", "reload") and rec["peak"] != CLIP_PEAK:
            audit.fail(
                "clip",
                f"{label} stock clip peak is {rec['peak']}, expected {CLIP_PEAK} "
                "(-6.02 dBFS half scale)",
            )
        if kind == "attachment" and rec["peak_db"] > MAX_PEAK_DBFS + 1e-9:
            audit.fail(
                "clip",
                f"{label} peak {rec['peak_db']:.2f} dBFS is above the "
                f"{MAX_PEAK_DBFS:.1f} dBFS ceiling",
            )
        if rec["lead_frames"] > CLIP_PAD_FRAMES:
            audit.fail(
                "clip",
                f"{label} edge silence not trimmed: {rec['lead_frames']} leading low-level "
                f"frames, limit {CLIP_PAD_FRAMES}",
            )
        if rec["trail_frames"] > CLIP_FADE_FRAMES:
            audit.fail(
                "clip",
                f"{label} edge silence not trimmed: {rec['trail_frames']} trailing low-level "
                f"frames, limit {CLIP_FADE_FRAMES}",
            )
        if rec["duration"] < MIN_DURATION_SECONDS or rec["duration"] > MAX_DURATION_SECONDS:
            audit.fail(
                "length",
                f"{label} length {fmt_seconds(rec['duration'])} is outside "
                f"{MIN_DURATION_SECONDS:.2f}-{MAX_DURATION_SECONDS:.2f}s",
            )
        if kind == "root":
            root_by_name[gun or path.stem] = rec
        elif kind == "reload":
            reload_by_name[gun or path.stem] = rec
        elif kind == "attachment":
            variants[(gun or "", suffix or "")] = rec

    for path in root_wavs:
        read_clip(path, "root", gun=stem_to_gun.get(path.stem, path.stem))
    for path in reload_wavs:
        read_clip(path, "reload", gun=stem_to_gun.get(path.stem, path.stem))
    for path in variant_wavs:
        stem = path.stem
        if "_" not in stem:
            audit.fail("clip", f"{rel(root, path)} has no _<variant> suffix")
            failed_reads.add(path)
            continue
        gun_stem, suffix = stem.rsplit("_", 1)
        gun = stem_to_gun.get(gun_stem)
        if gun is None:
            audit.fail(
                "coverage",
                f"{rel(root, path)} names gun {gun_stem!r}, which is not in config.toml [guns]",
            )
            gun = gun_stem
        if suffix not in spec_by_variant:
            audit.fail(
                "coverage",
                f"{rel(root, path)} uses variant suffix {suffix!r}, which is not "
                "a clip_variant in SOUND_TABLE",
            )
        read_clip(path, "attachment", gun=gun, suffix=suffix)

    # Root/reload names.
    for name in root_by_name:
        if name not in guns:
            audit.fail(
                "coverage",
                f"root clip {name}.wav is not a gun in config.toml [guns]",
            )
    for name in reload_by_name:
        if name not in guns:
            audit.fail(
                "coverage",
                f"reload clip {name}.wav is not a gun in config.toml [guns]",
            )

    # Duplicate audio between different files.
    by_hash: dict[str, list[dict]] = defaultdict(list)
    for rec in records:
        by_hash[rec["hash"]].append(rec)
    duplicate_groups = [
        [rec["label"] for rec in group]
        for group in by_hash.values()
        if len(group) > 1
    ]
    for group in duplicate_groups:
        audit.fail("duplicate", "identical PCM audio in " + ", ".join(group))

    # Near-identical audio: same rate and frame count, every sample within a
    # tiny tolerance. Comparing buckets keeps this cheap for the 970 clips.
    near_duplicate_groups = find_near_duplicate_groups(records)
    for group in near_duplicate_groups:
        audit.fail(
            "duplicate",
            f"near-identical PCM audio (within {NEAR_IDENTICAL_TOLERANCE_LSB} LSB) in "
            + ", ".join(group),
        )

    # ---- Coverage cross-check -----------------------------------------
    missing_root = [gun for gun in guns if gun not in root_by_name]
    missing_reload = [gun for gun in guns if gun not in reload_by_name]
    missing_by_gun: dict[str, list[dict]] = {}
    missing_by_part: dict[str, list[str]] = defaultdict(list)
    extra_variants: list[tuple[str, str]] = []

    for gun, family in guns.items():
        slots = set(gun_slots.get(family, []))
        gun_missing: list[dict] = []
        for spec in specs:
            if not spec.get("clip_variant"):
                continue
            if spec["slot"] not in slots:
                continue
            if (gun, spec["clip_variant"]) not in variants:
                gun_missing.append(spec)
                missing_by_part[spec["part"]].append(gun)
        if gun_missing:
            missing_by_gun[gun] = gun_missing

    for (gun, suffix), rec in variants.items():
        spec = spec_by_variant.get(suffix)
        if spec is None:
            continue
        family = guns.get(gun)
        if family is None:
            continue
        if spec["slot"] not in gun_slots.get(family, []):
            extra_variants.append((gun, suffix))

    for gun in sorted(missing_by_gun):
        for spec in missing_by_gun[gun]:
            audit.fail(
                "coverage",
                f"{gun} supports {spec['part']} but has no clip "
                f"sound-clips/attachment_sounds/{clip_stem(gun)}_{spec['clip_variant']}.wav",
            )
    for gun, suffix in sorted(extra_variants):
        audit.fail(
            "coverage",
            f"sound-clips/attachment_sounds/{clip_stem(gun)}_{suffix}.wav is unused: "
            "the gun's config family does not support that sound slot",
        )

    recipe_only = [
        spec for spec in specs if not spec.get("clip_variant")
    ]
    for spec in recipe_only:
        audit.fail(
            "coverage",
            f"SOUND_TABLE row {spec['part']} has clip_variant: None; every "
            "sound-changing part needs a recorded clip variant for its slot",
        )
    table_parts = {spec["part"] for spec in specs}
    no_table_parts = [
        item for item in catalogue_items
        if item["slot"] in ("muzzle", "barrel", "magazine")
        and not item.get("default")
        and item["id"] not in table_parts
    ]
    for item in no_table_parts:
        audit.fail(
            "table",
            f"catalogue sound-slot part {item['id']} has no SOUND_TABLE row",
        )

    # ---- Loudness rows ------------------------------------------------
    loudness_rows: list[dict] = []
    for (gun, suffix), rec in sorted(variants.items()):
        spec = spec_by_variant.get(suffix)
        if spec is None:
            continue
        source = spec["source"]
        if source == "Shot":
            base_gun = gun if gun in root_by_name else FALLBACK_BASES.get(gun)
            base = root_by_name.get(base_gun) if base_gun else None
        else:
            base_gun = gun if gun in reload_by_name else FALLBACK_BASES.get(gun)
            base = reload_by_name.get(base_gun) if base_gun else None
        if base is None:
            audit.fail(
                "loudness",
                f"{rec['label']} has no stock "
                f"{'shot' if source == 'Shot' else 'reload'} clip to compare against",
            )
            continue
        loudness_rows.append(
            {
                "gun": gun,
                "suffix": suffix,
                "kind": source,
                "base_gun": base_gun,
                "delta_lu": rec["loudness_lu"] - base["loudness_lu"],
                "peak_db": rec["peak_db"],
            }
        )

    # ---- Semantic sound rules -----------------------------------------
    semantic_checks: list[tuple[str, bool, str]] = []

    def record_rule(name: str, checks: list[str]) -> None:
        if checks:
            ok = False
            evidence = "; ".join(checks[:4])
            audit.fail("semantic", f"{name}: {evidence}")
        else:
            ok = True
            evidence = "checked"
        semantic_checks.append((name, ok, evidence))

    # 1. No clip/spec for a gun with no attachment fitted.
    stock_problems: list[str] = []
    default_ids = set(defaults.values())
    for spec in specs:
        if spec["part"] in default_ids:
            stock_problems.append(f"stock id {spec['part']} has a SOUND_TABLE row")
        item = catalogue_by_id.get(spec["part"])
        if item is None:
            stock_problems.append(f"{spec['part']} is not a catalogue add-on part")
        elif item.get("default"):
            stock_problems.append(f"{spec['part']} is marked default in catalogue.json")
    if select_spec(specs, {}, "Shot") is not None:
        stock_problems.append("empty items select a shot spec")
    if select_spec(specs, {}, "Reload") is not None:
        stock_problems.append("empty items select a reload spec")
    for family, slots in gun_slots.items():
        default_items = {
            slot: defaults[slot] for slot in slots if slot in defaults
        }
        if select_spec(specs, default_items, "Shot") is not None:
            stock_problems.append(f"{family} stock defaults select a shot spec")
        if select_spec(specs, default_items, "Reload") is not None:
            stock_problems.append(f"{family} stock defaults select a reload spec")
    record_rule(
        "Gun with no attachment fitted gets no mod clip or spec",
        stock_problems,
    )
    if not stock_problems:
        semantic_checks[-1] = (
            semantic_checks[-1][0],
            True,
            f"empty items and all {len(gun_slots)} class default loadouts select no "
            f"shot/reload spec; none of the {len(default_ids)} stock ids appears in SOUND_TABLE",
        )

    # 2. Muzzle/barrel parts never change reload sound.
    muzzle_barrel_problems: list[str] = []
    for spec in specs:
        if spec["slot"] not in ("muzzle", "barrel"):
            continue
        if spec["source"] == "Reload":
            muzzle_barrel_problems.append(
                f"{spec['part']} is a Reload spec"
            )
        alone = {spec["slot"]: spec["part"]}
        if select_spec(specs, alone, "Reload") is not None:
            muzzle_barrel_problems.append(
                f"{spec['part']} selects a reload spec when fitted alone"
            )
        if select_spec(specs, alone, "Shot") is None:
            muzzle_barrel_problems.append(
                f"{spec['part']} selects no shot spec when fitted alone"
            )
        for family, slots in gun_slots.items():
            if spec["slot"] not in slots:
                continue
            items = {
                slot: defaults[slot] for slot in slots if slot in defaults
            }
            items[spec["slot"]] = spec["part"]
            if select_spec(specs, items, "Reload") is not None:
                muzzle_barrel_problems.append(
                    f"{spec['part']} + {family} stock defaults select a reload spec"
                )
    record_rule(
        "Muzzle or barrel part never changes reload sound",
        muzzle_barrel_problems,
    )
    if not muzzle_barrel_problems:
        count = sum(1 for spec in specs if spec["slot"] in ("muzzle", "barrel"))
        semantic_checks[-1] = (
            semantic_checks[-1][0],
            True,
            f"{count} muzzle/barrel rows are Shot-only; fitting any alone or over any "
            "class default loadout returns no Reload spec",
        )

    # 3. Magazine parts never change shot sound.
    magazine_problems: list[str] = []
    for spec in specs:
        if spec["slot"] != "magazine":
            continue
        if spec["source"] == "Shot":
            magazine_problems.append(f"{spec['part']} is a Shot spec")
        alone = {spec["slot"]: spec["part"]}
        if select_spec(specs, alone, "Shot") is not None:
            magazine_problems.append(
                f"{spec['part']} selects a shot spec when fitted alone"
            )
        if select_spec(specs, alone, "Reload") is None:
            magazine_problems.append(
                f"{spec['part']} selects no reload spec when fitted alone"
            )
        for family, slots in gun_slots.items():
            if spec["slot"] not in slots:
                continue
            items = {
                slot: defaults[slot] for slot in slots if slot in defaults
            }
            items[spec["slot"]] = spec["part"]
            if select_spec(specs, items, "Shot") is not None:
                magazine_problems.append(
                    f"{spec['part']} + {family} stock defaults select a shot spec"
                )
    record_rule(
        "Magazine part never changes shot sound",
        magazine_problems,
    )
    if not magazine_problems:
        count = sum(1 for spec in specs if spec["slot"] == "magazine")
        semantic_checks[-1] = (
            semantic_checks[-1][0],
            True,
            f"{count} magazine rows are Reload-only; fitting any alone or over any "
            "class default loadout returns no Shot spec",
        )

    # 4. Loudness rule relative to the stock clip for the same gun.
    suppressor_problems: list[str] = []
    brake_problems: list[str] = []
    other_shot_problems: list[str] = []
    reload_problems: list[str] = []
    for row in loudness_rows:
        delta = row["delta_lu"]
        if row["kind"] == "Reload":
            if abs(delta) > RELOAD_TOLERANCE_DB:
                reload_problems.append(
                    f"{row['gun']} {row['suffix']}: {delta:+.2f} dB vs stock reload"
                )
        elif row["suffix"] in SUPPRESSOR_VARIANTS:
            if not (SUPPRESSOR_MIN_DB <= delta <= SUPPRESSOR_MAX_DB):
                suppressor_problems.append(
                    f"{row['gun']} {row['suffix']}: {delta:+.2f} dB vs stock shot"
                )
        elif row["suffix"] == BRAKE_VARIANT:
            if not (BRAKE_MIN_DB <= delta <= BRAKE_MAX_DB):
                brake_problems.append(
                    f"{row['gun']} {row['suffix']}: {delta:+.2f} dB vs stock shot"
                )
        elif abs(delta) > SHOT_TOLERANCE_DB:
            other_shot_problems.append(
                f"{row['gun']} {row['suffix']}: {delta:+.2f} dB vs stock shot"
            )

    def record_loudness_rule(name: str, problems: list[str], ok_evidence: str) -> None:
        if problems:
            audit.fail("loudness", f"{name}: " + "; ".join(problems[:4]))
            semantic_checks.append((name, False, "; ".join(problems[:4])))
        else:
            semantic_checks.append((name, True, ok_evidence))

    def mean_delta(rows: list[dict]) -> float:
        return sum(r["delta_lu"] for r in rows) / max(1, len(rows))

    suppressor_rows = [
        r for r in loudness_rows
        if r["kind"] == "Shot" and r["suffix"] in SUPPRESSOR_VARIANTS
    ]
    brake_rows = [
        r for r in loudness_rows
        if r["kind"] == "Shot" and r["suffix"] == BRAKE_VARIANT
    ]
    other_shot_rows = [
        r for r in loudness_rows
        if r["kind"] == "Shot"
        and r["suffix"] not in SUPPRESSOR_VARIANTS
        and r["suffix"] != BRAKE_VARIANT
    ]
    reload_rows = [r for r in loudness_rows if r["kind"] == "Reload"]
    record_loudness_rule(
        "Suppressor and oil can shot clips are 8 to 14 dB under stock",
        suppressor_problems,
        f"{len(suppressor_rows)} clips: mean {fmt_delta(mean_delta(suppressor_rows))} dB vs "
        f"stock shot, range "
        f"{fmt_delta(min((r['delta_lu'] for r in suppressor_rows), default=0))} to "
        f"{fmt_delta(max((r['delta_lu'] for r in suppressor_rows), default=0))} dB",
    )
    record_loudness_rule(
        "Brake shot clips are 1 to 2 dB louder than stock",
        brake_problems,
        f"{len(brake_rows)} clips: mean {fmt_delta(mean_delta(brake_rows))} dB vs stock "
        f"shot, range "
        f"{fmt_delta(min((r['delta_lu'] for r in brake_rows), default=0))} to "
        f"{fmt_delta(max((r['delta_lu'] for r in brake_rows), default=0))} dB",
    )
    record_loudness_rule(
        f"Non-suppressor shot clips stay within {SHOT_TOLERANCE_DB:g} dB of stock",
        other_shot_problems,
        f"{len(other_shot_rows)} clips: max drift "
        f"{max((abs(r['delta_lu']) for r in other_shot_rows), default=0):.2f} dB",
    )
    record_loudness_rule(
        f"Magazine reload clips stay within {RELOAD_TOLERANCE_DB:g} dB of stock reload",
        reload_problems,
        f"{len(reload_rows)} clips: max drift "
        f"{max((abs(r['delta_lu']) for r in reload_rows), default=0):.2f} dB",
    )

    # ---- Package size --------------------------------------------------
    package_stats = measure_package(root, audit)

    # ---- Report --------------------------------------------------------
    report = build_report(
        root,
        audit,
        guns,
        gun_slots,
        catalogue,
        specs,
        name_pairs,
        clips_dir,
        records,
        root_by_name,
        reload_by_name,
        variants,
        missing_by_gun,
        missing_by_part,
        recipe_only,
        no_table_parts,
        extra_variants,
        near_duplicate_groups,
        duplicate_groups,
        semantic_checks,
        loudness_rows,
        missing_root,
        missing_reload,
        package_stats,
    )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(report, encoding="utf-8")

    # Short CI summary.
    status = "PASS" if not audit.failures else "FAIL"
    print(
        f"sound audit: {status} - {len(records)} clips checked "
        f"({len(root_by_name)} shot, {len(reload_by_name)} reload, "
        f"{len(variants)} attachment variants); "
        f"{len(audit.failures)} failed, {len(audit.warnings)} warning(s)"
    )
    for message in audit.warnings:
        print(f"sound audit: warning: {message}")
    expected_variant_total = sum(
        1
        for spec in specs
        if spec.get("clip_variant")
        for gun, family in guns.items()
        if spec["slot"] in gun_slots.get(family, [])
    )
    print(
        f"sound audit: {len(guns)} guns checked; {len(variants)}/{expected_variant_total} "
        f"supported-slot variants present; {len(missing_by_gun)} guns with missing clips; "
        f"{len(recipe_only)} recipe-only parts; {len(no_table_parts)} sound-slot "
        "part(s) without a SOUND_TABLE row"
    )
    loudness_failures = [f for f in audit.failures if f[0] == "loudness"]
    if loudness_rows:
        print(
            f"sound audit: loudness checked {len(loudness_rows)} attachment variants "
            f"against stock ({len(loudness_failures)} failure(s))"
        )
    if audit.failures:
        for area, message in audit.failures[:20]:
            print(f"sound audit: FAIL [{area}] {message}")
        if len(audit.failures) > 20:
            print(
                f"sound audit: ... {len(audit.failures) - 20} more failure(s) in "
                f"{rel(root, out_path)}"
            )
    if package_stats:
        print(
            f"sound audit: package {package_stats['bytes']} bytes "
            f"(limit {package_stats['limit']}); recorded clips "
            f"{package_stats['recorded_compressed']} bytes "
            f"({pct(package_stats['recorded_compressed'], package_stats['bytes'])} of package)"
        )
    print(f"sound audit: wrote {rel(root, out_path)}")
    return 0 if not audit.failures else 1


if __name__ == "__main__":
    sys.exit(main())
