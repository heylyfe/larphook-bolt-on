# Bolt-On

A gun-attachments mod for LarpCity, made for the LarpHook loader.

It adds 59 parts in 9 slots: muzzle, barrel, optic, underbarrel, magazine,
stock, ammo, charm and paint. Each part changes the gun's stats and gives
something back. The mod writes its plan, one line per part and the net change
against the stock gun into the LarpHook log.

The mod is Lua and runs in the LarpHook sandbox. The weapon applier is not
built: `BoltOn.apply` returns `UNSUPPORTED` until the game gives a verified
weapon interface.

It registers one "Customize" interaction prompt through `Larp.UI.prompt`, at
2.5 m, next to the game's NPC talk prompt. `BoltOn.fire` asks `Larp.Audio` for
the shot sound that matches the fitted parts. A refused permission or
capability is not an error: the mod stays quiet and carries on.

Neither the prompt nor the sound can be seen or heard until the game gives the
loader a draw hook and an audio hook. Both backends record the call and do
nothing else today, and the mod never pretends to draw or play.

The package ships a model for every item, 59 files in `assets/models/`, named
after the item id. `assets/models/index.json` lists each id and its file. The
mod reads the index and every model at start through `Larp.Assets`, then logs
one line: how many models, the total bytes and any that failed. Nothing draws
them: the loader has no model or render API, so the parts are read, not shown.
A broken or empty index logs one line and the mod starts with no models. A
missing or refused model is counted in the summary line and the rest still
load.

## What is here

| Path | What it is |
|---|---|
| `main.lua` | The whole mod: catalogue, fit rules, planner, storage, apply and revert |
| `mod.toml` | The manifest the loader reads |
| `config.toml` | The shipped rifle loadout |
| `assets/models/` | One `.glb` per item and `index.json`, read at start and logged |
| `assets/models/guns/` | Three stand-in rifles and their mount table, drawn by the attachment screen |
| `docs/ATTACHMENTS_MOD.md` | Design, phases, exact numbers, test table |
| `docs/ASSET_GAPS.md` | Why the parts cannot show in the game yet, and the smallest loader change that unblocks it |
| `docs/SOUNDS.md` | Every muzzle and barrel part, the sound it picks and why |
| `tools/pack.sh` | Builds the package and prints its size and sha256 |
| `CHANGELOG.md` | What changed in each version |
| `assets/sounds/` | Twelve shot sounds and `index.json`, made by `tools/make_sounds.py`; `BoltOn.fire` asks the loader for one |
| `tools/bolt-on-gui` | The attachment screen: one 3D page and one plain page |
| `tools/bolt-on-models` | The Blender builder for the parts, the rifle builder, the models and the renders |
| `tests/bolt_on.rs` | The mod's tests, run with `cargo test` |

## Install

