# Bolt-On loadout editor

A loadout editor for the Bolt-On mod. It runs in a browser from `file://`, with
no server, no build step and no network.

**It is not the in-game menu.** The primary BBC-mods plugin has its own F1
attachment editor inside LarpCity. This browser editor runs from disk and
writes the same `config.toml` the plugin reads. The legacy LarpHook package
(`main.lua`) could not draw or click inside LarpCity, so this editor was its
working substitute.

## Use it

1. Open `bolt-on-3d.html` in a browser. It is one file with the CSS, the
   scripts, the catalogue and the 59 models inside, so it needs no server.
   `index.html` is the source page; run `node build-3d.js` to rebuild it, or
   `node build.js` for the plain version.
2. Click the plus sign on a mount, then pick a part. Hover or focus a part to
   see its gain and loss beside the current values. A fitted part can take a
   finish from the list under it; a finish changes no stat, price or rule.
3. Give the build a name and press **Save build**. The list under the gun keeps
   it in the browser. **Copy build list** and **Read in** move the whole list to
   another browser as plain text.
4. Read the sheet. Green is a gain, red is a loss, and the last line is the net
   change against the stock gun.
5. Press **Export config.toml** and put the file at
   `Larp\mods\BoltOn\config.toml` for the BBC-mods plugin (or at
   `Larp\mods\LarpHook\packages\larp.bolt-on\config.toml` for the legacy
   LarpHook package). The file carries the finish on each part in a `[finishes]`
   table, which the mod ignores.
6. Start the game. The mod logs the plan and the change lines.

The editor remembers your loadout in `localStorage`. **Reset** clears every
slot. **Copy summary** copies the same lines the mod logs.

## Files

