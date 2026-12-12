"""One-shot: rewrite the loadout editor section of docs/ATTACHMENTS_MOD.md.

The section between "### Loadout editor" and "**Compare.**" describes the
attachment screen. It is replaced whole, so the old stand-in gun text and the
old page sizes cannot survive beside the new ones. The workflow
.github/workflows/models.yml runs this once and deletes it.
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOC = ROOT / "docs" / "ATTACHMENTS_MOD.md"

START = "### Loadout editor"
END = "**Compare.**"

NEW = """### Loadout editor

`tools/bolt-on-gui/bolt-on-3d.html` is the attachment screen. It shows a
stand-in rifle in the middle of the page with a plus sign on each of the nine
mounts. Click a plus sign, pick a part and the part appears on the gun. Drag to
turn the gun, scroll or use the zoom buttons to change the view. Keyboard and
mouse both work. The file is one page with the CSS, the scripts, the catalogue,
the 47 part models, the three rifles and 47 small pictures inside, so it opens
from `file://` with no server. It is 1,952,115 bytes.

The rifle is a stand-in: the repo still has no real gun meshes. The three rifles
are our own models in `assets/models/guns/`, built by
`tools/bolt-on-models/build_guns.py` in plain Python, with no Blender and no
game asset: a short carbine, a standard rifle and a long marksman rifle. Each
has a stock, a pistol grip, a magazine well, a handguard with a top rail, a
barrel, a muzzle thread and a receiver with an ejection port. The three files
and their mount table are 298,227 bytes together. `index.json` gives the mount
offset and rotation for all nine slots on each rifle, and a small switch over
the gun picks which rifle is shown; the parts re-seat when it changes.

The parts on the rifle are the real `.glb` models from `assets/models/`, placed
by a hand-written `.glb` parser and a WebGL 1 renderer in `viewer.js`. The rifle
drops its own barrel, stock and magazine when those parts are fitted, and the
muzzle mount follows the fitted barrel. The view is a dark studio: a soft key
light, a rim light, a gradient background and a soft shadow under the gun.

`tools/bolt-on-gui/bolt-on-editor.html` is the plain one-file version, for a
browser without WebGL or when one file must stay small. It is 173,965 bytes and
has no 3D view; every part still fits from the slot list.

Both pages keep the stat sheet, the fit rules, the two conflicts, the storage of
the last loadout and the export to `config.toml`.

"""


def main():
    text = DOC.read_text(encoding="utf-8")
    if START not in text or END not in text:
        raise SystemExit("patch_gui: the loadout editor section is not where it was")
    start = text.index(START)
    end = text.index(END, start)
    if end <= start:
        raise SystemExit("patch_gui: the section ends before it starts")
    old = text[start:end]
    if "build_guns.py" in old:
        print("patch_gui: the section already describes the three rifles")
        return 0
    if "stand-in rifle" not in old:
        raise SystemExit("patch_gui: the section does not look like the old one")
    DOC.write_text(text[:start] + NEW + text[end:], encoding="utf-8")
    print(f"patch_gui: rewrote {len(old)} bytes of the loadout editor section")
    return 0


if __name__ == "__main__":
    sys.exit(main())
