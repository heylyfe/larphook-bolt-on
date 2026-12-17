"""Build the three stand-in rifles for the attachment screen.

Run:
  py -3 tools/bolt-on-models/build_guns.py

Outputs:
  assets/models/guns/<id>.glb   one rifle each: carbine, rifle, marksman
  assets/models/guns/index.json the mount offsets and rotations

The rifle is our own work: no game asset and no file from outside this repo.
It is built from boxes, tubes and lofted sections in plain Python, so neither
Blender nor a game install is needed. The parts are the real mod models, drawn
on the rifle at the mounts below.

Space: 1 unit = 1 metre, +X forward (muzzle), +Y up, +Z right. This is the
space the Blender glTF exporter writes the part models in, so a part needs no
extra turn to sit on a mount.

Groups: the text before the colon in a node name is its group: body, barrel,
stock, magazine. When a part takes the barrel, magazine or stock slot, the
screen hides that group, so the fitted part is the only one you see.
"""

import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(ROOT, "assets", "models", "guns")

SLOTS = [
    "muzzle", "barrel", "optic", "underbarrel", "laser",
    "magazine", "stock", "ammo", "charm", "paint",
    "bipod", "bayonet", "flashlight", "grenade_launcher",
]

# Base colour in linear space, metallic, roughness.
MATERIALS = [
    ("anodised", (0.130, 0.140, 0.155, 1.0), 0.45, 0.50),
    ("polymer", (0.068, 0.071, 0.078, 1.0), 0.0, 0.70),
    ("steel", (0.300, 0.310, 0.335, 1.0), 0.90, 0.26),
    ("rubber", (0.055, 0.057, 0.060, 1.0), 0.0, 0.92),
    ("accent", (0.168, 0.176, 0.195, 1.0), 0.35, 0.40),
]
MAT_INDEX = {name: index for index, (name, _, _, _) in enumerate(MATERIALS)}

# Rail centre lines: the optic and underbarrel models clamp onto these.
RAIL_TOP = 0.0305
RAIL_BOTTOM = -0.0310
MAG_MOUTH = -0.0620
BORE = 0.0060

# ---------------------------------------------------------------- geometry


class Part:
    """Triangles for one named piece, with a material index."""

    def __init__(self, name, material):
        self.name = name
        self.material = material
        self.pos = []
        self.nrm = []
        self.idx = []

    def vertex(self, point, normal):
        self.pos.append(point)
        self.nrm.append(normal)
        return len(self.pos) - 1

    def face(self, points, normal):
        ring = [self.vertex(point, normal) for point in points]
        for i in range(1, len(ring) - 1):
            self.idx += [ring[0], ring[i], ring[i + 1]]

    def triangles(self):
        return len(self.idx) // 3


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _cross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def _unit(v):
    length = math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    if length < 1e-12:
        return (0.0, 1.0, 0.0)
    return (v[0] / length, v[1] / length, v[2] / length)


def _mid(a, b):
    return ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2)


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def quad(part, points, inside):
    """A flat quad. Its normal points away from the inside point."""
    normal = _unit(_cross(_sub(points[1], points[0]), _sub(points[3], points[0])))
    if inside is not None and _dot(normal, _sub(points[0], inside)) < 0:
        normal = (-normal[0], -normal[1], -normal[2])
    part.face(points, normal)


def box(part, x0, x1, y0, y1, z0, z1):
    lo = (x0, y0, z0)
    hi = (x1, y1, z1)
    for axis, sign in ((0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)):
        u = (axis + 1) % 3
        v = (axis + 2) % 3
        corners = []
        for du, dv in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            point = list(lo)
            point[axis] = hi[axis] if sign > 0 else lo[axis]
            point[u] = hi[u] if du > 0 else lo[u]
            point[v] = hi[v] if dv > 0 else lo[v]
            corners.append(tuple(point))
        normal = [0.0, 0.0, 0.0]
        normal[axis] = float(sign)
        part.face(corners, tuple(normal))


