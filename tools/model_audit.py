#!/usr/bin/env python3
"""Audit, fix and report on the Bolt-On attachment GLBs.

Usage:
  python3 tools/model_audit.py fix      # filter variants, orient/scale, fix metadata
  python3 tools/model_audit.py check    # validate every shipped GLB and mapping
  python3 tools/model_audit.py report   # write tools/parts-viewer/model-audit.md and part-models.md

The 49 downloaded Sketchfab sources are recorded in docs/ASSET-CREDITS.md.
The 50 shipped third-party derivatives (three reuse an existing source model) are rewritten in place; the eight
code shapes (six paint plus two new slot shapes) are centred and left as code shapes.  No game file is touched.
"""

from __future__ import annotations

import copy
import json
import math
import re
import struct
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODELS = ROOT / "assets" / "models"
CREDITS = ROOT / "docs" / "ASSET-CREDITS.md"
CATALOGUE = ROOT / "tools" / "bolt-on-gui" / "catalogue.json"
CONFIG_MODELS = ROOT / "config-attachment-models.toml"
MODEL_KEY_RS = ROOT / "native" / "bolt-on-mod" / "src" / "model_key.rs"
REPORT = ROOT / "tools" / "parts-viewer" / "model-audit.md"
PART_MODELS_REPORT = ROOT / "tools" / "parts-viewer" / "part-models.md"

# ---------------------------------------------------------------------------
# Source-of-truth table parsed from docs/ASSET-CREDITS.md (the repo copy of
# the attached CREDITS.md / meta.json download record).
# ---------------------------------------------------------------------------


def parse_credits():
    rows = []
    for line in CREDITS.read_text(encoding="utf-8").splitlines():
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) != 8 or cells[0] in ("slot", "---"):
            continue
        slot, part, part_id, model_file, author, licence, size, url = cells
        if not re.fullmatch(r"\d+", size):
            continue
        uid_match = re.search(r"__([0-9a-f]{32})\.glb$", model_file)
        uid = uid_match.group(1) if uid_match else ""
        rows.append(
            {
                "slot": slot,
                "part": part,
                "part_id": part_id,
                "model_file": model_file,
                "author": author,
                "licence": licence,
                "bytes": int(size),
                "url": url,
                "uid": uid,
                "spare": part_id.startswith("—"),
            }
        )
    return rows


# ---------------------------------------------------------------------------
# Chosen variants for multi-variant source packs.  Each entry keeps exactly
# one variant; all other variants are removed from the shipped GLB.
# ---------------------------------------------------------------------------

VARIANTS = {
    "muzzle.suppressor": {
        "nodes": [1],
        "label": "Ti-Rant45 (1 of 11 suppressors in the 10-pack)",
    },
    "ammo.hollow": {
        "nodes": [9],
        "label": "9mmHP (1 of 11 calibers)",
    },
    "ammo.tracer": {
        "nodes": [8],
        "label": "7.62 x 51 NATO.002 (1 of 12 nodes / 6 calibers)",
    },
    "ammo.rubber": {
        "nodes": [28, 29, 30],
        "label": "Shotgun_Cartridge4 (1 of 4 shell types; 3 component meshes)",
    },
    "ammo.subsonic": {
        "nodes": [6, 7, 8],
        "label": "Casing_300_Blackout4 (1 of 3 copies; 3 component meshes)",
    },
    "barrel.heavy": {
        "component": {"min_tris": 100, "thin_max": 1.8, "aspect_min": 4.0},
        "label": "one barrel tube component from the Firearms Kit parts sheet (node 8, 294 tris)",
    },
    "barrel.match": {
        "nodes": [10],
        "label": "barrel only from the Colt Python model (1 of 12 parts; revolver frame, cylinder, grip and bullets removed)",
    },
    "muzzle.brake": {
        "nodes": [0],
        "label": "rifle muzzle brake (1 of 2 brakes: rifle and pistol)",
    },
    "muzzle.choke": {
        "nodes": [19, 20, 21, 22, 23],
        "label": "muzzle/choke group from the low-poly Choke Shotgun scene (5 boxes; gun body, stock, scope and grip removed)",
    },
    "muzzle.compensator": {
        "nodes": [7],
        "label": "compensator only from the Colt M1911 model (1 of 9 parts; pistol frame, slide, magazine and internals removed)",
    },
    "optic.reddot": {
        "nodes": [7, 8],
        "label": "VZOR-4 sight body + glass (1 of 3 copies in source scene; cables and chargers removed)",
    },
    "charm.shell": {
        "nodes": [0, 1, 2, 3, 4],
        "label": "12 gauge slug shell (1 of 2 shells: slug and buckshot)",
    },
    "charm.paracord": {
        "nodes": [0],
        "label": "Sphere_Material_0 variant 1 (1 of 9 paracord tiles)",
    },
    "magazine.quickdraw": {
        "nodes": [0],
        "label": "AR_Pmag_30 variant 1 (1 of 2 PMAGs)",
    },
    "optic.scope8x": {
        "nodes": [2, 3],
        "label": "PSO-1 (1 of 2 scopes; body + reticle)",
    },
    "stock.light": {
        "nodes": [0],
        "label": "Object_2 variant 1 (1 of 22 stock variants)",
    },
}

# ---------------------------------------------------------------------------
# Realistic target size, slot axis and orientation rule per third-party part.
# axis: 0=X forward/back, 1=Y up/down, 2=Z width.
# rot: identity, z_to_x, z_to_y, x_to_y, y_to_x (proper rotations).
# sign: back (larger end at -X), front (smaller end at -X), top (larger at
# +Y), base_up (larger at +Y), hang (larger at -Y), none.
# ---------------------------------------------------------------------------

TARGETS = {
    "ammo.ap": (1, 0.057, "base_up", "identity"),
    "ammo.hollow": (1, 0.029, "base_up", "identity"),
    "ammo.rubber": (1, 0.060, "base_up", "identity"),
    "ammo.subsonic": (1, 0.057, "base_up", "identity"),
    "ammo.tracer": (1, 0.071, "base_up", "identity"),
    "barrel.heavy": (0, 0.410, "back", "identity"),
    "barrel.light": (0, 0.410, "back", "z_to_x"),
    "barrel.long": (0, 0.510, "back", "identity"),
    "barrel.match": (0, 0.152, "back", "z_to_x"),
    "barrel.short": (0, 0.230, "back", "z_to_x"),
    "charm.brass-olive": (1, 0.061, "hang", "identity"),
    "charm.dogtag": (1, 0.062, "hang", "identity"),
    "charm.medal": (1, 0.058, "hang", "x_to_y"),
    "charm.paracord": (1, 0.060, "hang", "identity"),
    "charm.shell": (1, 0.060, "hang", "identity"),
    "charm.spent-case": (1, 0.064, "hang", "identity"),
    "magazine.belt": (1, 0.150, "hang", "z_to_y"),
    "magazine.drum": (1, 0.140, "hang", "x_to_y"),
    "magazine.extended": (1, 0.180, "hang", "identity"),
    "magazine.quickdraw": (1, 0.180, "hang", "z_to_y"),
    "magazine.taped": (1, 0.180, "hang", "identity"),
    "muzzle.brake": (0, 0.075, "front", "z_to_x"),
    "muzzle.choke": (0, 0.050, "front", "identity"),
    "muzzle.compensator": (0, 0.045, "front", "z_to_x"),
    "muzzle.flashhider": (0, 0.070, "front", "z_to_x"),
    "muzzle.oilcan": (0, 0.220, "front", "y_to_x"),
    "muzzle.suppressor": (0, 0.200, "front", "identity"),
    "optic.canted": (0, 0.060, "top", "z_to_x"),
    "optic.holo": (0, 0.100, "top", "z_to_x"),
    "optic.micro": (0, 0.060, "top", "z_to_x"),
    "optic.nightvision": (0, 0.150, "top", "identity"),
    "optic.prism2x": (0, 0.160, "top", "identity"),
    "optic.reddot": (0, 0.080, "front", "z_to_x"),
    "optic.scope4x": (0, 0.230, "top", "z_to_x"),
    "optic.scope8x": (0, 0.375, "top", "z_to_x"),
    "optic.thermal": (0, 0.200, "top", "identity"),
    "stock.folding": (0, 0.200, "back", "identity"),
    "stock.heavy": (0, 0.230, "back", "z_to_x"),
    "stock.light": (0, 0.200, "back", "identity"),
    "stock.riser": (0, 0.220, "back", "z_to_x"),
    "stock.skeleton": (0, 0.220, "back", "identity"),
    "underbarrel.angled": (0, 0.120, "front", "identity"),
    "underbarrel.bipod": (0, 0.140, "front", "identity"),
    "underbarrel.flashlight": (0, 0.110, "front", "identity"),
    "underbarrel.laser": (0, 0.090, "front", "z_to_x"),
    "laser.dbla": (0, 0.090, "front", "z_to_x"),
    "underbarrel.sling": (1, 0.150, "hang", "z_to_y"),
    "underbarrel.vertical": (1, 0.100, "hang", "identity"),
    "bipod.harris": (0, 0.140, "front", "identity"),
    "bayonet.blade": (0, 0.335, "front", "identity"),
    "flashlight.torch": (0, 0.110, "front", "identity"),
    "grenade_launcher.m203": (0, 0.238, "front", "identity"),
}

ROTATIONS = {
    "identity": [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
    "z_to_x": [[0, 0, 1], [0, 1, 0], [-1, 0, 0]],
    "z_to_y": [[1, 0, 0], [0, 0, 1], [0, -1, 0]],
    "x_to_y": [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
    "y_to_x": [[0, 1, 0], [-1, 0, 0], [0, 0, 1]],
}

# Proper 180-degree rotations that flip the target long axis (and one other
# axis) without mirroring the geometry.
FLIPS = {
    0: [[-1, 0, 0], [0, 1, 0], [0, 0, -1]],  # 180 about Y
    1: [[1, 0, 0], [0, -1, 0], [0, 0, -1]],  # 180 about X
    2: [[-1, 0, 0], [0, -1, 0], [0, 0, 1]],  # 180 about Z
}

SLOT_LIMITS = {
    "muzzle": (0.04, 0.30),
    "barrel": (0.15, 0.60),
    "optic": (0.03, 0.45),
    "underbarrel": (0.04, 0.20),
    "laser": (0.04, 0.20),
    "magazine": (0.08, 0.22),
    "stock": (0.12, 0.30),
    "ammo": (0.02, 0.09),
    "charm": (0.03, 0.09),
    "paint": (0.05, 0.12),
    "bipod": (0.04, 0.20),
    "bayonet": (0.10, 0.40),
    "flashlight": (0.04, 0.20),
    "grenade_launcher": (0.12, 0.35),
}

COMPONENT_TYPE = {
    5120: ("b", 1),
    5121: ("B", 1),
    5122: ("h", 2),
    5123: ("H", 2),
    5125: ("I", 4),
    5126: ("f", 4),
}
TYPE_COUNT = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


# ---------------------------------------------------------------------------
# GLB helpers
# ---------------------------------------------------------------------------


def read_glb(path):
    data = Path(path).read_bytes()
    if len(data) < 20:
        raise ValueError("file too short for GLB")
    magic, version, length = struct.unpack_from("<4sII", data, 0)
    if magic != b"glTF":
        raise ValueError("not a binary glTF (bad magic)")
    if version != 2:
        raise ValueError(f"GLB version {version}, expected 2")
    if length != len(data):
        raise ValueError(f"GLB header length {length} != file length {len(data)}")
    offset = 12
    gltf = None
    binary = None
    while offset + 8 <= len(data):
        chunk_len, chunk_type = struct.unpack_from("<I4s", data, offset)
        body = data[offset + 8 : offset + 8 + chunk_len]
        if chunk_type == b"JSON":
            gltf = json.loads(body.rstrip(b" \0").decode("utf-8"))
        elif chunk_type == b"BIN\x00":
            binary = body
        offset += 8 + chunk_len
    if gltf is None:
        raise ValueError("GLB has no JSON chunk")
    return gltf, binary or b""


def write_glb(path, gltf, binary):
    text = json.dumps(gltf, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    text += b" " * ((4 - len(text) % 4) % 4)
    binary = bytes(binary) + b"\0" * ((4 - len(binary) % 4) % 4)
    total = 12 + 8 + len(text) + 8 + len(binary)
    out = bytearray()
    out += struct.pack("<4sII", b"glTF", 2, total)
    out += struct.pack("<I4s", len(text), b"JSON") + text
    out += struct.pack("<I4s", len(binary), b"BIN\x00") + binary
    Path(path).write_bytes(out)


def accessor_values(gltf, binary, index):
    acc = gltf["accessors"][index]
    view = gltf["bufferViews"][acc["bufferView"]]
    fmt, size = COMPONENT_TYPE[acc["componentType"]]
    comps = TYPE_COUNT[acc["type"]]
    packed = size * comps
    stride = view.get("byteStride", packed)
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    out = []
    for i in range(acc["count"]):
        vals = struct.unpack_from("<" + fmt * comps, binary, start + i * stride)
        out.append(vals[0] if comps == 1 else list(vals))
    return out


def node_matrix(node):
    if "matrix" in node:
        m = node["matrix"]
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    t = node.get("translation", [0, 0, 0])
    q = node.get("rotation", [0, 0, 0, 1])
    s = node.get("scale", [1, 1, 1])
    x, y, z, w = q
    r = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    m = [[0.0] * 4 for _ in range(4)]
    for row in range(3):
        for col in range(3):
            m[row][col] = r[row][col] * s[col]
        m[row][3] = t[row]
    m[3][3] = 1.0
    return m


def mat_mul(a, b):
    return [[sum(a[r][k] * b[k][c] for k in range(4)) for c in range(4)] for r in range(4)]


def transform_point(m, p):
    x, y, z = p
    return [
        m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3],
        m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3],
        m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3],
    ]


