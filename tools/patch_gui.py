"""One-shot: bring index.html, the three READMEs and the design doc up to date
with saved builds and finishes.

The workflow .github/workflows/models.yml runs this once and deletes it. Every
patch is guarded, so running it twice is harmless.
"""

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
GUI = ROOT / "tools" / "bolt-on-gui"

PARTS_HINT = (
    '    <p class="hint">Buy any part on its own. No bundles, nothing locked. '
    "A mount left on stock changes nothing.</p>\n"
)

FINISH_BAR = """    <div class="finish-bar">
      <p class="hint">A finish is a look. It changes no stat, price or rule.</p>
      <div class="finish-actions">
        <label class="field">
          <span>Finish for all</span>
          <select id="finish-all-pick"></select>
        </label>
        <button id="finish-all" class="ghost small" type="button">Same finish on all</button>
        <button id="finish-reset" class="ghost small" type="button">Reset finishes</button>
      </div>
    </div>
"""

DOC_ANCHOR = (
    "Both pages keep the stat sheet, the fit rules, the two conflicts, the storage of\n"
    "the last loadout and the export to `config.toml`.\n"
)

DOC_ADDED = """
**Saved builds.** The 3D screen keeps a build list in the browser's own storage
(`bolt-on-builds-v1`): save the current build under a name, load it, rename it
and delete it. Each row shows the gun, the number of parts and the build price.
**Copy build list** writes the whole list as plain JSON text and **Read in**
reads it back, so a build moves to another browser by copy and paste. Reading is
strict: one bad build refuses the whole text with one line and the saved list is
left alone. `builds.js` holds the store, the text form and the checks, and
`test-builds.js` covers them.

**Finishes.** A fitted part can take one of five built-in finishes: matte black,
tan, olive, brushed metal and two-tone camo. `finishes.js` holds a colour, a
shader pattern and a shine value for each, and the patterns are drawn in the
fragment shader, so there is no image file. A finish applies to one part, and
**Same finish on all** and **Reset finishes** cover the whole build. A finish is
a look only: it changes no stat, no price and no fit rule. The export carries a
`[finishes]` table so a build reads back the same; the mod ignores that table.
"""

CHANGELOG_OLD = (
    "- `test-viewer.js` checks the three rifles: the part count and the triangle\n"
    "  count stay in a band, each rifle has a body, barrel, stock and magazine\n"
    "  group, and every rifle reports a mount for all nine slots."
)

CHANGELOG_NEW = CHANGELOG_OLD + """
- Saved builds. The 3D screen keeps a build list in the browser's own storage:
  save the current build under a name, load it, rename it and delete it. Each
  row shows the gun, the number of parts and the build price. One button copies
  the whole list as plain text and one reads it back in, so a build can move to
  another browser by copy and paste. A broken or unknown build is refused with
  one line and the saved list is left alone.
- Finishes. A part can take one of five built-in finishes: matte black, tan,
  olive, brushed metal and two-tone camo. The colours and the patterns are made
  in code, with no image file. A finish applies to one part, and there is a
  "same finish on all" button and a reset. A finish changes no stat, price or
  rule, and the screen says so.
- The `config.toml` export carries a `[finishes]` table, so a build reads back
  the same. The mod ignores that table.
- `test-builds.js` checks the build list: save, load, rename, delete, the text
  round trip, 16 broken texts refused with the saved list unchanged, a finish
  that changes no stat, price or rule, and the export read back in."""

README_STEPS_OLD = (
    "3. The small switch over the gun picks the stand-in rifle: carbine, rifle or\n"
    "   marksman. Every fitted part re-seats on the rifle you pick.\n"
    "4. Hover or focus a part to see its gain and loss beside the current values in\n"
    "   the sheet. A part is bought on its own: no bundles, nothing locked.\n"
    "5. Press **Export config.toml** and put the file at\n"
    "   `Larp\\mods\\LarpHook\\packages\\larp.bolt-on\\config.toml`."
)