def rotated_box(part, centre, size, degrees):
    """A box turned about Z (pitch), so a grip can lean back."""
    angle = math.radians(degrees)
    cos = math.cos(angle)
    sin = math.sin(angle)
    hx, hy, hz = size[0] / 2, size[1] / 2, size[2] / 2
    cx, cy = centre[0], centre[1]
    cz = centre[2] if len(centre) > 2 else 0.0
    corners = {}
    for sx in (-1, 1):
        for sy in (-1, 1):
            for sz in (-1, 1):
                x = sx * hx
                y = sy * hy
                corners[(sx, sy, sz)] = (
                    cx + x * cos - y * sin,
                    cy + x * sin + y * cos,
                    cz + sz * hz,
                )
    inside = (cx, cy, cz)
    for axis, sign in ((0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)):
        u = (axis + 1) % 3
        v = (axis + 2) % 3
        points = []
        for du, dv in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            sign3 = [-1, -1, -1]
            sign3[axis] = sign
            sign3[u] = du
            sign3[v] = dv
            points.append(corners[tuple(sign3)])
        normal = _unit(_cross(_sub(points[1], points[0]), _sub(points[3], points[0])))
        if _dot(normal, _sub(points[0], inside)) < 0:
            normal = (-normal[0], -normal[1], -normal[2])
        part.face(points, normal)


def _ring(part, x, cy, cz, r, segments, ry, rz):
    out = []
    for i in range(segments):
        angle = 2 * math.pi * i / segments
        ny = math.cos(angle) * ry
        nz = math.sin(angle) * rz
        out.append(
            (
                part.vertex((x, cy + ny * r, cz + nz * r), _unit((0.0, ny, nz))),
                (x, cy + ny * r, cz + nz * r),
            )
        )
    return out


def tube(part, x0, x1, cy, cz, r0, r1, segments=16, caps=True, ry=1.0, rz=1.0):
    """A round tube along X, tapering from r0 to r1."""
    a = [item[0] for item in _ring(part, x0, cy, cz, r0, segments, ry, rz)]
    b = [item[0] for item in _ring(part, x1, cy, cz, r1, segments, ry, rz)]
    for i in range(segments):
        j = (i + 1) % segments
        part.idx += [a[i], a[j], b[j], a[i], b[j], b[i]]
    if caps:
        for ring, x, sign in ((a, x0, -1), (b, x1, 1)):
            centre = part.vertex((x, cy, cz), (float(sign), 0.0, 0.0))
            for i in range(segments):
                j = (i + 1) % segments
                if sign > 0:
                    part.idx += [centre, ring[i], ring[j]]
                else:
                    part.idx += [centre, ring[j], ring[i]]


def tubez(part, z0, z1, cx, cy, r0, r1, segments=12, caps=True):
    """A round tube along Z, for a bolt handle or a pin."""
    def ring(z, r):
        out = []
        for i in range(segments):
            angle = 2 * math.pi * i / segments
            nx = math.cos(angle)
            ny = math.sin(angle)
            out.append(
                (
                    part.vertex((cx + nx * r, cy + ny * r, z), _unit((nx, ny, 0.0))),
                    (cx + nx * r, cy + ny * r, z),
                )
            )
        return out

    a = [item[0] for item in ring(z0, r0)]
    b = [item[0] for item in ring(z1, r1)]
    for i in range(segments):
        j = (i + 1) % segments
        part.idx += [a[i], a[j], b[j], a[i], b[j], b[i]]
    if caps:
        for item, z, sign in ((a, z0, -1), (b, z1, 1)):
            centre = part.vertex((cx, cy, z), (0.0, 0.0, float(sign)))
            for i in range(segments):
                j = (i + 1) % segments
                if sign > 0:
                    part.idx += [centre, item[i], item[j]]
                else:
                    part.idx += [centre, item[j], item[i]]


def loft(part, axis, sections, caps=(True, True)):
    """Skin a list of (position along axis, [(a, b), ...]) sections.

    For axis X a section point is (y, z); for axis Y it is (z, x); for axis Z
    it is (x, y). Every section must have the same number of points.
    """
    polys = []
    for u, points in sections:
        poly = []
        for a, b in points:
            if axis == 0:
                poly.append((u, a, b))
            elif axis == 1:
                poly.append((b, u, a))
            else:
                poly.append((a, b, u))
        polys.append(poly)
    centres = [
        (
            sum(p[0] for p in poly) / len(poly),
            sum(p[1] for p in poly) / len(poly),
            sum(p[2] for p in poly) / len(poly),
        )
        for poly in polys
    ]
    count = len(polys[0])
    for k in range(len(polys) - 1):
        a = polys[k]
        b = polys[k + 1]
        inside = _mid(centres[k], centres[k + 1])
        for i in range(count):
            j = (i + 1) % count
            quad(part, [a[i], a[j], b[j], b[i]], inside)
    if caps[0]:
        _cap(part, polys[0], centres[0], axis, -1)
    if caps[1]:
        _cap(part, polys[-1], centres[-1], axis, 1)