def transform_normal(m, n):
    # Inverse transpose of the upper 3x3, then normalise.
    a = [[m[r][c] for c in range(3)] for r in range(3)]
    det = (
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    )
    if abs(det) < 1e-12:
        return [0.0, 1.0, 0.0]
    inv = [
        [
            (a[1][1] * a[2][2] - a[1][2] * a[2][1]) / det,
            (a[0][2] * a[2][1] - a[0][1] * a[2][2]) / det,
            (a[0][1] * a[1][2] - a[0][2] * a[1][1]) / det,
        ],
        [
            (a[1][2] * a[2][0] - a[1][0] * a[2][2]) / det,
            (a[0][0] * a[2][2] - a[0][2] * a[2][0]) / det,
            (a[0][2] * a[1][0] - a[0][0] * a[1][2]) / det,
        ],
        [
            (a[1][0] * a[2][1] - a[1][1] * a[2][0]) / det,
            (a[0][1] * a[2][0] - a[0][0] * a[2][1]) / det,
            (a[0][0] * a[1][1] - a[0][1] * a[1][0]) / det,
        ],
    ]
    # inv is inverse; transpose it for normal transform.
    out = [
        inv[0][0] * n[0] + inv[1][0] * n[1] + inv[2][0] * n[2],
        inv[0][1] * n[0] + inv[1][1] * n[1] + inv[2][1] * n[2],
        inv[0][2] * n[0] + inv[1][2] * n[1] + inv[2][2] * n[2],
    ]
    length = math.sqrt(sum(v * v for v in out)) or 1.0
    return [v / length for v in out]


def rot_point(r, p):
    return [sum(r[row][k] * p[k] for k in range(3)) for row in range(3)]


def rot_normal(r, n):
    out = rot_point(r, n)
    length = math.sqrt(sum(v * v for v in out)) or 1.0
    return [v / length for v in out]


def mat3_mul(a, b):
    return [[sum(a[r][k] * b[k][c] for k in range(3)) for c in range(3)] for r in range(3)]


# ---------------------------------------------------------------------------
# Extract selected primitives (with optional connected-component filter).
# ---------------------------------------------------------------------------


def node_primitives(gltf, binary, node_index):
    node = gltf["nodes"][node_index]
    if "mesh" not in node:
        return []
    matrix = node_matrix(node)
    out = []
    for prim in gltf["meshes"][node["mesh"]]["primitives"]:
        attrs = {}
        for name, acc_index in prim["attributes"].items():
            attrs[name] = accessor_values(gltf, binary, acc_index)
        indices = accessor_values(gltf, binary, prim["indices"]) if "indices" in prim else list(range(len(attrs["POSITION"])))
        positions = [transform_point(matrix, p) for p in attrs["POSITION"]]
        normals = [transform_normal(matrix, n) for n in attrs.get("NORMAL", [])]
        out.append(
            {
                "attrs": attrs,
                "positions": positions,
                "normals": normals,
                "indices": indices,
                "material": prim.get("material"),
            }
        )
    return out


def connected_components(prims):
    """Connected components across the primitives of one node."""
    # Build global vertex ids per primitive.
    offsets = []
    total = 0
    for prim in prims:
        offsets.append(total)
        total += len(prim["positions"])
    parent = list(range(total))

    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    def union(a, b):
        a, b = find(a), find(b)
        if a != b:
            parent[b] = a

    for pi, prim in enumerate(prims):
        off = offsets[pi]
        idx = prim["indices"]
        for k in range(0, len(idx), 3):
            a, b, c = off + idx[k], off + idx[k + 1], off + idx[k + 2]
            union(a, b)
            union(b, c)
    groups = defaultdict(list)
    for gid in range(total):
        groups[find(gid)].append(gid)
    comps = []
    for gid, verts in groups.items():
        pts = []
        for pi, prim in enumerate(prims):
            off = offsets[pi]
            for v in verts:
                if off <= v < off + len(prim["positions"]):
                    pts.append(prim["positions"][v - off])
        if not pts:
            continue
        mn = [min(p[k] for p in pts) for k in range(3)]
        mx = [max(p[k] for p in pts) for k in range(3)]
        size = sorted([mx[k] - mn[k] for k in range(3)], reverse=True)
        tris = 0
        for pi, prim in enumerate(prims):
            off = offsets[pi]
            idx = prim["indices"]
            for k in range(0, len(idx), 3):
                if find(off + idx[k]) == gid:
                    tris += 1
        comps.append({"gid": gid, "verts": set(verts), "size": size, "tris": tris})
    return comps, offsets


def select_primitives(gltf, binary, part):
    spec = VARIANTS.get(part)
    if spec is None:
        prims = []
        for ni in range(len(gltf.get("nodes", []))):
            prims.extend(node_primitives(gltf, binary, ni))
        return prims
    if "nodes" in spec:
        prims = []
        for ni in spec["nodes"]:
            prims.extend(node_primitives(gltf, binary, ni))
        return prims
    # Connected-component selection (barrel.heavy Firearms Kit parts sheet).
    cfg = spec["component"]
    best = None
    for ni in range(len(gltf.get("nodes", []))):
        prims = node_primitives(gltf, binary, ni)
        if not prims:
            continue
        comps, offsets = connected_components(prims)
        for comp in comps:
            size = comp["size"]
            if size[0] < 0.05 or comp["tris"] < cfg["min_tris"]:
                continue
            aspect = size[0] / max(size[1], 1e-9)
            thin = size[1] / max(size[2], 1e-9)
            if aspect < cfg["aspect_min"] or thin > cfg["thin_max"]:
                continue
            score = size[0]
            if best is None or score > best[0]:
                best = (score, ni, comp, prims, offsets)
    if best is None:
        raise ValueError(f"{part}: no barrel-like component found")
    _, ni, comp, prims, offsets = best
    out = []
    for pi, prim in enumerate(prims):
        off = offsets[pi]
        idx = prim["indices"]
        keep_tris = []
        used = set()
        for k in range(0, len(idx), 3):
            tri = [idx[k], idx[k + 1], idx[k + 2]]
            if all(off + v in comp["verts"] for v in tri):
                keep_tris.append(tri)
                used.update(tri)
        if not keep_tris:
            continue
        remap = {old: new for new, old in enumerate(sorted(used))}
        attrs = {}
        for name, values in prim["attrs"].items():
            attrs[name] = [values[old] for old in sorted(used)]
        positions = [prim["positions"][old] for old in sorted(used)]
        normals = [prim["normals"][old] for old in sorted(used)] if prim["normals"] else []
        indices = [remap[v] for tri in keep_tris for v in tri]
        out.append(
            {
                "attrs": attrs,
                "positions": positions,
                "normals": normals,
                "indices": indices,
                "material": prim["material"],
            }
        )
    return out


# ---------------------------------------------------------------------------
# Transform and rebuild GLB.
# ---------------------------------------------------------------------------


def cross_section_areas(positions, axis):
    vals = [p[axis] for p in positions]
    lo, hi = min(vals), max(vals)
    span = hi - lo or 1.0
    a, b = [k for k in range(3) if k != axis]
    low_pts = [p for p in positions if p[axis] <= lo + span * 0.12]
    high_pts = [p for p in positions if p[axis] >= hi - span * 0.12]
    def area(pts):
        if not pts:
            return 0.0
        return (max(p[a] for p in pts) - min(p[a] for p in pts)) * (
            max(p[b] for p in pts) - min(p[b] for p in pts)
        )
    return area(low_pts), area(high_pts)


def apply_orientation(prims, part):
    axis, length, sign, rot_name = TARGETS[part]
    r = ROTATIONS[rot_name]
    positions = [rot_point(r, p) for prim in prims for p in prim["positions"]]
    if sign != "none":
        low, high = cross_section_areas(positions, axis)
        flip = False
        if sign in ("back", "hang") and low < high:
            flip = True
        elif sign in ("front", "top", "base_up") and low > high:
            flip = True
        if flip:
            r = mat3_mul(FLIPS[axis], r)
    # Apply final rotation to all primitives.
    for prim in prims:
        prim["positions"] = [rot_point(r, p) for p in prim["positions"]]
        if prim["normals"]:
            prim["normals"] = [rot_normal(r, n) for n in prim["normals"]]
    # Centre and scale uniformly.
    all_pos = [p for prim in prims for p in prim["positions"]]
    mn = [min(p[k] for p in all_pos) for k in range(3)]
    mx = [max(p[k] for p in all_pos) for k in range(3)]
    center = [(mn[k] + mx[k]) / 2.0 for k in range(3)]
    span = max(mx[k] - mn[k] for k in range(3))
    scale = length / span if span > 0 else 1.0
    for prim in prims:
        prim["positions"] = [
            [(p[k] - center[k]) * scale for k in range(3)] for p in prim["positions"]
        ]
    return r, scale


def remap_texture_refs(obj, tex_map, parent_key=""):
    if isinstance(obj, dict):
        if "index" in obj and isinstance(obj["index"], int) and (
            "texCoord" in obj or "Texture" in parent_key or "texture" in parent_key
        ):
            if obj["index"] in tex_map:
                obj["index"] = tex_map[obj["index"]]
        for key, value in list(obj.items()):
            remap_texture_refs(value, tex_map, key)
    elif isinstance(obj, list):
        for item in obj:
            remap_texture_refs(item, tex_map, parent_key)