| File | What it is |
|---|---|
| `bolt-on-3d.html` | The attachment screen: the rifle, the parts, a plus sign per mount and the saved build list. Built by `build-3d.js`, 661,949 bytes. |
| `bolt-on-editor.html` | The plain one-file version, no 3D and no build list. Built by `build.js`, 306,188 bytes. |
| `guide.html` | The player guide: the ten mounts, prices, saved builds, paints, the gallery and a row for every part. One file, no script, no external link. Built by `build-guide.js`, 405,217 bytes. |
| `guide.src.html` | The guide source: the text, the styles and the markers the builder fills. |
| `build-guide.js` | Builds `guide.html` from `guide.src.html`, the catalogue, the picture sheet, the starter builds and the gallery pictures. |
| `shots.js` | Opens `bolt-on-3d.html` in a headless Chrome once per starter build and writes the gallery pictures and `shots/guide/index.json`. Needs a Chrome or Chromium; set `BOLT_ON_CHROME` to say which one. |
| `cdp.js` | A small Chrome DevTools client: finds a Chrome, starts it headless and talks to one tab over a WebSocket. No dependency. Used by `shots.js`, `measure-load.js` and `test-load.js`. |
| `load-probe.js` | The probe `measure-load.js` puts into a page before it loads: it records first paint, the part list, the first mesh draw, the picture sheet and when the page is free. It only reads. |
| `measure-load.js` | Opens the built page from disk in a headless Chrome, slows the processor down, runs it a few times and prints the median of each stage. `--runs`, `--throttle`, and `BOLT_ON_SAMPLES=1` for every run. |
| `test-load.js` | Opens the page from `file://` in a headless Chrome: one rifle decoded for the first screen, the switch decodes the next one, a fitted part is decoded when it fits, and the rows show their picture. Skips with exit 0 when there is no Chrome. |
| `test-guide.js` | Checks the built guide: the size budget, no external link and no script, a row for every part, the stamp against `mod.toml`, and one picture per starter build. |
| `synth.js` | Makes a shot in the page from a gun's measured numbers: four bands of seeded noise and a room tail, set by measuring the clip and correcting it. The same seed gives the same samples in Node and in the browser. No audio file. `docs/GUIDE.md#sounds` has the recipe. |
| `guns.js` | Reads `assets/guns/guns.json`, checks it, works out each class's sound fallback, and writes the `GUNS` block for legacy `main.lua`. Node only. |
| `test-fit.js` | The gun registry and the fit rule: every class, the launcher, revolver, shotgun, stun and thrown cases, family calls unchanged, the rifle builds planned the same on a rifle gun, the sound rule, and the parity fixture. `--write` writes `fit-fixture.json` again. No browser. |
| `fit-fixture.json` | Every part on every gun and family, and every derived sound, written from `logic.js`. The Rust test runs legacy `main.lua` against it, so the Lua mod and the editor agree. |
| `test-sounds.js` | Works the sounds in a headless Chrome: twelve rows, the case worked out from the parts and marked, Fire playing its takes in turn, the gun list changing the shot and removing parts the gun refuses, the page making the same samples as Node, the volume, the mute, the override and the gun surviving a reload, no network, the page budget, and no sound block. Skips with exit 0 when there is no Chrome. |
| `models.js` | Makes the small copy of a part model the page carries: no attribute the viewer does not read, positions as int16 with one scale and one offset on the node, one packed view per accessor. `build-3d.js` runs it on every part and rifle; `test-models.js` checks the result. |
| `pack.js` | Strips a page's own code and style sheet: comments and spare space go, names and order stay. Only the built page is stripped; the source files keep both. |
| `test-models.js` | Compares the small copy of all 62 models against the files on disk: same triangles, normals and colours, box within 0.1 mm, and every block in the page no bigger than its file. No browser. |
| `share.js` | A build as one short text code, and back: a version, a checksum, the gun, the stance, the magazine, one entry per mount with its finish, the sound and the name. Node and the page both use it. |
| `test-share.js` | Sends every starter build and a full 9-slot build out as a code and back, compares the `config.toml` of both, refuses an old code, a bad checksum, junk, an empty paste and a missing part with one sentence each, and in a headless Chrome proves a pasted code shows before it loads and changes nothing until the second press. Writes a picture of the share panel at 1024×768 and 390×844 to `shots/share/`. Skips the page half with exit 0 when there is no Chrome. |
| `test-touch.js` | Puts a touch screen on a headless Chrome and works the page with a finger: drag turns, pinch zooms, a tap is not a drag, a tap on a mount opens it, a tap on a part row fits it, a drag scrolls nothing, and the part list slides up from the bottom. Opens the page at 1024×768, 820×1180 and 390×844, checks that nothing goes sideways, and writes one picture per size to `shots/sizes/`. Skips with exit 0 when there is no Chrome. |
| `build-info.js` | The version from `mod.toml` and the build day from `build-date.txt`, written into the corner of every page. |
| `build-date.txt` | One `YYYY-MM-DD` line: the day the pages were last built. |
| `bolt-on-3d.html` source | `index.html` plus `viewer.js` and the models; `build-3d.js` also writes the models in. |
| `viewer.js` | Hand-written `.glb` parser and WebGL 1 renderer: the dark studio, the shadow, the three rifles and the mount points. |
| `build-3d.js` | Builds `bolt-on-3d.html` from `index.html`, `style.css`, the scripts, the 59 part models and the three rifles. |
| `test-viewer.js` | Parses every part model and the three rifles, and checks each one and every mount. |
| `finishes.js` | The five built-in finishes: a colour, a shader pattern and a shine value. No image file. |
| `builds.js` | The saved build list: the store, the text form, the checks and the `config.toml` reader. |
| `test-builds.js` | Saves, loads, renames and deletes builds, moves them through the text form, refuses broken texts, and proves a finish changes no stat. |
| `build.js` | Inlines `style.css`, `logic.js`, `app.js` and the part pictures into `bolt-on-editor.html`. |
| `icons.js` | Reads `assets/models/icons/parts.png` and `index.json` and writes the sheet into a page. Node only, so it is not shipped. |
| `test-icons.js` | Checks the picture sheet: a rectangle for all 59 parts, no two the same, under 200 KB, the same bytes on a rebuild, and a picture in every part row of both pages. |
| `index.html` | The source page. It also carries a copy of the catalogue and of the gun registry, because a browser cannot read a local JSON file from `file://`. |
| `catalogue.json` | The catalogue source. The native plugin catalogue and legacy `main.lua` are kept in step with it. This is the file to edit. |
| `embed.js` | Copies `catalogue.json` into `index.html`, and the gun registry (`assets/guns/guns.json`) into `index.html` and legacy `main.lua`. Run it after every catalogue or registry change. |
| `logic.js` | The stat maths. Same rules as the mod: percent effects add to stock 100, zoom and pen are absolute, a stance adds the conditional effects. |
| `app.js` | Page wiring: mounts, pickers, part pictures, the selected part card, the slide-over parts sheet, compare column, sheet, storage, export. |
| `style.css` | Dark theme, readable at 360 px, visible focus rings. The desktop layout above 1200 px wide; at 1200 px and below the parts move into a slide-over sheet with two rows of slot tabs and 40 px buttons. |
| `verify.js` | Checks the catalogue against legacy `main.lua` and the page. |
| `test-logic.js` | Checks the maths against the mod's shipped example. |