def _cap(part, poly, centre, axis, sign):
    normal = [0.0, 0.0, 0.0]
    normal[axis] = float(sign)
    normal = tuple(normal)
    hub = part.vertex(centre, normal)
    ring = [part.vertex(point, normal) for point in poly]
    for i in range(len(ring)):
        j = (i + 1) % len(ring)
        if sign > 0:
            part.idx += [hub, ring[i], ring[j]]
        else:
            part.idx += [hub, ring[j], ring[i]]


def rect(cy, cz, hh, hw, chamfer):
    """A chamfered rectangle in a section plane, centred on (cy, cz)."""
    c = min(chamfer, hh * 0.9, hw * 0.9)
    return [
        (cy + hh, cz + hw - c),
        (cy + hh - c, cz + hw),
        (cy - hh + c, cz + hw),
        (cy - hh, cz + hw - c),
        (cy - hh, cz - hw + c),
        (cy - hh + c, cz - hw),
        (cy + hh - c, cz - hw),
        (cy + hh, cz - hw + c),
    ]


def octagon(cy, cz, hh, hw, cut):
    return [
        (cy + hh, cz + hw - cut),
        (cy + hh - cut, cz + hw),
        (cy - hh + cut, cz + hw),
        (cy - hh, cz + hw - cut),
        (cy - hh, cz - hw + cut),
        (cy - hh + cut, cz - hw),
        (cy + hh - cut, cz - hw),
        (cy + hh, cz - hw + cut),
    ]


def rail(part, x0, x1, y, pitch=0.024, tooth=0.014, height=0.0075, width=0.0212):
    """A Picatinny-ish rail: a flat base with square teeth on top."""
    box(part, x0, x1, y, y + 0.0035, -width / 2, width / 2)
    top = y + height
    x = x0 + 0.004
    while x + tooth <= x1 - 0.002:
        box(part, x, x + tooth, y + 0.0035, top, -width / 2, width / 2)
        x += pitch


def rail_down(part, x0, x1, y, pitch=0.022, tooth=0.012, height=0.0060,
              width=0.0212):
    """The same rail, teeth pointing down, for the handguard underside."""
    box(part, x0, x1, y - 0.0035, y, -width / 2, width / 2)
    bottom = y - height
    x = x0 + 0.004
    while x + tooth <= x1 - 0.002:
        box(part, x, x + tooth, bottom, y - 0.0035, -width / 2, width / 2)
        x += pitch


# ---------------------------------------------------------------- the rifles

CARBINE = dict(
    id="carbine",
    name="Carbine",
    r0=-0.150,
    r1=0.080,
    hg0=0.080,
    hg1=0.300,
    tip=0.462,
    br0=0.0155,
    br1=0.0105,
    hg_hh=0.028,
    hg_hw=0.025,
    stock="collapsible",
    stock_back=-0.520,
    mag_x=0.012,
    mag_depth=0.150,
    mag_curve=0.010,
    grip_len=0.110,
    grip_angle=-18.0,
    optic_x=0.010,
    under_x=0.190,
)

RIFLE = dict(
    id="rifle",
    name="Rifle",
    r0=-0.165,
    r1=0.095,
    hg0=0.095,
    hg1=0.402,
    tip=0.628,
    br0=0.0165,
    br1=0.0115,
    hg_hh=0.028,
    hg_hw=0.026,
    stock="collapsible",
    stock_back=-0.612,
    mag_x=0.012,
    mag_depth=0.170,
    mag_curve=0.012,
    grip_len=0.112,
    grip_angle=-18.0,
    optic_x=0.010,
    under_x=0.230,
)

MARKSMAN = dict(
    id="marksman",
    name="Marksman",
    r0=-0.205,
    r1=0.125,
    hg0=0.125,
    hg1=0.520,
    tip=0.878,
    br0=0.0180,
    br1=0.0130,
    hg_hh=0.029,
    hg_hw=0.028,
    stock="precision",
    stock_back=-0.700,
    mag_x=0.012,
    mag_depth=0.135,
    mag_curve=0.006,
    grip_len=0.114,
    grip_angle=-16.0,
    optic_x=0.020,
    under_x=0.300,
)

SPECS = [CARBINE, RIFLE, MARKSMAN]