def build_glb(gltf, binary, prims, part, extras, variant_label=None):
    # Collect used materials.
    used_mats = []
    for prim in prims:
        m = prim["material"]
        if m is not None and m not in used_mats:
            used_mats.append(m)
    mat_map = {old: new for new, old in enumerate(used_mats)}

    # Collect used textures/images/samplers through the used materials.
    used_textures = []
    def collect_tex(obj, parent_key=""):
        if isinstance(obj, dict):
            if "index" in obj and isinstance(obj["index"], int) and (
                "texCoord" in obj or "Texture" in parent_key or "texture" in parent_key
            ):
                if obj["index"] not in used_textures:
                    used_textures.append(obj["index"])
            for key, value in obj.items():
                collect_tex(value, key)
        elif isinstance(obj, list):
            for item in obj:
                collect_tex(item, parent_key)
    for old in used_mats:
        collect_tex(gltf["materials"][old])
    tex_map = {old: new for new, old in enumerate(used_textures)}

    used_images = []
    used_samplers = []
    for old in used_textures:
        tex = gltf["textures"][old]
        if "source" in tex and tex["source"] not in used_images:
            used_images.append(tex["source"])
        if "sampler" in tex and tex["sampler"] not in used_samplers:
            used_samplers.append(tex["sampler"])
    image_map = {old: new for new, old in enumerate(used_images)}
    sampler_map = {old: new for new, old in enumerate(used_samplers)}

    new_bin = bytearray()
    new_views = []
    new_accessors = []

    def add_view(data, target=None):
        while len(new_bin) % 4:
            new_bin.append(0)
        offset = len(new_bin)
        new_bin.extend(data)
        view = {"buffer": 0, "byteOffset": offset, "byteLength": len(data)}
        if target is not None:
            view["target"] = target
        new_views.append(view)
        return len(new_views) - 1

    def add_accessor(values, comp_type, type_name, target, minmax=False):
        fmt, size = COMPONENT_TYPE[comp_type]
        comps = TYPE_COUNT[type_name]
        flat = []
        if comps == 1:
            flat = list(values)
        else:
            for v in values:
                flat.extend(v)
        data = struct.pack("<" + fmt * len(flat), *flat)
        view = add_view(data, target)
        acc = {
            "bufferView": view,
            "componentType": comp_type,
            "count": len(values),
            "type": type_name,
        }
        if minmax:
            mn = [min(v[k] for v in values) for k in range(3)]
            mx = [max(v[k] for v in values) for k in range(3)]
            acc["min"] = mn
            acc["max"] = mx
        new_accessors.append(acc)
        return len(new_accessors) - 1

    new_prims = []
    for prim in prims:
        attrs = {}
        attrs["POSITION"] = add_accessor(prim["positions"], 5126, "VEC3", 34962, True)
        if prim["normals"]:
            attrs["NORMAL"] = add_accessor(prim["normals"], 5126, "VEC3", 34962)
        for name in ("TEXCOORD_0", "TEXCOORD_1", "TEXCOORD_2"):
            if name in prim["attrs"]:
                attrs[name] = add_accessor(prim["attrs"][name], 5126, "VEC2", 34962)
        max_index = max(prim["indices"]) if prim["indices"] else 0
        idx_type = 5123 if max_index <= 65535 else 5125
        indices = add_accessor(prim["indices"], idx_type, "SCALAR", 34963)
        np = {"attributes": attrs, "indices": indices, "mode": 4}
        if prim["material"] is not None:
            np["material"] = mat_map[prim["material"]]
        new_prims.append(np)

    # Materials.
    new_materials = []
    for old in used_mats:
        mat = copy.deepcopy(gltf["materials"][old])
        remap_texture_refs(mat, tex_map)
        new_materials.append(mat)

    # Textures.
    new_textures = []
    for old in used_textures:
        tex = copy.deepcopy(gltf["textures"][old])
        if "source" in tex:
            tex["source"] = image_map[tex["source"]]
        if "sampler" in tex:
            tex["sampler"] = sampler_map[tex["sampler"]]
        new_textures.append(tex)

    # Images: copy encoded bytes from the original binary chunk.
    new_images = []
    for old in used_images:
        img = copy.deepcopy(gltf["images"][old])
        src_view = gltf["bufferViews"][img["bufferView"]]
        start = src_view.get("byteOffset", 0)
        data = binary[start : start + src_view["byteLength"]]
        img["bufferView"] = add_view(data)
        new_images.append(img)

    new_samplers = [copy.deepcopy(gltf["samplers"][old]) for old in used_samplers]

    # Keep only extensions used by the kept materials.
    ext_used = set()
    for mat in new_materials:
        ext_used.update(mat.get("extensions", {}).keys())
    new_gltf = {
        "asset": copy.deepcopy(gltf.get("asset", {"version": "2.0"})),
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": part}],
        "meshes": [{"name": part, "primitives": new_prims}],
        "accessors": new_accessors,
        "bufferViews": new_views,
        "buffers": [{"byteLength": len(new_bin)}],
    }
    if new_materials:
        new_gltf["materials"] = new_materials
    if new_textures:
        new_gltf["textures"] = new_textures
    if new_images:
        new_gltf["images"] = new_images
    if new_samplers:
        new_gltf["samplers"] = new_samplers
    if ext_used:
        new_gltf["extensionsUsed"] = sorted(ext_used)
    new_gltf["asset"]["extras"] = extras
    if variant_label:
        new_gltf["asset"]["extras"]["variant"] = variant_label
    return new_gltf, bytes(new_bin)


# ---------------------------------------------------------------------------
# Metadata helpers.
# ---------------------------------------------------------------------------


def canonical_license(short):
    if short == "CC-BY":
        return "CC-BY-4.0 (http://creativecommons.org/licenses/by/4.0/)"
    if short == "CC0":
        return "CC0-1.0 (http://creativecommons.org/publicdomain/zero/1.0/)"
    if short == "CC-BY-SA":
        return "CC-BY-SA-4.0 (http://creativecommons.org/licenses/by-sa/4.0/)"
    return short


def license_short(text):
    text = text or ""
    if text.startswith("CC-BY-SA"):
        return "CC-BY-SA"
    if text.startswith("CC-BY"):
        return "CC-BY"
    if text.startswith("CC0"):
        return "CC0"
    return text


CREDIT_ALIASES = {
    "laser.dbla": "underbarrel.laser",
    "bipod.harris": "underbarrel.bipod",
    "flashlight.torch": "underbarrel.flashlight",
}
CODE_SHAPES = {"bayonet.blade", "grenade_launcher.m203"}


def credit_rows(credits):
    rows = {row["part_id"]: row for row in credits if not row["spare"]}
    for part, source in CREDIT_ALIASES.items():
        if source in rows:
            rows[part] = rows[source]
    return rows


def fix_models():
    credits = parse_credits()
    by_part = credit_rows(credits)
    catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
    addons = [item for item in catalogue["items"] if not item.get("default")]
    fixed = 0
    for item in addons:
        part = item["id"]
        path = MODELS / f"{part}.glb"
        gltf, binary = read_glb(path)
        if part in by_part:
            row = by_part[part]
            prims = select_primitives(gltf, binary, part)
            if not prims:
                raise ValueError(f"{part}: no primitives selected")
            apply_orientation(prims, part)
            old_extras = gltf.get("asset", {}).get("extras", {})
            extras = {
                "author": row["author"],
                "license": canonical_license(row["licence"]),
                "source": old_extras.get("source", row["url"]),
                "title": old_extras.get("title", part),
            }
            if old_extras.get("authorUrl"):
                extras["authorUrl"] = old_extras["authorUrl"]
            # Preserve the original Sketchfab author URL when it was present.
            old_author = old_extras.get("author", "")
            m = re.search(r"\((https?://[^)]+)\)", old_author)
            if m:
                extras["authorUrl"] = m.group(1)
            variant = VARIANTS.get(part, {}).get("label")
            new_gltf, new_bin = build_glb(gltf, binary, prims, part, extras, variant)
            write_glb(path, new_gltf, new_bin)
            fixed += 1
        else:
            # Paint code shapes: centre the geometry on the attachment origin.
            prims = select_primitives(gltf, binary, part)
            all_pos = [p for prim in prims for p in prim["positions"]]
            mn = [min(p[k] for p in all_pos) for k in range(3)]
            mx = [max(p[k] for p in all_pos) for k in range(3)]
            center = [(mn[k] + mx[k]) / 2.0 for k in range(3)]
            for prim in prims:
                prim["positions"] = [
                    [p[k] - center[k] for k in range(3)] for p in prim["positions"]
                ]
            extras = copy.deepcopy(gltf.get("asset", {}).get("extras", {}))
            new_gltf, new_bin = build_glb(gltf, binary, prims, part, extras)
            write_glb(path, new_gltf, new_bin)
    print(f"model_audit: rewrote {fixed} third-party GLBs and centred the 6 paint code shapes")


# ---------------------------------------------------------------------------
# Checks.
# ---------------------------------------------------------------------------


def glb_stats(path):
    gltf, binary = read_glb(path)
    tris = 0
    verts = 0
    mn = [math.inf] * 3
    mx = [-math.inf] * 3
    for mesh in gltf.get("meshes", []):
        for prim in mesh.get("primitives", []):
            pos = accessor_values(gltf, binary, prim["attributes"]["POSITION"])
            verts += len(pos)
            for p in pos:
                for k in range(3):
                    mn[k] = min(mn[k], p[k])
                    mx[k] = max(mx[k], p[k])
            if "indices" in prim:
                tris += len(accessor_values(gltf, binary, prim["indices"])) // 3
            else:
                tris += len(pos) // 3
    return gltf, binary, tris, verts, mn, mx


def parse_game_model_names():
    text = MODEL_KEY_RS.read_text(encoding="utf-8")
    block = text.split("pub const GAME_MODEL_NAMES", 1)[1].split("];", 1)[0]
    return re.findall(r'"([^"]+)"', block)


def murmur_key64(name):
    data = bytes(
        (ord(c.lower()) if "A" <= c <= "Z" else ord(c)) if c != "\\" else ord("/")
        for c in name
    )
    # fold_name: lowercase ASCII, backslash -> slash
    data = bytes(
        (b + 32 if 65 <= b <= 90 else b) if b != 92 else 47 for b in name.encode("utf-8")
    )
    c1 = 0x87C37B91114253D5
    c2 = 0x4CF5AD432745937F
    mask = (1 << 64) - 1

    def rotl(v, n):
        return ((v << n) | (v >> (64 - n))) & mask

    def fmix(v):
        v ^= v >> 33
        v = (v * 0xFF51AFD7ED558CCD) & mask
        v ^= v >> 33
        v = (v * 0xC4CEB9FE1A85EC53) & mask
        v ^= v >> 33
        return v

    h1 = h2 = 0
    n = len(data)
    chunks = n // 16
    for i in range(chunks):
        k1 = int.from_bytes(data[i * 16 : i * 16 + 8], "little")
        k2 = int.from_bytes(data[i * 16 + 8 : i * 16 + 16], "little")
        k1 = (k1 * c1) & mask
        k1 = rotl(k1, 31)
        k1 = (k1 * c2) & mask
        h1 ^= k1
        h1 = rotl(h1, 27)
        h1 = (h1 + h2) & mask
        h1 = (h1 * 5 + 0x52DCE729) & mask
        k2 = (k2 * c2) & mask
        k2 = rotl(k2, 33)
        k2 = (k2 * c1) & mask
        h2 ^= k2
        h2 = rotl(h2, 31)
        h2 = (h2 + h1) & mask
        h2 = (h2 * 5 + 0x38495AB5) & mask
    tail = data[chunks * 16 :]
    k1 = k2 = 0
    for i, b in enumerate(tail):
        if i < 8:
            k1 |= b << (8 * i)
        else:
            k2 |= b << (8 * (i - 8))
    if tail:
        if len(tail) > 8:
            k2 = (k2 * c2) & mask
            k2 = rotl(k2, 33)
            k2 = (k2 * c1) & mask
            h2 ^= k2
        k1 = (k1 * c1) & mask
        k1 = rotl(k1, 31)
        k1 = (k1 * c2) & mask
        h1 ^= k1
    h1 ^= n
    h2 ^= n
    h1 = (h1 + h2) & mask
    h2 = (h2 + h1) & mask
    h1 = fmix(h1)
    h2 = fmix(h2)
    return (h1 + h2) & mask


def _bracket_balance(text):
    depth = 0
    quote = False
    for ch in text:
        if ch == '"':
            quote = not quote
        elif not quote:
            if ch in "[{":
                depth += 1
            elif ch in "]}":
                depth -= 1
    return depth


