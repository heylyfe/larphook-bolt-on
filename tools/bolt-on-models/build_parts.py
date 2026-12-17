"""Build the added code-shape attachment models for the attachment screen.

Run:
  py -3 tools/bolt-on-models/build_parts.py

Outputs:
  tools/bolt-on-models/preview/<id>.glb  one code-shape preview model each

The models are our own work, built from boxes, tubes and lofted sections in
plain Python, so neither Blender nor a game asset is needed. The helpers and the
GLB writer come from build_guns.py, so the new parts are drawn the same way as
the three rifles: 1 unit = 1 metre, +X forward, +Y up, +Z across, and the origin
of each model is its mounting datum.

The script is deterministic: the same bytes on every run. Nothing is timed, and
nothing is walked in dictionary order.
"""

import json
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(ROOT, "tools", "bolt-on-models", "preview")

sys.path.insert(0, HERE)
import build_guns as G  # noqa: E402  the helpers and the GLB writer


# The guns palette, then the colours the attachment models need: glass for a
# lens, brass and copper for a cartridge and a medal, and four paint colours.
# write_glb reads this list when it writes a file, so the order is the material
# index every model uses.
G.MATERIALS = [
    ("anodised", (0.130, 0.140, 0.155, 1.0), 0.45, 0.50),
    ("polymer", (0.068, 0.071, 0.078, 1.0), 0.0, 0.70),
    ("steel", (0.300, 0.310, 0.335, 1.0), 0.90, 0.26),
    ("rubber", (0.055, 0.057, 0.060, 1.0), 0.0, 0.92),
    ("accent", (0.168, 0.176, 0.195, 1.0), 0.35, 0.40),
    ("glass", (0.020, 0.030, 0.035, 1.0), 0.0, 0.08),
    ("brass", (0.520, 0.360, 0.120, 1.0), 0.90, 0.28),
    ("copper", (0.560, 0.300, 0.160, 1.0), 0.90, 0.30),
    ("ranger", (0.095, 0.165, 0.080, 1.0), 0.0, 0.62),
    ("desert", (0.400, 0.320, 0.185, 1.0), 0.0, 0.70),
    ("night", (0.070, 0.100, 0.190, 1.0), 0.0, 0.55),
    ("rust", (0.250, 0.095, 0.050, 1.0), 0.2, 0.80),
]
MAT = {name: index for index, (name, _, _, _) in enumerate(G.MATERIALS)}


def part(name, material):
    return G.Part("body:" + name, MAT[material])


def circle(radius, segments=12):
    """A round section as loft() wants it: a list of (a, b) pairs."""
    out = []
    for i in range(segments):
        angle = 2 * math.pi * i / segments
        out.append((math.cos(angle) * radius, math.sin(angle) * radius))
    return out


# ------------------------------------------------------------------ optics


def optic_micro():
    """A low, small red dot: a square tube on a clamp, one lens each end."""
    clamp = part("clamp", "steel")
    G.box(clamp, -0.018, 0.018, 0.000, 0.009, -0.018, 0.018)
    G.box(clamp, -0.010, 0.010, 0.000, 0.004, -0.022, 0.022)

    body = part("body", "anodised")
    G.box(body, -0.020, 0.020, 0.009, 0.029, -0.016, 0.016)
    G.box(body, -0.012, 0.012, 0.029, 0.032, -0.010, 0.010)

    lens = part("lens", "glass")
    G.box(lens, 0.0195, 0.0210, 0.012, 0.026, -0.012, 0.012)
    G.box(lens, -0.0210, -0.0195, 0.012, 0.026, -0.012, 0.012)

    knob = part("knob", "accent")
    G.box(knob, -0.006, 0.006, 0.019, 0.025, 0.016, 0.021)
    G.rotated_box(knob, (-0.006, 0.033, 0.0), (0.010, 0.006, 0.010), 0.0)
    return [clamp, body, lens, knob]


# ------------------------------------------------------------------ barrels


def barrel_match():
    """A long, straight match barrel with a chamber end and a recessed crown."""
    chamber = part("chamber", "anodised")
    G.tube(chamber, 0.000, 0.046, 0.0, 0.0, 0.019, 0.019, segments=16)

    barrel = part("barrel", "steel")
    G.tube(barrel, 0.046, 0.470, 0.0, 0.0, 0.017, 0.0165, segments=16)

    crown = part("crown", "accent")
    G.tube(crown, 0.462, 0.470, 0.0, 0.0, 0.0125, 0.0125, segments=16)
    return [chamber, barrel, crown]


# --------------------------------------------------------------- magazines