LOWER_TOP = -0.008
LOWER_BOTTOM = -0.062
GRIP_X = 0.068  # from r0


class Gun:
    def __init__(self, spec):
        self.spec = spec
        self.parts = []

    def part(self, name, material):
        part = Part(name, MAT_INDEX[material])
        self.parts.append(part)
        return part


def add_upper(g, s):
    """Upper receiver, top rail, ejection port and charging handle."""
    p = g.part("body:upper", "anodised")
    centre_y = 0.009
    rear = rect(centre_y * 0.94, 0.0, 0.0155, 0.0182, 0.004)
    mid = rect(centre_y, 0.0, 0.0170, 0.0190, 0.005)
    front = rect(centre_y, 0.0, 0.0165, 0.0188, 0.005)
    loft(p, 0, [(s["r0"], rear), (s["r0"] + 0.030, mid), (s["r1"], front)])

    p = g.part("body:rail", "accent")
    rail(p, s["r0"], s["hg1"], 0.0265, width=0.0212)

    # Ejection port on the right, with a closed cover.
    p = g.part("body:port", "anodised")
    box(p, s["r1"] - 0.090, s["r1"] - 0.040, -0.0005, 0.0135, 0.0180, 0.0205)
    p = g.part("body:port_cover", "accent")
    box(p, s["r1"] - 0.088, s["r1"] - 0.042, 0.0000, 0.0125, 0.0195, 0.0215)
    box(p, s["r1"] - 0.093, s["r1"] - 0.086, -0.0040, 0.0140, 0.0185, 0.0230)

    # Charging handle, forward assist and the brass deflector.
    p = g.part("body:controls", "accent")
    box(p, s["r0"] - 0.022, s["r0"] + 0.012, 0.0140, 0.0250, -0.010, 0.010)
    box(p, s["r0"] - 0.026, s["r0"] - 0.020, 0.0150, 0.0235, -0.014, 0.014)
    tube(p, s["r1"] - 0.118, s["r1"] - 0.098, 0.0180, 0.0135, 0.0060, 0.0055, 12)
    box(p, s["r1"] - 0.048, s["r1"] - 0.038, 0.0060, 0.0150, 0.0190, 0.0230)

    # Bolt release on the left.
    p = g.part("body:left_controls", "accent")
    box(p, s["r0"] + 0.060, s["r0"] + 0.080, 0.0005, 0.0085, -0.0205, -0.0185)


def add_lower(g, s):
    """Lower receiver, magwell, grip, trigger guard and small controls."""
    p = g.part("body:lower", "anodised")
    mid_y = (LOWER_TOP + LOWER_BOTTOM) / 2
    body = rect(mid_y, 0.0, (LOWER_TOP - LOWER_BOTTOM) / 2, 0.0170, 0.004)
    rear = rect(mid_y + 0.004, 0.0, (LOWER_TOP - LOWER_BOTTOM) / 2 - 0.004, 0.0160, 0.004)
    loft(p, 0, [(s["r0"] - 0.004, rear), (s["r0"] + 0.020, body),
                (s["r1"] - 0.026, body), (s["r1"] - 0.020, rear)])

    # Magwell: a box under the receiver with a flared mouth.
    p = g.part("body:magwell", "anodised")
    box(p, s["mag_x"] - 0.034, s["mag_x"] + 0.034, LOWER_BOTTOM - 0.004, LOWER_TOP,
        -0.0185, 0.0185)
    box(p, s["mag_x"] - 0.038, s["mag_x"] + 0.038, LOWER_BOTTOM - 0.012,
        LOWER_BOTTOM - 0.002, -0.0210, 0.0210)

    p = g.part("body:grip", "polymer")
    grip_x = s["r0"] + GRIP_X
    grip_centre = (grip_x, LOWER_BOTTOM - s["grip_len"] / 2 + 0.010)
    rotated_box(p, grip_centre, (0.036, s["grip_len"], 0.031), s["grip_angle"])
    rotated_box(p, (grip_centre[0] - 0.011, grip_centre[1] - 0.016),
                (0.040, s["grip_len"] * 0.72, 0.034), s["grip_angle"])
    rotated_box(p, (grip_centre[0] - 0.020, grip_centre[1] - s["grip_len"] / 2 + 0.004),
                (0.042, 0.014, 0.036), s["grip_angle"])

    # Trigger guard: two posts and a bar under the trigger.
    guard_back = grip_x - 0.014
    guard_front = s["mag_x"] - 0.032
    p = g.part("body:trigger_guard", "accent")
    box(p, guard_front - 0.010, guard_front, LOWER_BOTTOM - 0.030, LOWER_BOTTOM,
        -0.0060, 0.0060)
    box(p, guard_back, guard_front, LOWER_BOTTOM - 0.036, LOWER_BOTTOM - 0.029,
        -0.0060, 0.0060)
    box(p, guard_back, guard_back + 0.011, LOWER_BOTTOM - 0.036, LOWER_BOTTOM,
        -0.0060, 0.0060)

    p = g.part("body:trigger", "steel")
    rotated_box(p, (guard_back + 0.020, LOWER_BOTTOM - 0.016),
                (0.006, 0.028, 0.008), -10.0)

    p = g.part("body:controls", "accent")
    # Selector on both sides, mag release, takedown pins.
    for sign in (-1, 1):
        box(p, grip_x + 0.016, grip_x + 0.034, -0.042, -0.030,
            sign * 0.0175, sign * 0.0205)
        box(p, s["r0"] + 0.028, s["r0"] + 0.040, -0.034, -0.024,
            sign * 0.0175, sign * 0.0205)
        box(p, s["r1"] - 0.040, s["r1"] - 0.028, -0.034, -0.024,
            sign * 0.0175, sign * 0.0205)
    box(p, s["mag_x"] + 0.030, s["mag_x"] + 0.042, -0.036, -0.026, 0.0155, 0.0205)