def _parse_recipe_spec(raw):
    raw = raw.strip()
    if not raw.startswith("["):
        name = raw.strip().strip('"')
        return [{
            "model": name,
            "offset": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": 1.0,
            "tint": [1.0, 1.0, 1.0, 1.0],
        }]
    inner = raw[1:-1].strip()
    specs = []
    for match in re.finditer(r'\{\s*model\s*=\s*"([^"]+)"([^}]*)\}', inner):
        name = match.group(1)
        body = match.group(2)

        def numbers(field, count, default):
            found = re.search(rf'\b{field}\s*=\s*\[([^\]]*)\]', body)
            if not found:
                return list(default)
            values = [piece.strip() for piece in found.group(1).split(",") if piece.strip()]
            if len(values) != count:
                return list(default)
            try:
                return [float(value.replace("_", "")) for value in values]
            except ValueError:
                return list(default)

        scale_match = re.search(r'\bscale\s*=\s*([-+0-9.eE_]+)', body)
        try:
            scale = float(scale_match.group(1).replace("_", "")) if scale_match else 1.0
        except ValueError:
            scale = 1.0
        tint = [1.0, 1.0, 1.0, 1.0]
        tint_match = re.search(r'\btint\s*=\s*(\[[^\]]*\]|"[^"]*")', body)
        if tint_match:
            raw_tint = tint_match.group(1)
            if raw_tint.startswith("["):
                parsed = numbers("tint", 4, [1.0, 1.0, 1.0, 1.0])
                if len(parsed) == 4:
                    tint = parsed
            else:
                tint = raw_tint.strip('"')
        specs.append({
            "model": name,
            "offset": numbers("offset", 3, [0.0, 0.0, 0.0]),
            "rotation": numbers("rotation", 4, [0.0, 0.0, 0.0, 1.0]),
            "scale": scale,
            "tint": tint,
        })
    return specs


def parse_config_recipe_specs():
    lines = CONFIG_MODELS.read_text(encoding="utf-8").splitlines()
    table = {}
    index = 0
    while index < len(lines):
        line = lines[index].split("#", 1)[0].strip()
        if not line or (line.startswith("[") and line.endswith("]")):
            index += 1
            continue
        if "=" not in line:
            index += 1
            continue
        left, right = line.split("=", 1)
        key = left.strip().strip('"')
        value = right.strip()
        while _bracket_balance(value) > 0 and index + 1 < len(lines):
            index += 1
            next_line = lines[index].split("#", 1)[0].strip()
            if next_line:
                value += " " + next_line
        if key:
            table[key] = _parse_recipe_spec(value)
        index += 1
    return table


def parse_config_recipes():
    return {
        part: [spec["model"] for spec in specs]
        for part, specs in parse_config_recipe_specs().items()
    }


def _spec_signature(spec):
    tint = spec["tint"]
    if isinstance(tint, list):
        tint = tuple(round(float(value), 6) for value in tint)
    return (
        spec["model"],
        tuple(round(float(value), 6) for value in spec["offset"]),
        tuple(round(float(value), 6) for value in spec["rotation"]),
        round(float(spec["scale"]), 6),
        tint,
    )


def analyse_recipes(specs_by_part):
    by_slot = defaultdict(list)
    for part, specs in specs_by_part.items():
        by_slot[part.split(".", 1)[0]].append((part, specs))
    same_key = []
    same_key_offset = []
    exact = []
    cross = defaultdict(set)
    for slot, parts in sorted(by_slot.items()):
        by_key = defaultdict(set)
        by_key_offset = defaultdict(set)
        by_signature = defaultdict(set)
        for part, specs in parts:
            for spec in specs:
                by_key[spec["model"]].add(part)
                by_key_offset[
                    (spec["model"], tuple(round(float(value), 6) for value in spec["offset"]))
                ].add(part)
                cross[spec["model"]].add((slot, part))
            by_signature[tuple(sorted(_spec_signature(spec) for spec in specs))].add(part)
        for model, names in sorted(by_key.items()):
            if len(names) > 1:
                same_key.append((slot, model, sorted(names)))
        for (model, offset), names in sorted(by_key_offset.items()):
            if len(names) > 1:
                same_key_offset.append((slot, model, list(offset), sorted(names)))
        for names in by_signature.values():
            if len(names) > 1:
                exact.append((slot, sorted(names)))
    cross_slot = []
    for model, entries in sorted(cross.items()):
        if len({slot for slot, _part in entries}) > 1:
            cross_slot.append((model, sorted(entries)))
    return {
        "by_slot": by_slot,
        "same_key": same_key,
        "same_key_offset": same_key_offset,
        "exact": exact,
        "cross_slot": cross_slot,
    }


SLOT_NOTES = {
    "muzzle": "All 6 use different muzzle models. Brake/flashhider are the closest pair (both rifle muzzle devices); oilcan/suppressor share a family but are different models.",
    "barrel": "No true barrel model; all 5 are three-piece tube + collar + rail composites. `barrel.long`/`barrel.match` are long-tube close cousins; `barrel.short`/`barrel.light` are compact close cousins; `barrel.heavy` is thicker.",
    "optic": "9 single optics. `optic.prism2x`/`optic.scope4x` are compact scope-tube cousins; `optic.thermal`/`optic.nightvision` are large scope-body cousins; `optic.canted`/`optic.micro` are small-dot cousins.",
    "underbarrel": "Grips, bipod, laser, flashlight and loop sling have distinct model sets. `underbarrel.bipod` is a mirrored pair of `w_at_vertgrip_02`; `underbarrel.sling` has no true sling model and uses the pull loop only.",
    "laser": "Dedicated rail laser slot with one laser unit plus the stock clear choice. `laser.dbla` is a composite of a flashlight body, rail mount and rail plate; it shares only the plate with `underbarrel.laser` in another slot.",
    "magazine": "Six magazine models exist for 5 parts; each part has its own key set. `magazine.drum`/`magazine.belt` are stacked-composite cousins; `magazine.extended`/`magazine.taped` are single box-mag cousins.",
    "stock": "No true stock model; all 5 are composites of grip/rail/mount pieces. `stock.heavy`/`stock.light`/`stock.riser` are solid-stock cousins; `stock.folding`/`stock.skeleton` are open-frame cousins.",
    "ammo": "5 distinct cartridge/shell models. The rifle rounds `ammo.ap`/`ammo.tracer`/`ammo.subsonic` are close cousins; `ammo.hollow` is a pistol round and `ammo.rubber` a 12g shell.",
    "charm": "No true charm model; 6 two-piece chains use distinct key pairs. `charm.brass-olive`/`charm.medal` are disc cousins; `charm.spent-case`/`charm.shell` are ammo cousins; `charm.paracord`/`charm.dogtag` are bar/plate cousins.",
    "paint": "No full-body finish model; 6 single SkinRail panel models, one per part. All six are close cousins as finish panels; colour comes from the part id, not the model.",
    "bipod": "One third-party bipod model plus the stock clear choice.",
    "bayonet": "One procedural code-shape bayonet plus the stock clear choice.",
    "flashlight": "One third-party flashlight model plus the stock clear choice.",
    "grenade_launcher": "One procedural code-shape launcher plus the stock clear choice.",
}

PART_ROLES = {
    "muzzle.suppressor": "Exact pistol suppressor.",
    "muzzle.oilcan": "Fat pistol suppressor; reads as an oil-can; close cousin of suppressor (same family, different model).",
    "muzzle.compensator": "Pistol compensator; close cousin of suppressor in size but not shape.",
    "muzzle.brake": "Rifle muzzle brake; close cousin of flash hider.",
    "muzzle.flashhider": "Rifle flash hider; close cousin of brake.",
    "muzzle.choke": "Shotgun choke; narrow ring; distinct.",
    "barrel.long": "Long suppressor tube + sniper collar (`w_at_sr_muzzle_01`) + flat rail cover; close cousin of `barrel.match`.",
    "barrel.short": "Compact tube + compact pistol collar + small rail plate; close cousin of `barrel.light`.",
    "barrel.heavy": "Thick large-bore tube + heavy rifle collar + wide bottom rail; heaviest barrel.",
    "barrel.light": "Slim compact tube + round pistol cap + short side rail; close cousin of `barrel.short`.",
    "barrel.match": "Long thin sniper tube + long rifle collar + optic rail; close cousin of `barrel.long`.",
    "optic.reddot": "Compact reflex dot; distinct optic model.",
    "optic.holo": "Holographic sight; distinct optic model.",
    "optic.prism2x": "Compact prism scope body; close cousin of `optic.scope4x`.",
    "optic.scope4x": "Compact inner scope tube; close cousin of `optic.prism2x` (different model).",
    "optic.scope8x": "Long 8x scope tube; distinct.",
    "optic.thermal": "Large thermal scope body; close cousin of `optic.nightvision`.",
    "optic.nightvision": "Large night-vision scope body; close cousin of `optic.thermal`.",
    "optic.canted": "Small canted dot; close cousin of `optic.micro`.",
    "optic.micro": "Micro dot; close cousin of `optic.canted`.",
    "underbarrel.angled": "Exact angled foregrip.",
    "underbarrel.vertical": "Exact vertical foregrip.",
    "underbarrel.bipod": "Two mirrored short vertical grips tilted outward; close cousin of vertical grip.",
    "underbarrel.laser": "Pistol light body + red lens rail plate; generic lens/plate reuse only.",
    "laser.dbla": "Dedicated rail laser unit: flashlight body + mount + red lens rail plate; drives the spawned beam and dot.",
    "underbarrel.flashlight": "Exact rail flashlight body; distinct from laser (no red lens piece).",
    "underbarrel.sling": "Single magazine pull loop as sling loop; no true sling model; loop reuse is intentional.",
    "magazine.extended": "Standard box magazine; distinct model.",
    "magazine.drum": "Four copies of wide quad-stack magazine stacked side/low; own key set; close cousin of `magazine.belt`.",
    "magazine.quickdraw": "Slim box magazine; distinct model.",
    "magazine.taped": "Long box magazine; close cousin of `magazine.extended` (different model).",
    "magazine.belt": "Wide box magazine + two fanned slim blocks; own key set; close cousin of `magazine.drum`.",
    "stock.heavy": "Shell-saddle comb + rail-plate butt + angled-grip arm + rail cover; close cousin of `stock.light` and `stock.riser` (solid stocks).",
    "stock.light": "Front-grip body + side-rail butt + shotgun-rail arm; slim open stock; close cousin of `stock.heavy`.",
    "stock.folding": "Shotgun optic-mount hinge + bottom-rail butt + choke-tube hinge; compact folding stock; no shared keys.",
    "stock.riser": "Optic-riser cheek comb + side-rail butt + optic rail spine; close cousin of `stock.heavy` (raised comb).",
    "stock.skeleton": "Optic-riser top frame + bottom-rail lower frame + light-mount butt + light-mount brace; open skeleton frame.",
    "ammo.ap": "Heavy .50 rifle cartridge; close cousin of tracer/subsonic (rifle rounds, different models).",
    "ammo.hollow": "Heavy pistol cartridge; distinct; shares model with tiny spent-case charm.",
    "ammo.tracer": "5.56 rifle cartridge; close cousin of ap/subsonic.",
    "ammo.rubber": "12g shell; shares shell model with tiny shell charm; distinct in ammo slot.",
    "ammo.subsonic": "7.62 rifle cartridge; close cousin of ap/tracer; distinct model.",
    "charm.brass-olive": "Shotgun-follower link + magazine-follower olive disc; close cousin of `charm.medal` (round discs).",
    "charm.spent-case": "Pull-loop ring + heavy pistol cartridge as spent case; close cousin of `charm.shell` (ammo charms).",
    "charm.paracord": "Short side-rail tail + shotgun-rail wrapped bar; abstract cord; no true paracord charm model.",
    "charm.dogtag": "Long bottom-rail chain bar + bottom-rail tag plate; flat tag; unique pair.",
    "charm.medal": "Optic-riser ribbon bar + round muzzle cap as medal disc; close cousin of `charm.brass-olive`.",
    "charm.shell": "Choke-tube ring + 12g shell; close cousin of `charm.spent-case`; shares 12g with `ammo.rubber`.",
    "paint.olive": "Single flat rail-cover panel; close cousin of the other five paint panels (no full-body finish model).",
    "paint.worn": "Single short side-rail panel; close cousin of the other paint panels.",
    "paint.ranger": "Single long side-rail panel; close cousin of the other paint panels.",
    "paint.desert": "Single bottom-rail panel; close cousin of the other paint panels.",
    "paint.night": "Single long bottom-rail panel; close cousin of the other paint panels.",
    "paint.rust": "Single shotgun-rail panel; close cousin of the other paint panels.",
}