def magazine_belt():
    """A square belt box: big, flat, with a round feed face on the right side."""
    box_body = part("box", "polymer")
    G.box(box_body, -0.045, 0.045, -0.115, 0.000, -0.025, 0.025)

    lid = part("lid", "anodised")
    G.box(lid, -0.048, 0.048, -0.015, 0.000, -0.028, 0.028)

    face = part("face", "accent")
    G.tubez(face, 0.025, 0.031, 0.000, -0.062, 0.032, 0.032, segments=12)
    G.tubez(face, -0.031, -0.025, 0.000, -0.062, 0.032, 0.032, segments=12)

    loop = part("belt", "brass")
    G.box(loop, -0.048, -0.030, -0.090, -0.060, -0.014, 0.014)
    return [box_body, lid, face, loop]


# ------------------------------------------------------------------ stocks


def stock_skeleton():
    """An open frame stock: two struts, a butt plate and a solid front block."""
    front = part("front", "steel")
    G.box(front, -0.032, 0.000, -0.040, 0.040, -0.020, 0.020)

    top = part("top", "anodised")
    G.box(top, -0.196, -0.032, 0.024, 0.040, -0.012, 0.012)

    bottom = part("bottom", "anodised")
    G.box(bottom, -0.196, -0.032, -0.040, -0.024, -0.012, 0.012)

    brace = part("brace", "steel")
    G.box(brace, -0.120, -0.104, -0.024, 0.024, -0.008, 0.008)

    butt = part("butt", "anodised")
    G.box(butt, -0.215, -0.196, -0.044, 0.044, -0.021, 0.021)

    pad = part("pad", "rubber")
    G.box(pad, -0.215, -0.208, -0.044, 0.044, -0.021, 0.021)
    return [front, top, bottom, brace, butt, pad]


# ------------------------------------------------------------------ charms


def charm_paracord():
    """A knotted cord: a ring, three strands and a knot at the bottom."""
    ring = part("ring", "brass")
    G.box(ring, -0.007, 0.007, 0.000, 0.004, -0.002, 0.002)
    G.box(ring, -0.007, -0.003, 0.004, 0.010, -0.002, 0.002)
    G.box(ring, 0.003, 0.007, 0.004, 0.010, -0.002, 0.002)

    cord = part("cord", "ranger")
    G.box(cord, -0.003, 0.003, 0.010, 0.046, -0.002, 0.002)
    G.box(cord, -0.009, -0.003, 0.014, 0.042, -0.002, 0.002)
    G.box(cord, 0.003, 0.009, 0.014, 0.042, -0.002, 0.002)
    G.box(cord, -0.010, 0.010, 0.030, 0.034, -0.002, 0.002)
    G.box(cord, -0.010, 0.010, 0.020, 0.024, -0.002, 0.002)

    knot = part("knot", "ranger")
    G.box(knot, -0.008, 0.008, 0.046, 0.060, -0.008, 0.008)
    return [ring, cord, knot]


def charm_dogtag():
    """A short chain and one flat tag."""
    chain = part("chain", "steel")
    G.box(chain, -0.002, 0.002, 0.000, 0.012, -0.002, 0.002)
    G.box(chain, -0.002, 0.002, 0.012, 0.024, -0.002, 0.002)
    G.box(chain, -0.004, 0.004, 0.024, 0.030, -0.003, 0.003)

    tag = part("tag", "steel")
    G.box(tag, -0.014, 0.014, 0.030, 0.060, -0.003, 0.003)
    G.box(tag, -0.010, 0.010, 0.060, 0.062, -0.002, 0.002)
    return [chain, tag]


def charm_medal():
    """A medal: a ribbon, a round disc and a small ring at the top."""
    ring = part("ring", "brass")
    G.box(ring, -0.008, 0.008, 0.000, 0.004, -0.002, 0.002)
    G.box(ring, -0.008, -0.004, 0.004, 0.014, -0.002, 0.002)
    G.box(ring, 0.004, 0.008, 0.004, 0.014, -0.002, 0.002)

    ribbon = part("ribbon", "accent")
    G.box(ribbon, -0.011, 0.011, 0.008, 0.030, -0.003, 0.003)

    disc = part("disc", "brass")
    G.tubez(disc, -0.005, 0.005, 0.000, 0.040, 0.018, 0.018, segments=12)
    return [ring, ribbon, disc]


def charm_shell():
    """One spare cartridge hanging from the ring, brass case and copper tip."""
    ring = part("ring", "brass")
    G.box(ring, -0.006, 0.006, 0.000, 0.004, -0.002, 0.002)

    case = part("case", "brass")
    G.loft(case, 1, [(0.004, circle(0.008)), (0.040, circle(0.008))])
    G.loft(case, 1, [(0.004, circle(0.0095)), (0.012, circle(0.0095))])

    tip = part("tip", "copper")
    G.loft(tip, 1, [(0.040, circle(0.008)), (0.050, circle(0.004)), (0.055, circle(0.0015))])
    return [ring, case, tip]