def add_handguard(g, s):
    """Free-float handguard with a top rail, a bottom rail and slots."""
    hh = s["hg_hh"]
    hw = s["hg_hw"]
    front_hh = hh * 0.94
    front_hw = hw * 0.94
    p = g.part("body:handguard", "anodised")
    loft(
        p,
        0,
        [
            (s["hg0"], octagon(0.0, 0.0, hh * 0.98, hw * 0.98, 0.010)),
            (s["hg0"] + 0.012, octagon(0.0, 0.0, hh, hw, 0.010)),
            (s["hg1"] - 0.030, octagon(0.0, 0.0, hh, hw, 0.010)),
            (s["hg1"], octagon(0.0, 0.0, front_hh, front_hw, 0.010)),
        ],
    )
    # Collar over the joint with the receiver, so the seam is closed.
    p = g.part("body:collar", "accent")
    loft(
        p,
        0,
        [
            (s["hg0"] - 0.014, octagon(0.0, 0.0, hh + 0.001, hw + 0.001, 0.010)),
            (s["hg0"] + 0.006, octagon(0.0, 0.0, hh + 0.003, hw + 0.003, 0.010)),
        ],
        caps=(True, False),
    )
    # End cap ring at the muzzle end.
    loft(
        p,
        0,
        [
            (s["hg1"] - 0.008, octagon(0.0, 0.0, front_hh + 0.001, front_hw + 0.001, 0.010)),
            (s["hg1"] + 0.004, octagon(0.0, 0.0, front_hh + 0.002, front_hw + 0.002, 0.010)),
        ],
        caps=(False, True),
    )

    # M-LOK slots, as dark insets on both sides and the bottom.
    p = g.part("body:slots", "polymer")
    length = s["hg1"] - s["hg0"]
    for index in range(3):
        x = s["hg0"] + 0.050 + index * max(0.030, (length - 0.110) / 2.0)
        for sign in (-1, 1):
            box(p, x, x + 0.030, -0.002, 0.012, sign * hw * 0.93,
                sign * (hw + 0.0008))
    for index in range(2):
        x = s["hg0"] + 0.062 + index * 0.068
        box(p, x, x + 0.030, -hh - 0.0008, -hh + 0.009, -0.010, 0.010)

    p = g.part("body:under_rail", "accent")
    rail_down(p, s["hg0"] + 0.026, min(s["hg1"] - 0.040, s["hg0"] + 0.200),
              -hh + 0.002)