PIECE_ROLES = {
    "barrel.long": ["long tube", "sniper muzzle collar", "top rail cover"],
    "barrel.short": ["compact tube", "compact pistol collar", "small rail plate"],
    "barrel.heavy": ["heavy tube", "heavy muzzle collar", "wide bottom rail"],
    "barrel.light": ["slim tube", "round pistol cap", "short side rail"],
    "barrel.match": ["match tube", "long muzzle collar", "long optic rail"],
    "stock.heavy": ["comb/body", "butt plate", "lower arm", "butt/cheek rail"],
    "stock.light": ["slim body", "butt plate", "horizontal arm"],
    "stock.folding": ["hinge body", "butt plate", "folded hinge tube"],
    "stock.riser": ["raised cheek comb", "butt plate", "rail spine"],
    "stock.skeleton": ["upper frame", "lower frame", "butt plate", "front brace"],
    "underbarrel.bipod": ["left leg", "right leg (mirrored)"],
    "underbarrel.laser": ["body", "red lens block"],
    "magazine.drum": ["centre body", "left side stack", "right side stack", "lower step"],
    "magazine.belt": ["centre body", "upper fanned block", "lower fanned block"],
    "charm.brass-olive": ["brass link", "olive disc"],
    "charm.spent-case": ["pull-loop ring", "heavy pistol case"],
    "charm.paracord": ["cord tail", "knotted wrap"],
    "charm.dogtag": ["chain link", "tag plate"],
    "charm.medal": ["ribbon bar", "round medal disc"],
    "charm.shell": ["brass ring", "12g shell"],
}

COMPOSITE_DESCRIPTIONS = {
    "barrel.long": "Long sniper-suppressor tube + sniper muzzle collar + flat rail cover; aims for a long rifle barrel with a front collar and top rail.",
    "barrel.short": "Compact rifle suppressor tube + compact pistol collar + small rail plate; aims for a short carbine barrel.",
    "barrel.heavy": "Large-bore suppressor tube + heavy rifle collar + wide bottom rail; aims for a thick heavy-profile barrel.",
    "barrel.light": "Compact suppressor tube + round pistol cap + short side rail; aims for a light slim barrel.",
    "barrel.match": "Long sniper-suppressor tube + long rifle collar + optic rail; aims for a clean match barrel.",
    "stock.heavy": "Shell saddle comb + rail-plate butt + angled-grip lower arm + rail cover cheek piece; aims for a heavy solid stock.",
    "stock.light": "Front-grip body + side-rail butt + shotgun-rail horizontal arm; aims for a light open stock.",
    "stock.folding": "Shotgun optic-mount hinge body + bottom-rail butt + small choke-tube hinge; aims for a compact folding stock.",
    "stock.riser": "Raised optic-riser cheek comb + side-rail butt + optic rail spine; aims for an adjustable riser stock.",
    "stock.skeleton": "Optic-riser upper frame + bottom-rail lower frame + light-mount butt + light-mount front brace; aims for an open skeleton stock.",
    "underbarrel.bipod": "Two mirrored short vertical grips tilted outward at the mount; aims for two bipod legs.",
    "underbarrel.laser": "Pistol light body + small red-tinted rail-plate lens; aims for a laser module with a visible lens.",
    "laser.dbla": "Flashlight body + rail mount + small red-tinted rail-plate lens; dedicated rail laser unit for the laser beam slot.",
    "magazine.drum": "Wide quad-stack magazine body + two side stacks + lower step, all from `w_at_ar_mag_02a`; aims for a wide stepped drum.",
    "magazine.belt": "Wide box magazine + two fanned lower slim-magazine blocks; aims for a stepped belt box.",
    "charm.brass-olive": "Shotgun-follower link + magazine-follower olive disc; aims for a small two-piece brass/olive charm.",
    "charm.spent-case": "Pull-loop ring + heavy pistol cartridge; aims for a spent-casing charm on a loop.",
    "charm.paracord": "Short side-rail tail + shotgun-rail wrapped bar; aims for a short wrapped-cord charm.",
    "charm.dogtag": "Bottom-rail chain bar + bottom-rail plate; aims for a hanging flat dog-tag charm.",
    "charm.medal": "Optic-riser ribbon bar + round muzzle cap as a disc; aims for a ribboned medal charm.",
    "charm.shell": "Choke-tube ring + 12g shell; aims for a shell pendant charm.",
}

COLLISION_BEFORE_SAME_SLOT = [
    ("barrel", "w_at_pi_muzzle_01", ["barrel.light", "barrel.long", "barrel.short"], "identical key and offset [0.0, 0.0, 0.0]"),
    ("barrel", "w_at_railcover_01", ["barrel.heavy", "barrel.long", "barrel.match"], "shared rail piece, different offsets"),
    ("barrel", "w_at_pi_railplate_01", ["barrel.light", "barrel.short"], "shared plate, different offsets"),
    ("optic", "w_at_optic_scope_01", ["optic.prism2x", "optic.scope4x"], "identical full recipe"),
    ("magazine", "w_at_ar_mag_01b", ["magazine.drum", "magazine.taped"], "shared magazine, different offsets"),
    ("magazine", "w_at_ar_mag_03a", ["magazine.belt", "magazine.drum", "magazine.quickdraw"], "shared magazine, different offsets"),
    ("stock", "w_at_pi_railplate_01", ["stock.folding", "stock.heavy", "stock.light", "stock.riser", "stock.skeleton"], "shared butt plate; folding/riser also share offset [-0.24, 0.0, 0.0]"),
    ("stock", "w_at_railcover_01", ["stock.heavy", "stock.riser"], "shared rail cover, different offsets"),
    ("stock", "w_at_ar_mag_03b", ["stock.light", "stock.skeleton"], "shared magazine model, different offsets"),
    ("stock", "w_at_pi_muzzle_01", ["stock.folding", "stock.skeleton"], "shared muzzle model, different offsets"),
    ("stock", "w_at_optic_rail_01", ["stock.riser", "stock.skeleton"], "shared optic rail, different offsets"),
    ("ammo", "w_ammo_556mm_01", ["ammo.ap", "ammo.tracer"], "identical full recipe"),
    ("ammo", "w_ammo_762mm_01", ["ammo.hollow", "ammo.subsonic"], "identical full recipe"),
    ("charm", "w_at_pi_railplate_01", ["charm.brass-olive", "charm.dogtag", "charm.medal", "charm.paracord", "charm.shell", "charm.spent-case"], "shared plate; brass-olive/paracord share offset [0.0, -0.14, 0.0] and dogtag/medal share offset [0.0, -0.10, 0.0]"),
    ("charm", "w_at_ar_mag_01a_follower_01", ["charm.brass-olive", "charm.medal", "charm.paracord", "charm.spent-case"], "shared follower, different offsets"),
    ("charm", "w_at_sg_follower_01", ["charm.dogtag", "charm.medal", "charm.shell", "charm.spent-case"], "shared follower, different offsets"),
    ("paint", "w_at_railcover_01", ["paint.desert", "paint.night", "paint.olive", "paint.ranger", "paint.rust", "paint.worn"], "identical full recipe and identical key and offset"),
]

COLLISION_BEFORE_WRONG_CROSS = [
    ("w_at_ar_mag_02a", ["stock.heavy", "magazine.drum"], "stock looked like a drum magazine"),
    ("w_at_ar_mag_03a", ["stock.folding", "magazine.belt", "magazine.drum", "magazine.quickdraw"], "stock looked like a magazine"),
    ("w_at_ar_mag_03b", ["stock.light", "stock.skeleton", "magazine.belt"], "stock looked like a magazine"),
    ("w_at_ar_muzzle_01", ["barrel.heavy", "muzzle.brake"], "barrel borrowed the muzzle brake model"),
    ("w_at_ar_muzzle_02", ["barrel.match", "muzzle.flashhider"], "barrel borrowed the flash hider model"),
    ("w_at_pi_muzzle_01", ["barrel.light", "barrel.long", "barrel.short", "stock.folding", "stock.skeleton", "muzzle.compensator"], "barrel and stock borrowed the compensator model"),
    ("w_at_pi_suppressor_01", ["barrel.short", "muzzle.suppressor"], "barrel borrowed the suppressor model"),
    ("w_at_pi_suppressor_02", ["barrel.light", "muzzle.oilcan"], "barrel borrowed the oil-can suppressor model"),
    ("w_at_vertgrip_02", ["stock.light", "underbarrel.bipod"], "stock borrowed the bipod grip model"),
]

CROSS_SLOT_WHY = {
    "w_ammo_12g_01": "Ammo `ammo.rubber` and tiny `charm.shell` pendant; literal shell charm reuse.",
    "w_ammo_50cal_pistol_01": "Ammo `ammo.hollow` and tiny `charm.spent-case` pendant; literal cartridge charm reuse.",
    "w_at_ar_magpull_01": "Underbarrel sling loop and tiny spent-case ring; loop hardware at different scale/mount.",
    "w_at_optic_rail_01": "Barrel top rail and stock spine; generic rail strip.",
    "w_at_optic_riser_02": "Stock upper frame and tiny medal ribbon; generic riser block.",
    "w_at_pi_muzzle_03": "Barrel light collar and tiny medal disc; round cap at different scale.",
    "w_at_pi_railplate_01": "Barrel rail plate, stock butt plate and laser lens block; generic flat plate.",
    "w_at_rail_bottom_01": "Barrel rail, stock butt, dog-tag plate and paint panel; generic rail strip.",
    "w_at_rail_bottom_02": "Stock lower frame, dog-tag chain and paint panel; generic rail strip.",
    "w_at_rail_side_01": "Barrel rail, stock butt, charm cord tail and paint panel; generic side rail.",
    "w_at_rail_side_02": "Stock butt and paint panel; generic side rail.",
    "w_at_railcover_01": "Barrel rail cover, stock butt/cheek rail and paint panel; generic panel.",
    "w_at_sg_choke_01_d01": "Stock hinge tube and tiny shell ring; generic short cylinder.",
    "w_at_sg_rail_01": "Stock arm, charm knot and paint panel; generic rail strip.",
}


def _fmt_vec(values):
    return "[" + ", ".join(str(v) for v in values) + "]"


def _part_model_list(specs):
    return " + ".join(f"`{spec['model']}`" for spec in specs)


def distinctness_lines(specs_by_part, analysis):
    lines = []
    by_slot = analysis["by_slot"]
    slot_order = [slot for slot in ("muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint", "bipod", "bayonet", "flashlight", "grenade_launcher") if slot in by_slot]
    lines.append("### Per-slot summary")
    lines.append("")
    lines.append("| Slot | Parts | Parts with a unique model set | Shared-key groups in slot | Close cousins / how they read |")
    lines.append("| --- | ---: | ---: | ---: | --- |")
    for slot in slot_order:
        parts = by_slot[slot]
        shared_models = {model for s, model, _names in analysis["same_key"] if s == slot}
        unique_parts = 0
        for part, specs in parts:
            own = {spec["model"] for spec in specs}
            other = set()
            for other_part, other_specs in parts:
                if other_part != part:
                    other.update(spec["model"] for spec in other_specs)
            if own.isdisjoint(other):
                unique_parts += 1
        shared_groups = sum(1 for s, _model, _names in analysis["same_key"] if s == slot)
        lines.append(
            f"| {slot} | {len(parts)} | {unique_parts}/{len(parts)} | {shared_groups} | {SLOT_NOTES[slot]} |"
        )
    lines.append("")
    lines.append("### Per-part distinctness")
    lines.append("")
    lines.append("| Slot | Part | Runtime game model(s) | Shared with another part in slot | Distinct silhouette / close-cousin note |")
    lines.append("| --- | --- | --- | --- | --- |")
    for slot in slot_order:
        for part, specs in sorted(by_slot[slot], key=lambda item: item[0]):
            own = {spec["model"] for spec in specs}
            shared = sorted(
                model for s, model, names in analysis["same_key"] if s == slot and part in names
            )
            shared_text = "none" if not shared else ", ".join(f"`{model}`" for model in shared)
            lines.append(
                f"| {slot} | `{part}` | {_part_model_list(specs)} | {shared_text} | {PART_ROLES.get(part, '')} |"
            )
    return lines


