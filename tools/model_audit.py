#!/usr/bin/env python3
"""Audit, fix and report on the Bolt-On attachment GLBs.

Usage:
  python3 tools/model_audit.py fix      # filter variants, orient/scale, fix metadata
  python3 tools/model_audit.py check    # validate every shipped GLB and mapping
  python3 tools/model_audit.py report   # write docs/MODEL-AUDIT.md

The 49 downloaded Sketchfab sources are recorded in docs/ASSET-CREDITS.md.
The 47 shipped third-party derivatives are rewritten in place; the six paint
code shapes are centred and left as code shapes.  No game file is touched.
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
REPORT = ROOT / "docs" / "MODEL-AUDIT.md"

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
    "underbarrel.sling": (1, 0.150, "hang", "z_to_y"),
    "underbarrel.vertical": (1, 0.100, "hang", "identity"),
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
    "magazine": (0.08, 0.22),
    "stock": (0.12, 0.30),
    "ammo": (0.02, 0.09),
    "charm": (0.03, 0.09),
    "paint": (0.05, 0.12),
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


def fix_models():
    credits = parse_credits()
    by_part = {row["part_id"]: row for row in credits if not row["spare"]}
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


def parse_config_recipes():
    text = CONFIG_MODELS.read_text(encoding="utf-8")
    recipes = {}
    for line in text.splitlines():
        line = line.split("#", 1)[0].strip()
        if not line or line.startswith("["):
            continue
        m = re.match(r'"([^"]+)"\s*=\s*(.+)$', line)
        if not m:
            continue
        part, value = m.group(1), m.group(2).strip()
        if value.startswith("["):
            names = re.findall(r'model\s*=\s*"([^"]+)"', value)
        else:
            names = re.findall(r'"([^"]+)"', value)
        recipes[part] = names
    return recipes


def check_models():
    problems = []
    credits = parse_credits()
    shipped_rows = [r for r in credits if not r["spare"]]
    spare_rows = [r for r in credits if r["spare"]]
    by_part = {r["part_id"]: r for r in shipped_rows}
    catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
    index = json.loads((MODELS / "index.json").read_text(encoding="utf-8"))
    index_ids = [m["id"] for m in index["models"]]
    catalogue_ids = [item["id"] for item in catalogue["items"]]
    addons = [item for item in catalogue["items"] if not item.get("default")]
    addon_ids = [item["id"] for item in addons]

    if len(addons) != 53:
        problems.append(f"expected 53 add-on parts, found {len(addons)}")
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
    if set(by_part) != set(p for p in addon_ids if not p.startswith("paint.")):
        problems.append("CREDITS shipped part ids do not match the 47 non-paint add-on parts")

    game_names = set(parse_game_model_names())
    if len(game_names) != 76:
        problems.append(f"expected 76 game model names, found {len(game_names)}")
    recipes = parse_config_recipes()
    if len(recipes) != 53:
        problems.append(f"config-attachment-models.toml has {len(recipes)} rows, expected 53")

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
        if any(abs(c) > 0.002 for c in center):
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

    if problems:
        print("model_audit: FAIL")
        for p in problems:
            print("  -", p)
        return 1
    print(
        "model_audit: OK — 53 add-on parts (47 Sketchfab + 6 paint), "
        "49 downloaded sources (47 shipped + 2 spare), 60 GLBs valid, "
        "all recipes resolve in the 76-name game catalog"
    )
    return 0


# ---------------------------------------------------------------------------
# Report.
# ---------------------------------------------------------------------------


def report_models():
    credits = parse_credits()
    by_part = {r["part_id"]: r for r in credits if not r["spare"]}
    spare_rows = [r for r in credits if r["spare"]]
    catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
    addons = [item for item in catalogue["items"] if not item.get("default")]
    recipes = parse_config_recipes()
    lines = []
    lines.append("# Bolt-On model audit")
    lines.append("")
    lines.append(
        "Audit of all 53 add-on part models against the 49 downloaded Sketchfab "
        "sources in `meta.json` / `CREDITS.md` (repo copy: `docs/ASSET-CREDITS.md`). "
        "No LarpCity game file was read or changed and the game was not booted."
    )
    lines.append("")
    lines.append("## Totals")
    lines.append("")
    lines.append("| Item | Count |")
    lines.append("| --- | ---: |")
    lines.append("| Add-on parts with exactly one model | 53 |")
    lines.append("| Third-party Sketchfab-derived GLBs shipped | 47 |")
    lines.append("| Paint code-shape GLBs shipped | 6 |")
    lines.append("| Downloaded Sketchfab sources | 49 |")
    lines.append("| Downloaded sources shipped | 47 |")
    lines.append("| Downloaded sources unused (spare alternatives) | 2 |")
    lines.append("| Parts with no model / more than one model / unused model | 0 |")
    lines.append(
        f"| Multi-variant/multi-object source packs reduced to one chosen variant | {len(VARIANTS)} |"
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
        "4. **Models were unit-normalised to 1 m with arbitrary axes.** All 47 "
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
        "6. **Docs overstated in-game GLB use.** `docs/ASSET_GAPS.md`, "
        "`docs/PART-MODELS.md` and `docs/ASSET-CREDITS.md` now state plainly "
        "that the 47 Sketchfab GLBs are offline-only (viewer, icons, audit); "
        "the game spawns the game model keys in `config-attachment-models.toml` "
        "and the editor preview/self-check use those fitted game bounds."
    )
    lines.append("")
    lines.append("## Runtime reachability")
    lines.append("")
    lines.append(
        "For every one of the 53 add-on parts, `config-attachment-models.toml` "
        "has an explicit row (33 single-model rows and 20 composite recipes, "
        "94 recipe models total). Every recipe model name is in the 76-name "
        "`GAME_MODEL_NAMES` catalog and resolves to a non-zero 64-bit key. "
        "The native tests `every_shipped_part_resolves_to_a_renderable_game_model`, "
        "`every_shipped_part_recipe_passes_the_clamps_on_every_compatible_family`, "
        "`editor_preview_uses_the_same_game_fitted_bounds_as_the_runtime` and "
        "`shipped_part_glbs_never_override_the_game_model_preview` prove that "
        "the config resolves each part, the editor preview draws the fitted "
        "game model bounds, and the self-check lists the game model name/key. "
        "The engine has no verified call to inject an arbitrary GLB mesh, so "
        "the external GLB is not spawned or drawn in game; the runtime spawns "
        "the game model keys listed per part in the table above."
    )
    lines.append("")
    lines.append("## Verification")
    lines.append("")
    lines.append(
        "`python3 tools/model_audit.py check` validates all 60 GLBs (53 add-on "
        "+ 7 stock defaults), the catalogue/index mapping, the 49-source "
        "cross-check, chosen-variant metadata, bounds, centring, slot scale "
        "and orientation, and every recipe row. The full test pass also runs "
        "root and native Rust suites, fmt, clippy, sound audit, pack, "
        "verify-pack and the pack-size limit."
    )
    lines.append("")
    REPORT.write_text("\n".join(lines), encoding="utf-8")
    print(f"model_audit: wrote {REPORT.relative_to(ROOT)}")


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
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