def add_barrel(g, s):
    """Barrel, gas block, muzzle thread and crown."""
    p = g.part("barrel:tube", "steel")
    tube(p, s["r1"] - 0.010, s["hg1"], BORE, 0.0, s["br0"] + 0.0012, s["br0"], 16)
    tube(p, s["hg1"], s["tip"] - 0.030, BORE, 0.0, s["br0"], s["br1"], 16)
    # Gas block with a short tube port.
    p = g.part("body:gas_block", "anodised")
    box(p, s["hg1"] - 0.016, s["hg1"] + 0.014, BORE - 0.020, BORE + 0.022,
        -0.015, 0.015)
    box(p, s["hg1"] - 0.012, s["hg1"] - 0.002, BORE + 0.020, BORE + 0.030,
        -0.004, 0.004)

    p = g.part("barrel:muzzle", "steel")
    # A relief groove, the thread, then the crown.
    tube(p, s["tip"] - 0.034, s["tip"] - 0.028, BORE, 0.0, s["br1"] + 0.0016,
         s["br1"] + 0.0016, 16)
    tube(p, s["tip"] - 0.028, s["tip"] - 0.005, BORE, 0.0, s["br1"] - 0.0007,
         s["br1"] - 0.0007, 16)
    for index in range(5):
        x = s["tip"] - 0.026 + index * 0.0045
        tube(p, x, x + 0.0016, BORE, 0.0, s["br1"] - 0.0011, s["br1"] - 0.0011, 12)
    tube(p, s["tip"] - 0.007, s["tip"], BORE, 0.0, s["br1"] + 0.0009,
         s["br1"] + 0.0007, 16)


def add_stock(g, s):
    """Buffer tube and stock, or a precision chassis stock."""
    back = s["stock_back"]
    if s["stock"] == "collapsible":
        p = g.part("stock:tube", "anodised")
        tube(p, s["r0"] + 0.010, back + 0.075, BORE - 0.002, 0.0, 0.0170, 0.0165, 16)
        p = g.part("stock:body", "polymer")
        loft(
            p,
            0,
            [
                (back + 0.080, rect(0.004, 0.0, 0.030, 0.0195, 0.006)),
                (back + 0.020, rect(0.002, 0.0, 0.040, 0.0215, 0.008)),
                (back, rect(0.000, 0.0, 0.044, 0.0225, 0.008)),
            ],
        )
        p = g.part("stock:cheek", "polymer")
        box(p, back + 0.020, back + 0.086, 0.038, 0.049, -0.016, 0.016)
        p = g.part("stock:butt", "rubber")
        box(p, back - 0.016, back, -0.044, 0.046, -0.023, 0.023)
        p = g.part("stock:end_plate", "accent")
        box(p, s["r0"] - 0.008, s["r0"] + 0.002, -0.036, 0.028, -0.020, 0.020)
        p = g.part("stock:qd", "steel")
        box(p, back + 0.044, back + 0.056, -0.032, -0.022, 0.0225, 0.0265)
    else:
        p = g.part("stock:tube", "anodised")
        tube(p, s["r0"] + 0.010, back - 0.030, BORE - 0.002, 0.0, 0.0160, 0.0150, 16)
        p = g.part("stock:body", "polymer")
        # Skeleton chassis: a top spine, a rear upright and a lower rail.
        loft(
            p,
            0,
            [
                (s["r0"] + 0.030, rect(0.006, 0.0, 0.019, 0.0180, 0.005)),
                (back + 0.120, rect(0.008, 0.0, 0.021, 0.0180, 0.005)),
                (back + 0.010, rect(0.004, 0.0, 0.024, 0.0170, 0.005)),
            ],
        )
        box(p, back + 0.004, back + 0.040, -0.072, 0.030, -0.016, 0.016)
        box(p, back + 0.010, back + 0.140, -0.078, -0.058, -0.013, 0.013)
        rotated_box(p, (back + 0.085, -0.038), (0.030, 0.084, 0.020), 10.0)
        p = g.part("stock:cheek", "anodised")
        box(p, back + 0.046, back + 0.130, 0.028, 0.042, -0.016, 0.016)
        p = g.part("stock:butt", "rubber")
        box(p, back - 0.016, back, -0.074, 0.040, -0.020, 0.020)
        p = g.part("stock:end_plate", "accent")
        box(p, s["r0"] - 0.008, s["r0"] + 0.002, -0.034, 0.028, -0.019, 0.019)
        p = g.part("stock:hook", "accent")
        box(p, back + 0.004, back + 0.056, -0.096, -0.076, -0.013, 0.013)
        p = g.part("stock:knob", "steel")
        tubez(p, 0.017, 0.029, back + 0.090, -0.060, 0.0085, 0.0080, 12)