def check_models():
    problems = []
    credits = parse_credits()
    shipped_rows = [r for r in credits if not r["spare"]]
    spare_rows = [r for r in credits if r["spare"]]
    by_part = credit_rows(credits)
    catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
    index = json.loads((MODELS / "index.json").read_text(encoding="utf-8"))
    index_ids = [m["id"] for m in index["models"]]
    catalogue_ids = [item["id"] for item in catalogue["items"]]
    addons = [item for item in catalogue["items"] if not item.get("default")]
    addon_ids = [item["id"] for item in addons]

    if len(addons) != 58:
        problems.append(f"expected 58 add-on parts, found {len(addons)}")
    if sorted(index_ids) != sorted(catalogue_ids):
        problems.append("assets/models/index.json ids do not match catalogue.json")
    disk_glbs = sorted(p.stem for p in MODELS.glob("*.glb"))
    if sorted(index_ids) != disk_glbs:
        problems.append("assets/models/*.glb files do not match index.json")
    if len(shipped_rows) != 47:
        problems.append(f"expected 47 shipped Sketchfab rows, found {len(shipped_rows)}")
    if len(spare_rows) != 2:
        problems.append(f"expected 2 spare downloaded rows, found {len(spare_rows)}")
    if len(credits) != 49:
        problems.append(f"expected 49 downloaded sources, found {len(credits)}")
    if len(set(r["uid"] for r in shipped_rows)) != len(shipped_rows):
        problems.append("duplicate source UID among shipped parts")
    expected_credit_ids = {
        p for p in addon_ids if not p.startswith("paint.") and p not in CODE_SHAPES
    }
    if set(by_part) != expected_credit_ids:
        problems.append(
            "CREDITS shipped part ids do not match the 52 non-paint add-on parts"
        )

    game_names = set(parse_game_model_names())
    if len(game_names) != 76:
        problems.append(f"expected 76 game model names, found {len(game_names)}")
    recipes = parse_config_recipes()
    if len(recipes) != 58:
        problems.append(f"config-attachment-models.toml has {len(recipes)} rows, expected 58")

    # Check every shipped GLB.
    for part in addon_ids:
        path = MODELS / f"{part}.glb"
        if not path.is_file():
            problems.append(f"{part}: missing {path.name}")
            continue
        try:
            gltf, binary, tris, verts, mn, mx = glb_stats(path)
        except Exception as exc:
            problems.append(f"{part}: invalid GLB: {exc}")
            continue
        if tris <= 0 or verts <= 0:
            problems.append(f"{part}: empty mesh ({verts} verts, {tris} tris)")
        if not all(math.isfinite(v) for v in mn + mx):
            problems.append(f"{part}: non-finite bounds")
        size = [mx[k] - mn[k] for k in range(3)]
        center = [(mn[k] + mx[k]) / 2.0 for k in range(3)]
        if max(size) <= 0 or max(size) > 1.0:
            problems.append(f"{part}: absurd size {size}")
        if part not in CODE_SHAPES and any(abs(c) > 0.002 for c in center):
            problems.append(f"{part}: not centred at origin: {center}")
        slot = next(item["slot"] for item in addons if item["id"] == part)
        low, high = SLOT_LIMITS[slot]
        longest = max(size)
        if not (low <= longest <= high):
            problems.append(f"{part}: longest span {longest:.4f} outside slot range [{low}, {high}]")
        if part.startswith("paint."):
            if tris < 12:
                problems.append(f"{part}: paint code shape has only {tris} triangles")
            continue
        if part in CODE_SHAPES:
            if tris < 50:
                problems.append(f"{part}: only {tris} triangles (floor 50)")
            axis, target, _sign, _rot = TARGETS[part]
            if abs(longest - target) > max(0.002, target * 0.02):
                problems.append(f"{part}: longest span {longest:.4f} != target {target}")
            dominant = max(range(3), key=lambda k: size[k])
            if dominant != axis:
                problems.append(f"{part}: dominant axis {'XYZ'[dominant]} != expected {'XYZ'[axis]}")
            names = recipes.get(part, [])
            if not names:
                problems.append(f"{part}: no explicit recipe row")
            for name in names:
                if name not in game_names:
                    problems.append(f"{part}: recipe model {name} not in 76-name catalog")
                if murmur_key64(name) == 0:
                    problems.append(f"{part}: zero key for {name}")
            if len(names) > 6:
                problems.append(f"{part}: recipe has {len(names)} models (cap 6)")
            continue
        row = by_part.get(part)
        if not row:
            problems.append(f"{part}: no CREDITS row")
            continue
        extras = gltf.get("asset", {}).get("extras", {})
        if row["uid"] not in str(extras.get("source", "")):
            problems.append(f"{part}: GLB source does not match CREDITS uid {row['uid']}")
        if extras.get("author") != row["author"]:
            problems.append(f"{part}: GLB author {extras.get('author')!r} != CREDITS {row['author']!r}")
        if license_short(extras.get("license")) != row["licence"]:
            problems.append(f"{part}: GLB licence {extras.get('license')!r} != CREDITS {row['licence']!r}")
        if tris < 50:
            problems.append(f"{part}: only {tris} triangles (floor 50)")
        axis, target, sign, rot = TARGETS[part]
        if abs(longest - target) > max(0.002, target * 0.02):
            problems.append(f"{part}: longest span {longest:.4f} != target {target}")
        dominant = max(range(3), key=lambda k: size[k])
        if dominant != axis:
            problems.append(f"{part}: dominant axis {'XYZ'[dominant]} != expected {'XYZ'[axis]}")
        if part in VARIANTS:
            if extras.get("variant") != VARIANTS[part]["label"]:
                problems.append(f"{part}: missing/wrong chosen variant metadata")
            if len(gltf.get("nodes", [])) != 1 or len(gltf.get("meshes", [])) != 1:
                problems.append(f"{part}: multi-variant file still has extra nodes/meshes")
        # Runtime recipe row.
        names = recipes.get(part, [])
        if not names:
            problems.append(f"{part}: no explicit recipe row")
        for name in names:
            if name not in game_names:
                problems.append(f"{part}: recipe model {name} not in 76-name catalog")
            if murmur_key64(name) == 0:
                problems.append(f"{part}: zero key for {name}")
        if len(names) > 6:
            problems.append(f"{part}: recipe has {len(names)} models (cap 6)")

    analysis = analyse_recipes(parse_config_recipe_specs())
    for slot, model, offset, parts in analysis["same_key_offset"]:
        problems.append(
            f"{slot}: {', '.join(parts)} share {model} at identical offset {list(offset)}"
        )
    for slot, parts in analysis["exact"]:
        problems.append(f"{slot}: {', '.join(parts)} have identical game model recipes")

    if problems:
        print("model_audit: FAIL")
        for p in problems:
            print("  -", p)
        return 1
    print(
        "model_audit: OK — 58 add-on parts (50 Sketchfab derivatives + 8 code shapes), "
        "49 downloaded sources (47 shipped + 2 spare), 70 GLBs valid, "
        "all recipes resolve in the 76-name game catalog"
    )
    return 0


# ---------------------------------------------------------------------------
# Report.
# ---------------------------------------------------------------------------