1. Download `larp.bolt-on-1.2.2.larpmod` from the
   [v1.2.2 release](https://github.com/heylyfe/larphook-bolt-on/releases/tag/v1.2.2).
   To make the same file yourself, run `sh tools/pack.sh` (see "The package").
2. Install LarpHook in LarpCity, so `Larp\mods\LarpHook.dll` exists.
3. Install the package with the loader's CLI:

   ```text
   larphook-cli --root "C:\path\to\Larp" mods install larp.bolt-on-1.2.2.larpmod
   ```

   Without the CLI, unzip the file into
   `Larp\mods\LarpHook\packages\larp.bolt-on`.
4. Start the game with `run --execute`. The log shows
   `catalogue 59 items in 9 slots` and one line such as
   `model assets: 59 models, 1102716 bytes, 0 failed`.
5. To remove it, delete the `larp.bolt-on` folder. It changes no save file.

The package holds `main.lua`, `mod.toml`, `config.toml`, `assets/models/` and
`assets/sounds/`. It has no editor. It needs a loader with `Larp.Assets`
(loader commit `c1c8fae` or later), and it asks for `"ui.prompts" = true` and
`audio = true` in `mod.toml`. A loader without them refuses those two calls
with `PERMISSION_DENIED` or `UNSUPPORTED`, and the mod still loads and plans.

## Build it yourself

### The attachment screen

1. Open `tools/bolt-on-gui/bolt-on-3d.html` in a browser. It is one file of
   693,459 bytes and needs no server. It opens straight from disk. The layout
   and the part list are there at once and a small line says the gun is being
   drawn; the gun follows, and the other rifles and the part pictures are read
   when they are first needed. `docs/LOADING.md` has the numbers.
2. The gun sits in the middle. Click the plus sign on a mount, pick a part and
   the part appears on the gun. Every part in the list shows a small picture of
   itself beside its name, and the picture of the part you picked sits in the
   left panel. Drag to turn, scroll to zoom.
3. The small switch over the gun picks the stand-in rifle: carbine, rifle or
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
   `Larp\mods\LarpHook\packages\larp.bolt-on\config.toml`. The file carries the
   finish on each part in a `[finishes]` table, which the mod ignores.

`tools/bolt-on-gui/bolt-on-editor.html` is the plain version, 268,053 bytes,
with no 3D view. It fits every part from the slot list and keeps the same sheet,
compare button and export.

`tools/bolt-on-gui/guide.html` is the player guide: what Bolt-On is, the nine
mounts, how prices work, how to save a build and move it to another browser, how
paints and finishes work, a gallery of the three starter builds and a row for
every part with its picture, its price and what it changes. It is one file of
445,470 bytes, with no script and no external link. `shots.js` draws the gallery
pictures from the real attachment screen in a headless Chrome and writes them to
`shots/guide/`, and `build-guide.js` puts the page together.

Every page carries the package version and the build day in a corner, taken from
`mod.toml` and `tools/bolt-on-gui/build-date.txt`, so a screenshot always shows
which build it came from.

Both pages work on a tablet and in a small window. Above 1200 pixels wide the
screen is the desktop one: the gun, the parts under it and the sheet on the
right. At 1200 pixels and below the parts move into a slide-over sheet that a
**Parts** button opens and a tap on the dimmed screen closes, the slot tabs sit
in two rows, the saved builds and the finish controls stack, and every button is
at least 40 pixels tall. Nothing needs a hover.

The pictures are made at build time from the part models themselves:
`tools/bolt-on-models/build_icons.js` draws each of the 59 parts in a plain
three-quarter view into one sheet, `assets/models/icons/parts.png`, 111,972 bytes
for all 59, with `assets/models/icons/index.json` giving each part its rectangle.
The bytes are the same on every run.

After a catalogue change, run `node tools/bolt-on-gui/embed.js`, then
`node tools/bolt-on-gui/build.js` and `node tools/bolt-on-gui/build-3d.js`.

The part models are the real `.glb` files from `assets/models/`. The three
rifles are our own stand-in models in `assets/models/guns/`, built by
`tools/bolt-on-models/build_guns.py` in plain Python: a short carbine, a
standard rifle and a long marksman rifle. Each has a stock, a pistol grip, a
magazine well, a handguard with a top rail, a barrel, a muzzle thread and a
receiver with an ejection port. `assets/models/guns/index.json` gives the mount
offset and rotation for all nine slots on each rifle. The repo still has no real
gun meshes, so the fit stays geometric.

### The prices

The prices are lower in 1.2.0. A cheap part costs 25 to 150 and the strong ones
hurt a little: flash hider 30, red dot 150, laser 200, compensator 250, short
barrel 350, bipod 400, brake 400, extended magazine 450, long barrel 900, drum
1,200, suppressor 1,400, thermal scope 2,200. The shipped rifle build costs
3,900. `main.lua` holds the numbers; the editor's `catalogue.json`, the docs
and the tests copy them.

### The shot sounds

`assets/sounds/` holds twelve files made by `tools/make_sounds.py` (standard
library only, same bytes every run): three variants of each of four cases, a
plain shot, a suppressed shot, a compensated shot and a long-barrel shot. Each
file is 44.1 kHz mono 16-bit WAV under 200 KB. `assets/sounds/index.json` says
which part uses which sound; `docs/SOUNDS.md` gives the full table and the
reason for each one.

Every shot is three layers added together: a short mechanical click, a body of
filtered noise with a fast attack and a low thump, and a quiet room tail. The
suppressed shot is duller than the plain shot and its tail is longer. The
compensated shot is sharper and its tail is shorter. The long-barrel shot is
deeper.

`BoltOn.fire` reads the index and asks `Larp.Audio.play` for the next variant
of the case, at the default volume, so a burst of fire does not sound
identical. A suppressor or an oil can picks the suppressed case, a compensator
or a brake picks the compensated one, a long barrel has its own sound, and
every other part or no part at all keeps the plain shot. The mod never raises
the master volume. A refused permission, a `nil` answer or a
`nil, "UNSUPPORTED: ..."` answer means no request and no error: the mod stays
quiet.

**Nothing is heard yet.** The loader has no audio hook, so its only backend
records the request and plays nothing. The test
`every_sound_listed_exists_and_is_a_valid_wav` checks every file, the three
variants of each case and their length band, the test
`repeated_shots_cycle_through_the_variants` checks the rotation, and
`a_shot_is_requested_through_the_audio_host` checks the request itself.

To make them again:

```text
py -3 tools/make_sounds.py
```

The same script writes `assets/sounds/index.json`. The workflow
`.github/workflows/sounds.yml` runs it and commits the result, so a change to
the generator can be regenerated without a sound editor.

### The models

1. Install Blender 5.3.
2. Build the models and the sheet pictures:

   ```text
   "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python tools/bolt-on-models/build_models.py
   ```

3. Redraw the small pictures and rebuild the pages. The pictures are made in
   code from the models, so no Blender pass and no image file is involved:

   ```text
   node tools/bolt-on-models/build_icons.js
   node tools/bolt-on-gui/test-icons.js
   node tools/bolt-on-gui/build.js
   node tools/bolt-on-gui/build-3d.js
   ```

   `build_icons.js` writes `assets/models/icons/parts.png` and
   `assets/models/icons/index.json`. The bytes are the same on every run, so a
   rebuild with no model change leaves the sheet alone.

The models are primitives on proxy guns. This repository has no real gun
meshes, so the fit is geometric only.

### The package

Run:

```text
sh tools/pack.sh
```

It writes `dist/larp.bolt-on-1.2.2.larpmod` and prints its size and sha256. The
script copies `main.lua`, `mod.toml`, `config.toml`, `assets/models/` and
`assets/sounds/` into a folder named `bolt-on`, zips that folder with fixed
timestamps, and prints the hash of the result. Do not pack the repository root:
it holds `target/` and `tools/`, and the archive is then too large.

The workflow `.github/workflows/package.yml` runs the same script when a
release is published and attaches the file to it, so the release always has a
package to download.

## Known gaps

- The four cosmetic parts (`charm.brass-olive`, `charm.spent-case`,
  `paint.olive`, `paint.worn`) have no effect in the game. They change no stat
  and nothing draws them, so they are catalogued and priced but do nothing yet.
  They are listed here instead of being hidden.
- The "Customize" prompt is registered and its callback works, but no player
  sees it. `BoltOn.fire` asks for a sound, but no player hears it. Both wait for
  a game hook: a draw hook for the loader and an audio hook for the loader.

## Checks

```text
cargo test
node tools/bolt-on-gui/verify.js
node tools/bolt-on-gui/test-fit.js
node tools/bolt-on-gui/test-logic.js
node tools/bolt-on-gui/test-builds.js
node tools/bolt-on-gui/test-viewer.js
node tools/bolt-on-gui/test-icons.js
node tools/bolt-on-gui/test-guide.js
node tools/bolt-on-gui/test-touch.js
node tools/bolt-on-gui/test-sounds.js
node tools/bolt-on-gui/test-share.js
node tools/bolt-on-gui/test-models.js
```

The tests need no game and no loader. `every_part_agrees_with_the_editor_and_the_models`
compares all 59 items against the mod, the editor's catalogue and the model
index, checks the fit rules both ways for 54 family and slot pairs, checks both
conflicts, and fits every part on the shipped rifle one at a time: 2,040
comparisons, and no part that only one side knows. `test-logic.js` also proves
that the compare numbers equal the numbers after fitting the part (192 cases),
and `test-viewer.js` parses all 59 `.glb` models and the three rifles, and
checks every mount on every rifle. `test-builds.js` saves, loads, renames and
deletes builds, moves them through the text form, refuses 16 broken texts with
the saved list unchanged, and proves that a finish changes no stat, price or
rule. `test-icons.js` checks the picture sheet: all 59 parts have a rectangle,
no two share one, the sheet stays under 200 KB, a rebuild gives the same bytes,
and both built pages carry the sheet and draw a picture in every part row.
`test-guide.js` builds nothing: it reads `guide.html` and checks the size budget,
the absent external links, every part's row, the stamp against `mod.toml` and
the three gallery pictures. `test-touch.js` puts a touch screen on a headless
Chrome and works the page with a finger: one finger turns the gun, two fingers
pinch to zoom, a tap is a tap and not a turn, a tap on a mount opens it, a tap on
a part row fits it, and a drag on the gun scrolls nothing. It also opens the page
at 1024×768, 820×1180 and 390×844 and checks that nothing goes sideways and that
the gun, the mount strip and the part list are all reachable, then writes one
picture per size to `shots/sizes/`. It skips with exit 0 when there is no Chrome.
`test-sounds.js` does the same for the shot sounds: every row and its button, the
case worked out from the fitted parts, Fire, a gun from the list changing the
shot and removing the parts it refuses, the page making the same samples as
Node, the volume, the mute, the picked sound and the gun surviving a reload, no
network, the page budget, and no packed sound block. `test-fit.js` checks the gun
registry (`assets/guns/guns.json`, `docs/GUNS.md`): which parts each class takes,
that a family name answers exactly as before, and the fixture the Rust test runs
`main.lua` against, so the mod and the editor agree on every gun.
`test-share.js` puts a build out as one short code and brings it back: every
starter and a full 9-slot build come back as the same build with the same
`config.toml`, an old code, a bad checksum, junk, an empty paste and a part this
page does not have each get one sentence, and the page half proves that a pasted
code changes nothing until the second press. `test-models.js` compares the small
copy of every model in the page against the file on disk: the same triangles, the
same normals and colours, and a box that moves by 0.006 mm at most.
`test-sound-bands.js` measures the twelve shot clips: the share of energy in
four bands, the centroid and the decay to -20 dB, against the windows measured
from two recordings of a real sidearm that Nate supplied. The page is 982,862
bytes and the plain editor 627,101; `docs/LOADING.md` has what it held before,
biggest part first, and what each cut cost, and `docs/SOUNDS.md` has the shape
every shot clip is held to.