def add_magazine(g, s):
    """A curved magazine in the magwell."""
    p = g.part("magazine:body", "polymer")
    depth = s["mag_depth"]
    curve = s["mag_curve"]
    sections = []
    for step in range(5):
        t = step / 4.0
        y = MAG_MOUTH + 0.004 - depth * t
        dx = curve * t * t
        sections.append(
            (y, [(-0.0125, s["mag_x"] + dx - 0.0155),
                 (0.0125, s["mag_x"] + dx - 0.0155),
                 (0.0125, s["mag_x"] + dx + 0.0155),
                 (-0.0125, s["mag_x"] + dx + 0.0155)])
        )
    loft(p, 1, sections)
    p = g.part("magazine:floor", "accent")
    box(p, s["mag_x"] + curve - 0.019, s["mag_x"] + curve + 0.019,
        MAG_MOUTH - depth - 0.010, MAG_MOUTH - depth + 0.002, -0.0145, 0.0145)
    p = g.part("magazine:catch", "accent")
    box(p, s["mag_x"] + 0.014, s["mag_x"] + 0.024, MAG_MOUTH - 0.012,
        MAG_MOUTH + 0.004, -0.014, 0.014)


def add_details(g, s):
    """Small parts that make the silhouette read."""
    p = g.part("body:sights", "accent")
    # Folding back-up sights, low, so an optic still sits above them.
    box(p, s["r0"] + 0.010, s["r0"] + 0.026, 0.034, 0.045, -0.010, 0.010)
    box(p, s["hg1"] - 0.032, s["hg1"] - 0.016, 0.034, 0.043, -0.009, 0.009)

    p = g.part("body:serial", "steel")
    box(p, s["r0"] + 0.040, s["r0"] + 0.090, -0.020, -0.013, 0.0170, 0.0180)


def add_bolt(g, s):
    """Bolt handle on the right, for the bolt-action rifle."""
    p = g.part("body:bolt", "steel")
    tubez(p, 0.018, 0.040, s["r0"] + 0.082, 0.002, 0.0075, 0.0070, 12)
    p = g.part("body:bolt_knob", "accent")
    tubez(p, 0.036, 0.054, s["r0"] + 0.082, 0.002, 0.0110, 0.0110, 12)


def build(spec):
    g = Gun(spec)
    add_upper(g, spec)
    add_lower(g, spec)
    add_handguard(g, spec)
    add_barrel(g, spec)
    add_stock(g, spec)
    add_magazine(g, spec)
    add_details(g, spec)
    if spec["stock"] == "precision":
        add_bolt(g, spec)
    return g