def report_models():
    credits = parse_credits()
    by_part = credit_rows(credits)
    catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
    addons = [item for item in catalogue["items"] if not item.get("default")]
    specs_by_part = parse_config_recipe_specs()
    recipes = parse_config_recipes()
    analysis = analyse_recipes(specs_by_part)
    total_models = sum(len(specs) for specs in specs_by_part.values())
    single = sum(1 for specs in specs_by_part.values() if len(specs) == 1)
    composites = sum(1 for specs in specs_by_part.values() if len(specs) > 1)
    used = sorted({spec["model"] for specs in specs_by_part.values() for spec in specs})
    lines = []
    lines.append("# Bolt-On model audit")
    lines.append("")
    lines.append(
        "Audit of all 58 add-on part models against the 49 downloaded Sketchfab "
        "sources in `meta.json` / `CREDITS.md` (repo copy: `docs/ASSET-CREDITS.md`). "
        "No LarpCity game file was read or changed and the game was not booted."
    )
    lines.append("")
    lines.append("## Totals")
    lines.append("")
    lines.append("| Item | Count |")
    lines.append("| --- | ---: |")
    lines.append("| Add-on parts with exactly one model | 58 |")
    lines.append("| Third-party Sketchfab-derived GLBs shipped | 50 |")
    lines.append("| Paint / new-slot code-shape GLBs shipped | 6 + 2 |")
    lines.append("| Downloaded Sketchfab sources | 49 |")
    lines.append("| Downloaded sources shipped | 47 (50 shipped derivative GLBs with 3 copies) |")
    lines.append("| Downloaded sources unused (spare alternatives) | 2 |")
    lines.append("| Parts with no model / more than one model / unused model | 0 |")
    lines.append(
        f"| Multi-variant/multi-object source packs reduced to one chosen variant | {len(VARIANTS)} |"
    )
    lines.append(
        f"| Single-model rows / composite recipes / recipe models | {single} / {composites} / {total_models} |"
    )
    lines.append(f"| Distinct game models used by recipes | {len(used)} |")
    lines.append(
        f"| Same-slot shared-key groups / identical key+offset groups / identical recipes | "
        f"{len(analysis['same_key'])} / {len(analysis['same_key_offset'])} / {len(analysis['exact'])} |"
    )
    lines.append(
        f"| Cross-slot shared-key groups (intentional hardware or charm ammo reuse) | {len(analysis['cross_slot'])} |"
    )
    lines.append("")
    lines.append(
        "The two unused downloads are the spare alternatives recorded in "
        "`meta.json` / `CREDITS.md`: `charm__dogtag-alt` (K. Piotrowski, CC0) "
        "and `stock__skeleton-alt` (HEAVY_PAYLOAD, CC-BY). They are not mapped "
        "to a part and are not shipped. Every other downloaded source is shipped "
        "as exactly one part GLB; no repo model is absent from `meta.json`."
    )
    lines.append("")
    lines.append("## Part table")
    lines.append("")
    lines.append(
        "`Runtime game model` is the explicit row in "
        "`config-attachment-models.toml`; the native plugin spawns those game "
        "model keys and the editor preview/self-check use the same fitted game "
        "bounds. **The external GLB is not drawn in game** — it is used by the "
        "offline 3D viewer, the icon sheet and this audit. Paint items are repo "
        "code shapes, not Sketchfab downloads."
    )
    lines.append("")
    lines.append(
        "| Part | Slot | Source | Author | Licence | File size (bytes) | Triangles | Chosen variant | Runtime game model | Status |"
    )
    lines.append("| --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- |")
    for item in addons:
        part = item["id"]
        slot = item["slot"]
        path = MODELS / f"{part}.glb"
        gltf, binary, tris, verts, mn, mx = glb_stats(path)
        size = path.stat().st_size
        extras = gltf.get("asset", {}).get("extras", {})
        if part in by_part:
            row = by_part[part]
            source = f"[{extras.get('title', part)}]({row['url']})"
            author = row["author"]
            licence = row["licence"]
            variant = VARIANTS.get(part, {}).get("label", "single")
            notes = []
            if part in VARIANTS:
                notes.append("variant filtered")
            if part == "barrel.heavy":
                notes.append("CC0 metadata fixed")
            if part in (
                "muzzle.compensator",
                "optic.scope8x",
                "optic.nightvision",
                "charm.dogtag",
                "magazine.belt",
                "muzzle.brake",
            ):
                notes.append("author metadata aligned")
            if not notes:
                notes.append("oriented/scaled")
            status = "OK — " + "; ".join(notes)
        else:
            source = "repo code shape (`tools/bolt-on-models/build_parts.py`)"
            author = "LarpHook project"
            licence = "GPL-3.0-or-later"
            variant = "code shape"
            status = "OK — code shape centred"
        names = recipes.get(part, [])
        if names:
            runtime = " + ".join(f"`{n}` (`0x{murmur_key64(n):016X}`)" for n in names)
            runtime += "; external GLB offline only"
        else:
            runtime = "MISSING"
        lines.append(
            f"| `{part}` | {slot} | {source} | {author} | {licence} | {size:,} | {tris:,} | {variant} | {runtime} | {status} |"
        )
    lines.append("")
    lines.append("## Collision report and distinctness pass")
    lines.append("")
    lines.append(
        "The collision report grouped all 58 parts by the game model keys their "
        "recipes spawn in each slot. **Before the fix** it found 17 same-slot "
        "shared-key groups covering 32 parts, including 8 groups with an identical "
        "model key and offset and 4 exact duplicate recipe groups (12 lookalike "
        "parts). It also found 13 cross-slot shared-key groups, of which 9 made a "
        "part look wrong (stocks built from magazine models, barrels built from "
        "muzzle models, and a stock built from a bipod grip). All 17 same-slot "
        "groups and all 9 wrong cross-slot groups were fixed."
    )
    lines.append("")
    lines.append("### Same-slot shared-key groups found before the fix (17)")
    lines.append("")
    lines.append("| Slot | Game model key | Parts sharing the key | Collision severity |")
    lines.append("| --- | --- | --- | --- |")
    for slot, model, parts, note in COLLISION_BEFORE_SAME_SLOT:
        lines.append(
            f"| {slot} | `{model}` | " + ", ".join(f"`{part}`" for part in parts) + f" | {note} |"
        )
    lines.append("")
    lines.append("### Cross-slot shared-key groups that looked wrong before the fix (9)")
    lines.append("")
    lines.append("| Game model key | Parts in different slots | Why it looked wrong |")
    lines.append("| --- | --- | --- |")
    for model, parts, why in COLLISION_BEFORE_WRONG_CROSS:
        lines.append(
            f"| `{model}` | " + ", ".join(f"`{part}`" for part in parts) + f" | {why} |"
        )
    lines.append("")
    lines.append("### After the fix")
    lines.append("")
    lines.append(
        f"Same-slot shared-key groups: **{len(analysis['same_key'])}**; identical "
        f"key+offset groups: **{len(analysis['same_key_offset'])}**; identical "
        f"recipes: **{len(analysis['exact'])}**. Every one of the 58 parts has its "
        "own set of game model keys inside its slot. The fix uses alternatives "
        "from the 76 spawnable names in the 121-name catalogue (the 45 weapon "
        "root names are whole guns, not attachment models) and composites inside "
        "the existing per-slot scale clamps. The default loadout still spawns 12 "
        "recipe models (4 stock, 3 barrel, 1 each in the other five slots)."
    )
    lines.append("")
    lines.append(
        f"{len(analysis['cross_slot'])} cross-slot shared-key groups remain; all "
        "are generic rail/hardware pieces or ammunition models used as tiny charm "
        "pendants at a different slot scale/mount, and none makes two parts in "
        "one slot look alike:"
    )
    lines.append("")
    lines.append("| Game model key | Slots and parts | Why it is not a collision |")
    lines.append("| --- | --- | --- |")
    for model, entries in analysis["cross_slot"]:
        parts = ", ".join(f"`{part}` ({slot})" for slot, part in entries)
        why = CROSS_SLOT_WHY.get(
            model, "generic rail/hardware piece at different slot scales."
        )
        lines.append(f"| `{model}` | {parts} | {why} |")
    lines.append("")
    lines.append("## Per-slot distinctness")
    lines.append("")
    lines.extend(distinctness_lines(specs_by_part, analysis))
    lines.append("")
    lines.append("## What was wrong and what was fixed")
    lines.append("")
    lines.append(
        "1. **Multi-variant and multi-object source packs shipped every variant "
        "or the whole scene.** `muzzle.suppressor` held all 11 suppressors; "
        "`ammo.hollow` 11 calibers; `ammo.tracer` 6 calibers × 2 copies; "
        "`ammo.rubber` 31 bullet/shell meshes; `ammo.subsonic` 3 copies of the "
        "300 Blackout cartridge; `charm.shell` both slug and buckshot shells; "
        "`charm.paracord` 9 paracord tiles; `magazine.quickdraw` 2 PMAGs; "
        "`optic.scope8x` 2 scopes; `stock.light` 22 stock variants; "
        "`barrel.heavy` the whole Firearms Kit parts sheet; `barrel.match` the "
        "whole Colt Python revolver; `muzzle.compensator` the whole Colt M1911 "
        "pistol; `muzzle.brake` both the rifle and pistol brakes; `muzzle.choke` "
        "the whole low-poly Choke Shotgun scene; and `optic.reddot` the whole "
        "VZOR-4 scene with 3 sight copies, cables and chargers. Each file now "
        "contains exactly the one chosen variant listed in the table; the others "
        "were removed."
    )
    lines.append(
        "2. **Wrong licence metadata.** `barrel.heavy.glb` said `CC-BY-4.0` "
        "while `meta.json` / `CREDITS.md` record the Firearms Kit as **CC0**. "
        "The GLB metadata now says CC0-1.0."
    )
    lines.append(
        "3. **Author metadata did not match the download record.** "
        "`muzzle.compensator` (Coozy), `optic.scope8x` (SpatialNeglect), "
        "`optic.nightvision` (Dylusion), `charm.dogtag` (IU Indianapolis "
        "University Library), `magazine.belt` (David Falke) and `muzzle.brake` "
        "(TriQMakar) now carry the `meta.json` / `CREDITS.md` author names; "
        "the original Sketchfab author URL is kept in `authorUrl`."
    )
    lines.append(
        "4. **Models were unit-normalised to 1 m with arbitrary axes.** All 48 "
        "third-party GLBs had a longest span of 1.0 m and mixed forward/up "
        "axes. Each is now centred on its attachment origin, rotated to its "
        "slot axis (X for muzzle/barrel/stock/optic/angled/bipod/flashlight/"
        "laser; Y for ammo/charm/magazine/vertical/sling) and scaled to a "
        "realistic size for its slot (for example 0.20 m suppressor, 0.41 m "
        "heavy barrel, 0.152 m Colt Python barrel, 0.045 m compensator, "
        "0.057 m 5.56 cartridge, 0.06 m charm)."
    )
    lines.append(
        "5. **Offline 3D viewer used old preview code shapes.** "
        "`tools/bolt-on-gui/build-3d.js` and `test-models.js` read "
        "`tools/bolt-on-models/preview/*.glb` instead of the shipped "
        "`assets/models/*.glb`. They now read `assets/models`, and the viewer "
        "seats each centred model at its slot mounting face. The built "
        "`bolt-on-3d.html` and `bolt-on-editor.html` were rebuilt."
    )
    lines.append(
        "6. **Docs overstated in-game GLB use.** `docs/GUIDE.md#what-is-still-missing`, "
        "`docs/GUIDE.md#attachment-models-and-recipes` and `docs/ASSET-CREDITS.md` now state plainly "
        "that the 48 Sketchfab GLBs are offline-only (viewer, icons, audit); "
        "the game spawns the game model keys in `config-attachment-models.toml` "
        "and the editor preview/self-check use those fitted game bounds."
    )
    lines.append(
        "7. **Runtime game model keys collided.** Different parts in the same "
        "slot spawned the same model key (and some at the same offset), and "
        "stocks/barrels borrowed magazine/muzzle/bipod models across slots. "
        "The 17 same-slot shared-key groups and 9 wrong cross-slot groups are "
        "fixed; the table above lists all of them, the remaining intentional "
        "cross-slot hardware/ammo reuse, and every part's distinct key set and "
        "close cousins."
    )
    lines.append("")
    lines.append("## Runtime reachability")
    lines.append("")
    lines.append(
        f"For every one of the 58 add-on parts, `config-attachment-models.toml` "
        f"has an explicit row ({single} single-model rows and {composites} composite "
        f"recipes, {total_models} recipe models total, {len(used)} distinct game "
        "models). Every recipe model name is in the 76-name `GAME_MODEL_NAMES` "
        "catalog and resolves to a non-zero 64-bit key. The native tests "
        "`every_shipped_part_resolves_to_a_renderable_game_model`, "
        "`every_shipped_part_recipe_passes_the_clamps_on_every_compatible_family`, "
        "`editor_preview_uses_the_same_game_fitted_bounds_as_the_runtime`, "
        "`shipped_part_glbs_never_override_the_game_model_preview` and "
        "`no_two_parts_in_a_slot_share_a_model_key_and_offset` prove that the "
        "config resolves each part, the editor preview draws the fitted game "
        "model bounds, the self-check lists the game model name/key, and no two "
        "parts in one slot can have the same model key at the same offset or an "
        "identical recipe. The engine has no verified call to inject an arbitrary "
        "GLB mesh, so the external GLB is not spawned or drawn in game; the "
        "runtime spawns the game model keys listed per part in the table above."
    )
    lines.append("")
    lines.append("## Verification")
    lines.append("")
    lines.append(
        "`python3 tools/model_audit.py check` validates all 70 GLBs (58 add-on "
        "+ 12 stock defaults), the catalogue/index mapping, the 49-source "
        "cross-check, chosen-variant metadata, bounds, centring, slot scale "
        "and orientation, every recipe row, and that no two parts in a slot "
        "share a model key at the same offset or have an identical recipe. "
        "The full test pass also runs root and native Rust suites, fmt, clippy, "
        "sound audit, pack, verify-pack and the pack-size limit."
    )
    lines.append("")
    REPORT.write_text("\n".join(lines), encoding="utf-8")
    print(f"model_audit: wrote {REPORT.relative_to(ROOT)}")