README_STEPS_NEW = """3. The small switch over the gun picks the stand-in rifle: carbine, rifle or
   marksman. Every fitted part re-seats on the rifle you pick.
4. Hover or focus a part to see its gain and loss beside the current values in
   the sheet. A part is bought on its own: no bundles, nothing locked.
5. Give the build a name and press **Save build**. The list under the gun keeps
   it in the browser, so it is there after a reload. **Load** puts it back,
   **Delete** removes it, and you rename a build by typing in its name.
   **Copy build list** and **Read in** move every build to another browser as
   plain text. A broken text is refused with one line and nothing is lost.
6. A fitted part can take a finish: matte black, tan, olive, brushed metal or
   two-tone camo. The colours and the patterns are made in code, so there is no
   image file. A finish is a look only: it changes no stat, price or rule.
7. Press **Export config.toml** and put the file at
   `Larp\\mods\\LarpHook\\packages\\larp.bolt-on\\config.toml`. The file carries the
   finish on each part in a `[finishes]` table, which the mod ignores."""

README_CHECKS_OLD = (
    "cargo test\n"
    "node tools/bolt-on-gui/verify.js\n"
    "node tools/bolt-on-gui/test-logic.js\n"
    "node tools/bolt-on-gui/test-viewer.js"
)

README_CHECKS_NEW = (
    "cargo test\n"
    "node tools/bolt-on-gui/verify.js\n"
    "node tools/bolt-on-gui/test-logic.js\n"
    "node tools/bolt-on-gui/test-builds.js\n"
    "node tools/bolt-on-gui/test-viewer.js"
)

README_TAIL_OLD = (
    "and `test-viewer.js` parses all 47 `.glb` models and the three rifles, and\n"
    "checks every mount on every rifle."
)

README_TAIL_NEW = (
    "and `test-viewer.js` parses all 47 `.glb` models and the three rifles, and\n"
    "checks every mount on every rifle. `test-builds.js` saves, loads, renames and\n"
    "deletes builds, moves them through the text form, refuses 16 broken texts with\n"
    "the saved list unchanged, and proves that a finish changes no stat, price or\n"
    "rule."
)

GUI_ROWS_OLD = (
    "| `bolt-on-3d.html` | The attachment screen: the rifle, the parts and a plus sign per mount. "
    "Built by `build-3d.js`, 1,952,115 bytes. |\n"
    "| `bolt-on-editor.html` | The plain one-file version, no 3D. Built by `build.js`, 173,965 bytes. |"
)

GUI_ROWS_NEW = (
    "| `bolt-on-3d.html` | The attachment screen: the rifle, the parts, a plus sign per mount and "
    "the saved build list. Built by `build-3d.js`, 1,982,314 bytes. |\n"
    "| `bolt-on-editor.html` | The plain one-file version, no 3D and no build list. "
    "Built by `build.js`, 201,080 bytes. |"
)

GUI_FILES_OLD = (
    "| `test-viewer.js` | Parses every part model and the three rifles, and checks each one "
    "and every mount. |"
)

GUI_FILES_NEW = (
    "| `test-viewer.js` | Parses every part model and the three rifles, and checks each one "
    "and every mount. |\n"
    "| `finishes.js` | The five built-in finishes: a colour, a shader pattern and a shine value. "
    "No image file. |\n"
    "| `builds.js` | The saved build list: the store, the text form, the checks and the "
    "`config.toml` reader. |\n"
    "| `test-builds.js` | Saves, loads, renames and deletes builds, moves them through the text "
    "form, refuses broken texts, and proves a finish changes no stat. |"
)

GUI_CHECKS_OLD = (
    "node test-logic.js    # shipped rifle gives 93/60/92/91/117/112/28/150/79/1.20/1, "
    "compare 149 cases\n"
    "node test-viewer.js   # 47 models, 14,888 triangles; 3 rifles, 5,844 triangles, 291 KB"
)

GUI_CHECKS_NEW = (
    "node test-logic.js    # shipped rifle gives 93/60/92/91/117/112/28/150/79/1.20/1, "
    "compare 149 cases\n"
    "node test-builds.js   # save, load, rename, delete, text round trip, 16 broken texts refused\n"
    "node test-viewer.js   # 47 models, 14,888 triangles; 3 rifles, 5,844 triangles, 291 KB"
)

GUI_USE_OLD = (
    "2. Click the plus sign on a mount, then pick a part. Hover or focus a part to\n"
    "   see its gain and loss beside the current values."
)