# ------------------------------------------------------------------- paint


def paint_chip(material, blotches=()):
    """A flat paint chip, about the size of the painted panel."""
    chip = part("chip", material)
    G.box(chip, -0.040, 0.040, -0.010, 0.038, -0.006, 0.006)
    G.box(chip, -0.036, 0.036, 0.038, 0.040, -0.005, 0.005)

    if blotches:
        detail = part("blotch", material)
        for x0, x1, z0, z1 in blotches:
            G.box(detail, x0, x1, 0.040, 0.042, z0, z1)
        return [chip, detail]
    return [chip]


# --------------------------------------------------- dedicated slot shapes

def bayonet_blade():
    """Rail clamp, a cross guard and a long forward blade."""
    clamp = part("clamp", "anodised")
    G.box(clamp, -0.030, 0.035, -0.014, 0.000, -0.018, 0.018)
    G.box(clamp, -0.022, 0.027, -0.020, -0.014, -0.014, 0.014)

    guard = part("guard", "steel")
    G.box(guard, 0.025, 0.045, -0.075, -0.010, -0.030, 0.030)

    blade = part("blade", "steel")
    G.box(blade, 0.045, 0.285, -0.058, -0.038, -0.004, 0.004)
    G.box(blade, 0.285, 0.305, -0.054, -0.042, -0.003, 0.003)

    fuller = part("fuller", "accent")
    G.box(fuller, 0.055, 0.260, -0.051, -0.045, -0.0045, 0.0045)
    return [clamp, guard, blade, fuller]


def grenade_launcher_m203():
    """Under-barrel launcher: tube, muzzle ring, rail clamp and fore grip."""
    clamp = part("clamp", "anodised")
    G.box(clamp, 0.025, 0.115, -0.014, 0.000, -0.018, 0.018)
    G.box(clamp, 0.033, 0.107, -0.020, -0.014, -0.014, 0.014)

    tube = part("tube", "anodised")
    G.tube(tube, 0.000, 0.230, -0.038, 0.0, 0.026, 0.024, segments=12)

    ring = part("ring", "steel")
    G.tube(ring, 0.220, 0.238, -0.038, 0.0, 0.028, 0.028, segments=12)

    grip = part("grip", "polymer")
    G.box(grip, 0.020, 0.055, -0.115, -0.050, -0.015, 0.015)
    G.box(grip, 0.018, 0.057, -0.082, -0.072, -0.017, 0.017)

    guard = part("guard", "accent")
    G.box(guard, 0.060, 0.100, -0.078, -0.072, -0.010, 0.010)
    G.box(guard, 0.094, 0.100, -0.072, -0.056, -0.010, 0.010)
    return [clamp, tube, ring, grip, guard]


# -------------------------------------------------------------------- main

MODELS = [
    ("barrel.match", barrel_match),
    ("optic.micro", optic_micro),
    ("magazine.belt", magazine_belt),
    ("stock.skeleton", stock_skeleton),
    ("charm.paracord", charm_paracord),
    ("charm.dogtag", charm_dogtag),
    ("charm.medal", charm_medal),
    ("charm.shell", charm_shell),
    # Two raised bands, so the ranger chip is not just another green square.
    ("paint.ranger", lambda: paint_chip("ranger", [(-0.024, -0.016, -0.005, 0.005),
                                                  (0.006, 0.014, -0.005, 0.005)])),
    ("paint.desert", lambda: paint_chip("desert", [(-0.030, 0.030, -0.003, 0.003)])),
    ("paint.night", lambda: paint_chip("night", [(-0.018, -0.008, -0.005, 0.005),
                                                 (0.008, 0.018, -0.005, 0.005)])),
    ("paint.rust", lambda: paint_chip("rust", [(-0.030, -0.012, -0.003, 0.004),
                                               (0.000, 0.014, -0.004, 0.002),
                                               (0.020, 0.034, -0.002, 0.005)])),
    ("bayonet.blade", bayonet_blade),
    ("grenade_launcher.m203", grenade_launcher_m203),
]


def main():
    written = []
    for item_id, builder in MODELS:
        parts = builder()
        path = os.path.join(OUT, item_id + ".glb")
        size = G.write_glb(path, parts)
        triangles = sum(piece.triangles() for piece in parts)
        written.append((item_id, size, triangles, len(parts)))
    for item_id, size, triangles, pieces in written:
        print(f"{item_id:20s} {size:6d} bytes {triangles:4d} triangles {pieces} pieces")


if __name__ == "__main__":
    main()