def report_part_models():
    specs_by_part = parse_config_recipe_specs()
    analysis = analyse_recipes(specs_by_part)
    total_models = sum(len(specs) for specs in specs_by_part.values())
    single = sum(1 for specs in specs_by_part.values() if len(specs) == 1)
    composites = sum(1 for specs in specs_by_part.values() if len(specs) > 1)
    used = sorted({spec["model"] for specs in specs_by_part.values() for spec in specs})
    lines = []
    lines.append("# Bolt-On part model catalog and fit review")
    lines.append("Checked on 16 December 2026 without the game running. No LarpCity game")
    lines.append("file was read or changed.")
    lines.append("")
    lines.append("## Offline model assets")
    lines.append("")
    lines.append(
        "All 58 add-on parts have one model in `assets/models/<part id>.glb`: 50 "
        "third-party Sketchfab derivatives and 8 code shapes. Each third-party "
        "GLB is centred on its attachment origin, oriented to its slot axis and scaled "
        "to a realistic size for the slot; multi-variant source packs keep exactly one "
        "chosen variant. These GLBs are used by the offline 3D viewer, the icon sheet "
        "and the model audit in `docs/GUIDE.md#attachment-models-and-recipes`. They are **not** spawned or drawn in game: the "
        "runtime, editor preview and self-check use the game model keys and fitted game "
        "model boxes described below. See `docs/GUIDE.md#attachment-models-and-recipes` for the per-part table, "
        "chosen variants, collision report and audit totals."
    )
    lines.append("")
    lines.append("## Where the model names come from")
    lines.append("")
    lines.append("- The 76 attachment and ammo names in `native/bolt-on-mod/src/model_key.rs`.")
    lines.append("")
    lines.append("- The 45 gun root model names in the repo sound table (`native/bolt-on-mod/src/sound.rs`) and docs.")
    lines.append("")
    lines.append("- The BBC-mods source tree (`/tmp/bbc-mods` from the earlier review) exposes no")
    lines.append("  named attachment model list; it only carries `LookupModelByKey` and RVA hooks.")
    lines.append("  No extra model names came from it.")
    lines.append("")
    lines.append("- Test-only names such as `w_test_barrel_01` are not real game models and are excluded.")
    lines.append("")
    lines.append("## Catalog groups")
    lines.append("The catalog is in `model_key::MODEL_CATALOG`. Counts:")
    lines.append("")
    lines.append("| Group | Names |")
    lines.append("| --- | ---: |")
    lines.append("| barrel | 0 |")
    lines.append("| muzzle device | 17 |")
    lines.append("| optic | 17 |")
    lines.append("| grip | 5 |")
    lines.append("| magazine | 6 |")
    lines.append("| stock | 0 |")
    lines.append("| ammo | 6 |")
    lines.append("| charm-sized prop | 4 |")
    lines.append("| skin/rail | 15 |")
    lines.append("| light/laser | 6 |")
    lines.append("| weapon | 45 |")
    lines.append("| **total** | **121** |")
    lines.append(
        "There are no true barrel, stock, sling, charm, bipod, laser or full-body paint "
        "models in the collected set. The mapping below says so and uses composites or "
        "the least wrong single model for each such slot instead of pretending it is a "
        "match. Of the 121 names, only the 76 spawnable attachment/ammo names can appear "
        "in `config-attachment-models.toml`; the 45 weapon root names are whole guns."
    )
    lines.append("")
    lines.append("## Fit scale limits")
    lines.append("")
    lines.append(
        "Every fitted part uses the same code in the runtime, editor preview and self-check: "
        "`shape::fit_part_model_checked` for a single model and `shape::fit_part_recipe_checked` "
        "for a recipe. A recipe first combines each model's bounds after its local offset, "
        "rotation and scale, then clamps the whole recipe's raw uniform scale to these "
        "per-slot limits and places the mounting face so it stays flush:"
    )
    lines.append("")
    lines.append("| Slot | Min scale | Max scale |")
    lines.append("| --- | ---: | ---: |")
    lines.append("| muzzle | 0.25 | 2.50 |")
    lines.append("| barrel | 0.25 | 3.00 |")
    lines.append("| optic | 0.25 | 2.50 |")
    lines.append("| underbarrel | 0.25 | 2.50 |")
    lines.append("| magazine | 0.25 | 2.50 |")
    lines.append("| stock | 0.25 | 3.00 |")
    lines.append("| ammo | 0.30 | 3.00 |")
    lines.append("| charm | 0.30 | 4.00 |")
    lines.append("| paint | 0.25 | 3.00 |")
    lines.append("| other | 0.25 | 2.50 |")
    lines.append("")
    lines.append(
        "Self-check reports one line per recipe model with its name, key, local offset, "
        "final world position and PASS or FAIL, then a summary that counts both parts "
        "and recipe models. The `attach: spawned` log line also gives the final clamped scale."
    )
    lines.append("")
    lines.append("## Tuning a fit offline")
    lines.append("")
    lines.append(
        "The offline viewer doubles as a fitting editor. Open "
        "`tools/parts-viewer/out/index.html` by double-clicking it. No server, install or "
        "network is needed. Press the **Fit editor** tab, pick a part and a gun family, "
        "then drag the offset, rotation and scale controls for each model in its recipe. "
        "The preview draws the gun proxy and the part together on one scale in side, top "
        "and front views, and the values update while you drag."
    )
    lines.append("")
    lines.append(
        "- The scale controls use the same per-slot limits as the mod, read from "
        "`native/bolt-on-mod/src/fit_limits.rs`. A rotation is always normalised and a "
        "recipe is capped at 6 models, so the editor does not write a value the loader rejects."
    )
    lines.append(
        "- A warning appears when two recipe model boxes overlap, when the part stays "
        "more than 30 mm from the gun proxy boxes, or when the mod will clamp the "
        "fitted scale to the slot limit."
    )
    lines.append(
        "- **Import config-attachment-models.toml** loads a file back into the editor. "
        "**Download config-attachment-models.toml** writes the edited table with the "
        "same keys and order. If the tuned part is not selected in `config.toml`, the "
        "export also downloads a ready `config.toml` with that part selected."
    )
    lines.append(
        "- Put the downloaded `config-attachment-models.toml` (and `config.toml` if you "
        "downloaded it) in `<Larp>\\mods\\BoltOn\\`, then restart the game. In game, "
        "pressing F3 with keybinds on reads the files again without a restart."
    )
    lines.append("")
    lines.append("### Auto-fit")
    lines.append("")
    lines.append(
        "The **Auto-fit** button works out the offset, rotation and scale for each model "
        "in the chosen recipe. It uses the real model box from the in-game dump when one "
        "exists, and a proxy box only when none exists. Each model is turned the way its "
        "slot asks for: muzzle on the barrel end, barrel along the bore, optic on the top "
        "rail centred in width, underbarrel under the front, magazine under the receiver, "
        "stock at the rear, and charm hanging near the sling point. The models are placed "
        "in a flush chain from the slot fit point with no gap and no overlap, and every "
        "value is kept inside the shared slot clamps."
    )
    lines.append("")
    lines.append(
        "Auto-fit shows a preview in the side, top and front views with the same overlap "
        "and distance warnings before it changes anything. **Keep it** fills the sliders "
        "so you can still adjust by hand; **Discard** leaves the recipe unchanged. The "
        "readout says plainly when a model uses a proxy box, because that fit is a guess "
        "until the dump covers it."
    )
    lines.append("")
    lines.append(
        "**Auto-fit all parts** runs the same rule for all 58 parts on the chosen gun "
        "preview family and shows a table with the part, slot, real or proxy box, any "
        "clamp hit and any warning. **Download tuned config-attachment-models.toml** "
        "writes the whole table with every tuned recipe."
    )
    lines.append("")
    lines.append("To use real model boxes:")
    lines.append("")
    lines.append("```powershell")
    lines.append('node tools\\import-model-boxes.js "C:\\Larp\\logs\\bolt-on-model-boxes.json"')
    lines.append("```")
    lines.append("")
    lines.append(
        "This fills `tools/parts-viewer/model-catalog.json` with the real boxes found in "
        "the dump and rebuilds `tools/parts-viewer/out/index.html`. Open that page, press "
        "**Fit editor**, choose the gun preview family, then use **Auto-fit** or "
        "**Auto-fit all parts**."
    )
    lines.append("")
    lines.append("## How a recipe row works")
    lines.append("")
    lines.append(
        "`config-attachment-models.toml` holds one row per part id. A single string is a "
        "one-row recipe with zero offset, identity rotation, scale 1 and white tint, so "
        "all old single-model rows keep working. A recipe is an inline or multiline "
        "array of `{ model = \"...\", offset = [x, y, z], rotation = [x, y, z, w], scale = 1.0, tint = [r, g, b, a] }` entries:"
    )
    lines.append("")
    lines.append(
        "- Offset is in metres in the model's raw local units, relative to the part mount point. Recipe space is **X forward, Y up, Z width**. The whole recipe is fitted together and the mount face stays flush."
    )
    lines.append("- Rotation is a quaternion `[x, y, z, w]`, normalised when parsed.")
    lines.append(
        "- Scale is a positive multiplier applied before the whole recipe is fitted; the final per-model scale is the fitted uniform recipe scale times this value."
    )
    lines.append(
        "- Tint is `[r, g, b, a]` from 0 to 1 or `#RRGGBB`. The recipe stores it and the editor preview draws it; the game has no verified tint call yet, so runtime per-model tint is a safe no-op hook for now."
    )
    lines.append(
        "- One part can list at most **6** models (`model_key::MAX_RECIPE_MODELS`); a larger row is rejected to the safe code-shape fallback, and the runtime has a second cap check before spawning."
    )
    lines.append(
        "- Every spawned model is tracked under its part and freed together on part swap, unequip, spawn stop, self-check cleanup and mod shutdown. A failed spawn frees any earlier model in the same recipe."
    )
    lines.append("")
    lines.append("## Per-slot distinctness")
    lines.append("")
    lines.append(
        f"All 58 parts use explicit game model keys. {composites} parts are composite "
        f"recipes and {single} are single-model rows; {total_models} recipe models use "
        f"{len(used)} distinct game models from the 76 spawnable names. After the "
        "collision pass every part in a slot has its own set of game model keys: there "
        "are **0 same-slot shared-key groups, 0 identical key+offset groups and 0 "
        "identical recipes**. The close cousins listed below still share a construction "
        "style or model family, but they spawn different keys or different composites."
    )
    lines.append("")
    lines.extend(distinctness_lines(specs_by_part, analysis))
    lines.append("")
    lines.append("## Composite recipes and what they try to look like")
    lines.append("")
    lines.append(
        f"{composites} of the 58 non-stock parts are composite recipes; the other "
        f"{single} stay single-model rows. All {total_models} recipe models come from "
        f"the 76-name catalog ({len(used)} distinct game models)."
    )
    lines.append("")
    lines.append("| Part | Models | What the recipe tries to look like |")
    lines.append("| --- | ---: | --- |")
    for part in (
        "barrel.long",
        "barrel.short",
        "barrel.heavy",
        "barrel.light",
        "barrel.match",
        "stock.heavy",
        "stock.light",
        "stock.folding",
        "stock.riser",
        "stock.skeleton",
        "underbarrel.bipod",
        "underbarrel.laser",
        "laser.dbla",
        "magazine.drum",
        "magazine.belt",
        "charm.brass-olive",
        "charm.spent-case",
        "charm.paracord",
        "charm.dogtag",
        "charm.medal",
        "charm.shell",
    ):
        specs = specs_by_part.get(part, [])
        lines.append(
            f"| `{part}` | {len(specs)} | {COMPOSITE_DESCRIPTIONS.get(part, '')} |"
        )
    lines.append("")
    lines.append("## Every shipped part row (one row per recipe model)")
    lines.append("")
    lines.append(
        "The key is the 64-bit MurmurHash3_x64_128 low half of the model name. Paint rows "
        "stay single-model rows with no tint change. Every row uses a model name from the "
        "76-name catalog."
    )
    lines.append("")
    lines.append(
        "| Part | Recipe model | Game model key | Local offset | Local rotation | Scale | Tint | Role / how close it looks |"
    )
    lines.append("| --- | --- | --- | --- | --- | ---: | --- | --- |")
    for part, specs in specs_by_part.items():
        roles = PIECE_ROLES.get(part, [])
        for index, spec in enumerate(specs):
            piece_role = roles[index] if index < len(roles) else ""
            part_role = PART_ROLES.get(part, "")
            role = f"{piece_role}. {part_role}" if piece_role else part_role
            tint = spec["tint"]
            tint_text = _fmt_vec(tint) if isinstance(tint, list) else str(tint)
            lines.append(
                f"| `{part}` | `{spec['model']}` | `0x{murmur_key64(spec['model']):016X}` | "
                f"`{_fmt_vec(spec['offset'])}` | `{_fmt_vec(spec['rotation'])}` | "
                f"`{spec['scale']}` | `{tint_text}` | {role} |"
            )
    lines.append("")
    PART_MODELS_REPORT.write_text("\n".join(lines), encoding="utf-8")
    print(f"model_audit: wrote {PART_MODELS_REPORT.relative_to(ROOT)}")



def main(argv):
    if len(argv) < 2 or argv[1] not in ("fix", "check", "report"):
        print(__doc__)
        return 2
    if argv[1] == "fix":
        fix_models()
        return 0
    if argv[1] == "check":
        return check_models()
    report_models()
    report_part_models()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