GUI_USE_NEW = """2. Click the plus sign on a mount, then pick a part. Hover or focus a part to
   see its gain and loss beside the current values. A fitted part can take a
   finish from the list under it; a finish changes no stat, price or rule.
3. Give the build a name and press **Save build**. The list under the gun keeps
   it in the browser. **Copy build list** and **Read in** move the whole list to
   another browser as plain text."""

GUI_USE_TAIL_OLD = (
    "3. Read the sheet. Green is a gain, red is a loss, and the last line is the net\n"
    "   change against the stock gun.\n"
    "4. Press **Export config.toml** and put the file at\n"
    "   `Larp\\mods\\LarpHook\\packages\\bolt-on\\config.toml`.\n"
    "5. Start the game. The mod logs the plan and the change lines."
)

GUI_USE_TAIL_NEW = (
    "4. Read the sheet. Green is a gain, red is a loss, and the last line is the net\n"
    "   change against the stock gun.\n"
    "5. Press **Export config.toml** and put the file at\n"
    "   `Larp\\mods\\LarpHook\\packages\\bolt-on\\config.toml`. The file carries the\n"
    "   finish on each part in a `[finishes]` table, which the mod ignores.\n"
    "6. Start the game. The mod logs the plan and the change lines."
)


def pairs():
    """Every patch, in order: file, the old text, the new text, a guard word."""
    return [
        (
            GUI / "index.html",
            PARTS_HINT,
            PARTS_HINT + FINISH_BAR,
            'class="finish-bar"',
        ),
        (
            GUI / "index.html",
            '<script src="logic.js"></script>\n<script src="app.js"></script>',
            '<script src="logic.js"></script>\n'
            '<script src="finishes.js"></script>\n'
            '<script src="builds.js"></script>\n'
            '<script src="app.js"></script>',
            '<script src="finishes.js"></script>',
        ),
        (ROOT / "docs" / "ATTACHMENTS_MOD.md", DOC_ANCHOR, DOC_ANCHOR + DOC_ADDED, "**Saved builds.**"),
        (ROOT / "CHANGELOG.md", CHANGELOG_OLD, CHANGELOG_NEW, "Saved builds. The 3D screen keeps"),
        (ROOT / "README.md", README_STEPS_OLD, README_STEPS_NEW, "**Save build**"),
        (ROOT / "README.md", README_CHECKS_OLD, README_CHECKS_NEW, "test-builds.js"),
        (ROOT / "README.md", README_TAIL_OLD, README_TAIL_NEW, "refuses 16 broken texts"),
        (GUI / "README.md", GUI_ROWS_OLD, GUI_ROWS_NEW, "and the saved build list"),
        (GUI / "README.md", GUI_FILES_OLD, GUI_FILES_NEW, "| `finishes.js` |"),
        (GUI / "README.md", GUI_CHECKS_OLD, GUI_CHECKS_NEW, "node test-builds.js"),
        (GUI / "README.md", GUI_USE_OLD, GUI_USE_NEW, "**Save build**"),
        (GUI / "README.md", GUI_USE_TAIL_OLD, GUI_USE_TAIL_NEW, "5. Press **Export config.toml**"),
    ]


def main():
    texts = {}
    changed = 0
    for path, old, new, guard in pairs():
        if path not in texts:
            texts[path] = path.read_text(encoding="utf-8")
        text = texts[path]
        if guard in text:
            continue
        if old not in text:
            raise SystemExit("patch_gui: " + str(path.relative_to(ROOT)) + " is not where it was")
        texts[path] = text.replace(old, new, 1)
        changed += 1
    for path, text in texts.items():
        path.write_text(text, encoding="utf-8")
    # The doc page sizes come from the build, so they are patched separately.
    doc = ROOT / "docs" / "ATTACHMENTS_MOD.md"
    text = doc.read_text(encoding="utf-8")
    for old_size, new_size in [
        ("1,952,115 bytes", "1,982,314 bytes"),
        ("173,965 bytes", "201,080 bytes"),
    ]:
        text = text.replace(old_size, new_size)
    doc.write_text(text, encoding="utf-8")
    print("patch_gui: applied " + str(changed) + " patches")
    return 0


if __name__ == "__main__":
    sys.exit(main())