def mounts(spec):
    # The charm hangs from the sling point under the rear of the receiver, so
    # it stays on the gun whatever stock is fitted. Its ring sits at the
    # receiver floor, so the trinket touches the gun and does not float.
    charm = [spec["r0"] + 0.018, -0.120, 0.024]
    scale = [1.0, 1.0, 1.0]
    return {
        "muzzle": {"offset": [spec["tip"] - 0.020, BORE, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "barrel": {"offset": [spec["hg1"] - 0.070, BORE, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "optic": {"offset": [spec["optic_x"], RAIL_TOP, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "underbarrel": {"offset": [spec["under_x"], RAIL_BOTTOM, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "laser": {"offset": [spec["under_x"] - 0.045, RAIL_BOTTOM, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "magazine": {"offset": [spec["mag_x"], MAG_MOUTH, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "stock": {"offset": [spec["r0"], 0.004, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "ammo": {"offset": [spec["mag_x"] + 0.052, -0.070, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "charm": {"offset": charm, "rotation": [0, 0, 0], "scale": scale},
        "paint": {"offset": [0.0, 0.020, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "bipod": {"offset": [spec["under_x"] - 0.010, RAIL_BOTTOM, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "bayonet": {"offset": [spec["tip"] - 0.075, BORE - 0.030, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "flashlight": {"offset": [spec["under_x"] + 0.045, RAIL_BOTTOM, 0.0], "rotation": [0, 0, 0], "scale": scale},
        "grenade_launcher": {"offset": [spec["under_x"] + 0.075, RAIL_BOTTOM, 0.0], "rotation": [0, 0, 0], "scale": scale},
    }


# ---------------------------------------------------------------- glb writing


def write_glb(path, parts, mount_nodes=None):
    blob = bytearray()
    views = []
    accessors = []
    meshes = []
    nodes = []

    def add_view(data, target):
        while len(blob) % 4:
            blob.append(0)
        offset = len(blob)
        blob.extend(data)
        views.append(
            {"buffer": 0, "byteOffset": offset, "byteLength": len(data), "target": target}
        )
        return len(views) - 1

    for part in parts:
        count = len(part.pos)
        positions = b"".join(struct.pack("<3f", *p) for p in part.pos)
        normals = b"".join(struct.pack("<3f", *n) for n in part.nrm)
        indices = b"".join(struct.pack("<H", i) for i in part.idx)
        accessors.append(
            {
                "bufferView": add_view(positions, 34962),
                "componentType": 5126,
                "count": count,
                "type": "VEC3",
                "min": [round(min(p[a] for p in part.pos), 6) for a in range(3)],
                "max": [round(max(p[a] for p in part.pos), 6) for a in range(3)],
            }
        )
        accessors.append(
            {
                "bufferView": add_view(normals, 34962),
                "componentType": 5126,
                "count": count,
                "type": "VEC3",
            }
        )
        accessors.append(
            {
                "bufferView": add_view(indices, 34963),
                "componentType": 5123,
                "count": len(part.idx),
                "type": "SCALAR",
            }
        )
        meshes.append(
            {
                "name": part.name,
                "primitives": [
                    {
                        "attributes": {
                            "POSITION": len(accessors) - 3,
                            "NORMAL": len(accessors) - 2,
                        },
                        "indices": len(accessors) - 1,
                        "material": part.material,
                    }
                ],
            }
        )
        nodes.append({"mesh": len(meshes) - 1, "name": part.name})

    # The gun model owns one node per attachment slot. Position and scale come
    # from this node, so a fitted part touches the gun and does not float.
    if mount_nodes is not None:
        for slot in SLOTS:
            mount = mount_nodes[slot]
            nodes.append(
                {
                    "name": "attach:" + slot,
                    "translation": [round(float(v), 6) for v in mount["offset"]],
                    "scale": [round(float(v), 6) for v in mount["scale"]],
                }
            )

    materials = []
    for name, color, metallic, roughness in MATERIALS:
        materials.append(
            {
                "name": name,
                "doubleSided": True,
                "pbrMetallicRoughness": {
                    "baseColorFactor": list(color),
                    "metallicFactor": metallic,
                    "roughnessFactor": roughness,
                },
            }
        )

    gltf = {
        "asset": {"version": "2.0", "generator": "bolt-on build_guns.py"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(gltf, separators=(",", ":"), sort_keys=True).encode("utf-8")
    while len(text) % 4:
        text += b" "
    while len(blob) % 4:
        blob.append(0)
    total = 12 + 8 + len(text) + 8 + len(blob)
    out = bytearray()
    out += struct.pack("<III", 0x46546C67, 2, total)
    out += struct.pack("<II", len(text), 0x4E4F534A)
    out += text
    out += struct.pack("<II", len(blob), 0x004E4942)
    out += blob
    with open(path, "wb") as handle:
        handle.write(out)
    return len(out)


def main():
    os.makedirs(OUT, exist_ok=True)
    rifles = []
    total = 0
    for spec in SPECS:
        gun = build(spec)
        path = os.path.join(OUT, spec["id"] + ".glb")
        gun_mounts = mounts(spec)
        size = write_glb(path, gun.parts, gun_mounts)
        triangles = sum(part.triangles() for part in gun.parts)
        vertices = sum(len(part.pos) for part in gun.parts)
        total += size
        rifles.append(
            {
                "id": spec["id"],
                "name": spec["name"],
                "file": spec["id"] + ".glb",
                "parts": len(gun.parts),
                "triangles": triangles,
                "mounts": gun_mounts,
                "hides": {"barrel": "barrel", "magazine": "magazine", "stock": "stock"},
            }
        )
        print(
            "%-9s %6d bytes %5d parts %6d tris %6d verts"
            % (spec["id"], size, len(gun.parts), triangles, vertices)
        )

    index = {
        "schema_version": 1,
        "origin": "mount datum, +X forward, +Y up, +Z right, 1 unit = 1 m",
        "slots": SLOTS,
        "rifles": rifles,
    }
    path = os.path.join(OUT, "index.json")
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(index, handle, indent=2)
        handle.write("\n")
    index_size = os.path.getsize(path)
    print("index.json %d bytes" % index_size)
    print("total %d bytes (limit 409600)" % (total + index_size))
    if total + index_size > 400 * 1024:
        raise SystemExit("the rifles are over the 400 KB budget")


if __name__ == "__main__":
    main()