## Checks

Run these from this folder in Windows PowerShell, or in any shell on Linux.

```text
node embed.js                    # after a catalogue or gun registry change
node test-fit.js --write         # after a fit or registry change: writes fit-fixture.json
node ../bolt-on-models/build_icons.js  # after a model change: redraws the pictures
node build.js         # rebuild bolt-on-editor.html
node build-3d.js      # rebuild bolt-on-3d.html with the models
node shots.js         # redraw shots/guide/ from the real screen (needs Chrome or Edge)
node build-guide.js   # rebuild guide.html
cargo test --test bolt_on the_gui_catalogue_matches_the_mod
node verify.js        # 59 items, prices, effects, tags, conflicts, no network
node test-fit.js      # 63 guns, 10 classes, family calls unchanged, the parity fixture
node test-logic.js    # shipped rifle gives 93/60/92/91/117/112/28/150/79/1.20/1, compare 192 cases
node test-builds.js   # save, load, rename, delete, text round trip, 16 broken texts refused
node test-viewer.js   # 59 models, 16,016 triangles; 3 rifles, 5,844 triangles, 291 KB
node test-icons.js    # 59 rectangles, no two shared, under 200 KB, same bytes on a rebuild
node test-guide.js    # the guide is under budget, has no external link, names every part
node test-load.js     # opens the real page from file:// and works it (needs Chrome or Edge)
node test-touch.js    # a finger on the page, and three screen sizes (needs Chrome or Edge)
node test-sounds.js   # the derived shot, Fire, the gun list, the settings and the budget (needs Chrome or Edge)
node test-share.js    # a build out as one code and back, and the code boxes (needs Chrome or Edge)
node test-models.js   # the small models in the page draw what the files draw
node test-sound-bands.js  # the twelve shot clips and 828 synthesised ones, by band share, centroid and decay
node measure-load.js  # time to a usable screen, 5 runs, 4x slower processor
```

For the uncut full-model page in Windows PowerShell:

```powershell
$env:BOLT_ON_FULL = "1"
node build-3d.js
Remove-Item Env:BOLT_ON_FULL
```

On Linux or macOS, set the environment variable `BOLT_ON_FULL` to `1` for that
one command instead.

`cdp.js` finds Chrome, Edge or Chromium on Windows, Linux and macOS, including
the usual install folders and `PATH`, without calling `which`. Set
`BOLT_ON_CHROME` to choose a browser yourself:

```powershell
$env:BOLT_ON_CHROME = "C:\Program Files\Google\Chrome\Application\chrome.exe"
node test-load.js
```

`measure-load.js` needs a browser too. `docs/GUIDE.md#offline-editor-and-load-times` has the numbers and
what they mean.

`verify.js` reads the legacy `main.lua` at the repo root and compares every
`add(...)` call with `catalogue.json`. It also fails when `index.html` holds a stale copy of the
catalogue, when a slot has no family list, or when the page loads anything from
the network.

## Limits

- Fit is a rule check, not a model check. The editor says a part fits when the
  mod's family table says so. The parts are the real `.glb` files. The three
  rifles are our own stand-in models in `assets/models/guns/`, built by
  `tools/bolt-on-models/build_guns.py`; the repo still has no real gun meshes.
- Every part is bought on its own. There are no bundles and no locks.
- The editor plans aim stance by default. The stance selector shows what the
  mod's planner would do for hip and braced; the mod's `config.toml` path always
  uses aim, so keep the selector on **Aim** for an exported file.
- No save file and no game memory is touched. The legacy Lua path still returns
  `UNSUPPORTED` when it tries to apply a loadout; the BBC-mods plugin applies
  attachments in game.

## Export format

```toml
# Bolt-On loadout. Written by tools/bolt-on-gui.
family = "rifle"
rounds = 30

[items]
muzzle = "muzzle.suppressor"
barrel = "barrel.long"
```

Slots you leave on stock are left out, so the game keeps the stock part.
