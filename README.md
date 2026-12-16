# Bolt-On

A gun-attachments mod for LarpCity. The game side is a **BBC-mods plugin**
(`BoltOn.dll`) that loads on stock LarpCity v1.2.2 through v1.3.x with the
universal BBC-mods loader (`https://github.com/fxceless/bbc-mods`).

It adds 59 parts in 9 slots: muzzle, barrel, optic, underbarrel, magazine,
stock, ammo, charm and paint. Each part changes the gun's stats and gives
something back. Fit rules match the HTML loadout editor: every compatible gun
family accepts the same parts per slot, and the two conflicts stay refused.

The plugin registers a **Bolt-On** tab in BBC-mods' in-game pause-menu Mod
Settings screen with an **Open attachment editor** switch, attachments
on/off, shot and reload sounds on/off, keybinds on/off and one switch per
attachment set (Config file, Stock, Quiet rifle, Long-range rifle), all saved
in `mods.ini` except the momentary editor switch. The in-game editor opens
from that tab: the held gun is shown large in the centre in side view,
surrounded by the nine slot cards, and picking a part shows it on the gun,
updates the stat line and price, and writes `config.toml` so it survives a
restart. It uses the runtime's own part-to-model binding and flush fit; the
game renderer is not reachable from Mod Settings, so the side view is drawn
from the real gun model box from `LookupModelByKey` and says so in the panel
and log. It reads
`bolt-on-keys.ini` (F1/F2/F3/F5/F7 defaults plus optional `stand_in_model`), checks
game function bytes and relocates short/near branches before placing each
detour with other threads frozen, plays the mod's WAVs through Windows audio,
and fits one existing game model to every non-stock attachment part, using the
real game model box and the last `LookupModelByKey` gun box. The engine has no
path-based mesh loader, so every part uses a game model key from the 76-name
catalog (direct or closest geometry fallback); the high-detail Sketchfab GLBs
in `assets/models/<id>.glb` are only for the offline browser viewer and icons.
It spawns one `CObject` per fitted part with the
checked BBC-mods `CObj*` calls and moves it with `SetEntityMatrixFast`; the
fault switch **Spawn attachment objects** frees the objects. It derives the
missing `EntityRef16 -> CEntity*` inverse at runtime by disassembling the
verified `EntityToRef16` bytes with iced-x86, reads the pool base, stride and
index mask from the code, and logs `handle: pool <addr> stride <n> mask <n>`
once before `attach: matrix ok|odd` with the numbers it read. Any failed check
logs `handle: path off` once and leaves the game running. At startup it logs
the equipped gun model key and real attachment model keys whose names contain
`suppressor`, `muzzle` or `scope`, so `stand_in_model` can be set from the log.
The weapon hook places and reads the equipped id; the `CWeaponInfo` slot/stat
offsets are still unverified (see [`docs/BBC-MODS.md`](docs/BBC-MODS.md) and
[`docs/NATIVE-GAPS.md`](docs/NATIVE-GAPS.md)).

The HTML attachment screen works on its own without the game. The legacy
LarpHook package (`main.lua`, `mod.toml`, `.larpmod`) and its tests remain;
`BoltOn.apply` in Lua is still `UNSUPPORTED`.

Credit: BBC-mods by fxceless and RhaiHook by itimoreo. The Bolt-On plugin is
GPL-3.0-or-later (see `native/bolt-on-mod/LICENSE`). `docs/NATIVE-GAPS.md`
records which native names RhaiHook actually ships and which are still
missing.

## What is here

| Path | What it is |
|---|---|
| `main.lua` | The whole mod: catalogue, fit rules, planner, storage, apply and revert |
| `mod.toml` | The manifest the loader reads |
| `config.toml` | The shipped rifle loadout |
| `bolt-on-keys.ini` | Default plugin keybinds (F1 open/editor log, F2 toggle, F3 reload, F5 self-check, F7 model box dump) and optional `stand_in_model` |
| `native/bolt-on-mod/` | BBC-mods plugin DLL: `bbc_mod_init`, Mod Settings, pattern-checked hooks, loadout, WAV and model logic, tests |
| `docs/BBC-MODS.md` | BBC-mods plugin contract: exact drop paths, Mod Settings keys, game byte checks and needed game functions/offsets |
| `docs/NATIVE-GAPS.md` | What RhaiHook and BBC-mods actually provide for gun geometry, draw/attach, reload and fire; what is still missing |
| `tools/build-mod.ps1` | PowerShell build of `dist\BoltOn.dll` and `dist\bolt-on-keys.ini` |
| `tools/install-mod.ps1` | PowerShell install into `Larp\bin\mods\BoltOn.dll` and `Larp\mods\BoltOn\` |
| `tools/test-mod.ps1` | PowerShell-only plugin tests, real DLL export check and fake-folder install check |
| `assets/models/` | One `.glb` per item and `index.json` for the offline browser viewer/icons; the in-game mod fits game model keys, not these GLBs |
| `docs/ASSET-CREDITS.md` | Author, licence and Sketchfab source for every third-party part model, with the Bolt-On part id |
| `assets/models/guns/` | Optional old stand-in rifles and mount table; not shipped by default |
| `docs/ATTACHMENTS_MOD.md` | Design, phases, exact numbers, test table |
| `docs/ASSET_GAPS.md` | What works in game today and what the loader and game still do not provide |
| `docs/INGAME.md` | Plain words: what works on stock LarpCity with BBC-mods and what is untested |
| `docs/SOUNDS.md` | The two base WAVs, the filter table and where to add a part |
| `tools/pack.ps1` | Windows PowerShell build of the package; needs no bash, Node or zip tool |
| `tools/pack.js` | The package builder for Linux, macOS, CI and releases; builds the same contents |
| `tools/pack.sh` | Thin Linux/macOS wrapper around `tools/pack.js` |
| `tools/verify-pack.js` | Checks the package layout, names and every file against the sources |
| `tools/install.ps1` | Installs a `.larpmod` into `Larp\mods\LarpHook\packages\larp.bolt-on` with PowerShell only |
| `CHANGELOG.md` | What changed in each version |
| `assets/sounds/` | Legacy Lua bank plus `base/shot.wav` and `base/reload.wav` for the plugin |
| `tools/bolt-on-gui` | The attachment screen: one 3D page and one plain page |
| `tools/bolt-on-models` | The Blender builder for the parts, the rifle builder, the models and the renders |
| `tests/bolt_on.rs` | The mod's tests, run with `cargo test` |

## Install the BBC-mods plugin on Windows

A Windows player needs only PowerShell plus Rust (cargo) only if building the
DLL yourself.

1. Install LarpCity v1.2.2 through v1.3.x (stock, NVIDIA or AMD).
2. Install BBC-mods into the LarpCity folder: BBC Mod Manager or its universal
   package places `bin\xinput1_4.dll` and `bin\bbc_mods.dll`. BBC-mods never
   replaces `bin\larp.exe`.
3. Build the plugin DLL (or use `dist\BoltOn.dll` if you already built it):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
   ```

4. Install the plugin into your LarpCity folder (`C:\Larp` is the folder with
   `bin\larp.exe`):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
   ```

   This copies `BoltOn.dll` to `Larp\bin\mods\BoltOn.dll` and puts
   `config.toml`, `bolt-on-keys.ini` and the two base WAVs under
   `Larp\mods\BoltOn\`. It does not install a gun-model bank or the old
   twelve-shot bank. Add `-Force` to replace existing files. It changes no
   game file.
5. Start LarpCity through BBC-mods. In the pause menu open **Mod Settings >
   Bolt-On**. The tab has **Open attachment editor**, Attachments, Spawn
   attachment objects, Shot and reload sounds, Keybinds and one switch per
   attachment set (Config file, Stock, Quiet rifle, Long-range rifle). Turn on
   **Open attachment editor** (or press F1 with keybinds on) to open the dark
   editor panel over the game: the held gun is large in the centre in side
   view, the nine slot cards sit on the left and right, and picking a part in
   the bottom picker updates the gun, stat line and price and writes
   `Larp\mods\BoltOn\config.toml`. Esc closes the panel. The state switches
   persist in `Larp\mods.ini`, so the active set survives a restart.
6. Logs: `Larp\logs\bbc-mods.log` and `Larp\logs\bolt-on.log`. Look for
   `Bolt-On plugin`, the loadout plan line and one `hook placed` or `scan
   failed` line per hook. A scan failure logs why in plain words and no patch
   is placed.

To remove the plugin, delete `Larp\bin\mods\BoltOn.dll` and the
`Larp\mods\BoltOn\` folder. Your `mods.ini` entries stay until you remove
them.

### Legacy LarpHook package

The old Lua package can still be built and installed for LarpHook with
`tools\install.ps1` and `tools\pack.ps1`. It is independent of the BBC-mods
plugin; the plugin does not load or need LarpHook.

## What works on stock LarpCity with BBC-mods

Checked on 15 December 2026. No game was started and no game file was changed.

- **Plugin load and Mod Settings.** `BoltOn.dll` exports `bbc_mod_init` and
  registers the `Bolt-On` tab through `bbc_mods.dll`'s version 1 C-ABI SDK.
  Tests call the plugin entry and register the tab against a fake SDK.
- **Loadout, fit rules and sets.** The plugin parses `config.toml` and the
  three starter sets, checks the same 59 items, 9 slots, conflicts and gun
  families as the editor, and plans the same stats as the browser editor.
- **In-game attachment editor.** Open it from **Mod Settings > Bolt-On > Open
  attachment editor** (or F1). A dark topmost GDI panel shows the held gun in
  the centre in side view from the real box from `LookupModelByKey`, with the
  nine slot cards around it (four left, five right) and a part picker under
  the stat line and price. Picking a part writes `config.toml` and reloads the
  config set at once; the same model table/auto-match binding and fit code as
  the runtime are used, so preview and spawned part agree. The panel cannot
  reach the game renderer from Mod Settings, so it states in the header and
  log that the side view is drawn from the gun box; with no gun box it says
  so and draws no placeholder.
- **Keybinds.** `bolt-on-keys.ini` defaults to F1/F2/F3/F5/F7 and does not clash
  with the game or BBC-mods defaults. It also carries optional `stand_in_model`.
  Key input uses Win32 `GetAsyncKeyState`.
- **Sounds.** The plugin loads one base shot and one base reload, builds each
  attachment variant with the Rust filter table, and plays through Windows
  `winmm`. `SideArmSounds` / `PistolReloads` folders still override when
  present.
- **Hooks.** The weapon-stat writer, weapon spec lookup, shot event and model
  lookup hooks are checked byte for byte, decoded to a clean instruction
  boundary, relocated for short/near branches and patched with other threads
  frozen. Each placed hook logs one plain line; a scan failure logs why and
  leaves the game running.
- **Model fit and recipes.** Every non-stock part resolves to one or more of
  the 76 real game model names from `config-attachment-models.toml`; the
  reviewed rows are in `docs/PART-MODELS.md`. A single string is a one-row
  recipe; 20 parts use composite recipes (barrels, stocks, bipod, laser, drum,
  belt and all charms) of up to 6 game models with local offset, rotation,
  scale and tint, using only catalog models. The whole recipe is fitted flush
  to the real gun model box and gun box from `LookupModelByKey`: combined box,
  uniform scale with the per-slot clamp, and slot rotation, with the mount
  face kept flush. Tint is stored and drawn in the editor preview; runtime
  tint is a safe no-op hook because the game has no verified tint call. On the
  real host there are no verified `attach:<slot>` nodes, so the fit uses the box
  edge and logs it. The in-game editor draws every recipe model with the same
  local offsets and fitted bounds. The high-detail Sketchfab GLBs are not used
  in game; an empty model-table row is the only path back to code shapes, and
  an optional old gun GLB is an override only.
- **Spawned part objects.** One `CObject` is created per recipe model (up to
  the fixed 6-model cap) with the checked BBC-mods `CObj*` calls, using the
  part's resolved game model key (or the `stand_in_model` key if its catalog
  entry is missing). Every model is tracked under its part, follows the gun
  with `SetEntityMatrixFast`, and is freed with `QueueDestroyObject` when a part
  changes, the switch goes off, the gun is unequipped or the mod shuts down.
  Fake-host tests cover this path, including partial-spawn cleanup.
- **Handle inverse and model keys.** `EntityToRef16` bytes are checked and
  disassembled at runtime; the inverse uses the pool base, stride and index
  mask found in the code, with checked entity reads. It logs the pool line
  once, then `attach: matrix <ok|odd>` with the matrix numbers; a failed check
  logs `handle: path off` once and keeps the game running. Startup also logs
  the equipped gun model key and real GTA VI attachment model keys containing
  suppressor, muzzle or scope. Checked against synthetic instruction bytes in
  tests; the real build's exact `EntityToRef16` instruction shape has not been
  run in the game here.
- **Not yet on stock:** attachment slot/stat writes; reload sound uses the
  R-key edge fallback until a verified reload function exists.
- **Untested in the real game:** live `bbc_mods.dll` Mod Settings, live detour
  placement and thread freezing, real key and audio output, and whether the
  input-edge sound fallback matches real shots and reloads. `docs\INGAME.md`
  and `docs\BBC-MODS.md` have details.

## Build it yourself

### The attachment screen

1. Open `tools/bolt-on-gui/bolt-on-3d.html` in a browser. It is one file of
   661,949 bytes and needs no server. It opens straight from disk. The layout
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
   `Larp\mods\BoltOn\config.toml` (or the legacy LarpHook package path
   `Larp\mods\LarpHook\packages\larp.bolt-on\config.toml`). The file carries
   the finish on each part in a `[finishes]` table, which the plugin ignores.

`tools/bolt-on-gui/bolt-on-editor.html` is the plain version, 306,188 bytes,
with no 3D view. It fits every part from the slot list and keeps the same sheet,
compare button and export.

`tools/bolt-on-gui/guide.html` is the player guide: what Bolt-On is, the nine
mounts, how prices work, how to save a build and move it to another browser, how
paints and finishes work, a gallery of the three starter builds and a row for
every part with its picture, its price and what it changes. It is one file of
405,217 bytes, with no script and no external link. `shots.js` draws the gallery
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

The plugin ships 54 recorded shot clips, 53 reload clips and 428 attachment
variants in `sound-clips/`; the package and `tools/install-mod.ps1` place them
under `assets/` in the same layout. A gun with no attachments, or with only
optic or cosmetic parts, keeps the game's own sounds and the mod plays nothing.
With a fitted muzzle, barrel, ammo or magazine part, the plugin matches the
held gun at runtime from `GetCurWpnEnt` (game name/`[gun_ids]`, exact weapon
hash or unique model key; `gun = "<id>"` still overrides) and plays the
matching variant clip when it exists; otherwise it falls back to the recipe
WAVs. Each gun change logs its match or recipe fallback once, and startup logs
the summary (48 guns with a clip, 11 without).

For the fallback, the plugin ships `assets/sounds/base/shot.wav` and
`assets/sounds/base/reload.wav`. At load time Rust applies the small filter
table in `native/bolt-on-mod/src/sound.rs` and writes one plain WAV per
attachment case into `assets/sounds/generated/`. A low-pass and a soft tail
make the suppressor, a high-pass and more level make the brake, and the hider,
compensator, long barrel and short barrel have their own rows. The base files
are unchanged. Clip bytes load lazily and cache on first play. `docs/SOUNDS.md`
explains the clips, each filter and where to add a part.

The legacy Lua package still carries its twelve shot files and `index.json`;
`BoltOn.fire` uses those. The BBC-mods plugin does not use that bank.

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

The shipped `assets/models/<id>.glb` files are optimised Sketchfab models for
the 47 modelled attachment parts and the six paint swatches (see
`docs/ASSET-CREDITS.md`; the `underbarrel.angled` model is CC-BY-SA). They are
used by the offline browser viewer, the part icons and `main.lua`'s asset
report; the native in-game mod and editor do not use them for fit or preview.
The legacy Blender code-shape builders
write preview GLBs to `tools/bolt-on-models/preview/`, which the browser pages
and viewer tests use; they no longer overwrite the shipped high-detail parts.
The code shapes remain the runtime fallback. This repository has no real gun
meshes, so the fit is geometric only.

### The package

On Windows, paste this one command in PowerShell at the repo root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\pack.ps1
```

That is the one-step Windows build. It uses only PowerShell and .NET: no bash,
no Node, no Python and no zip program. It writes
`dist\larp.bolt-on-1.2.2.larpmod` and prints the file count, size and sha256.

On Linux or macOS, or with Node installed on Windows:

```text
node tools/pack.js
```

`tools/pack.sh` is a thin Linux/macOS wrapper around the same Node builder. All three
builders put `main.lua`, `mod.toml`, `config.toml`, `assets/models/` and
`assets/sounds/` at the root of the zip, with sorted entries, forward-slash
names and fixed 2026-01-01 timestamps. The old `assets/models/guns/` bank is
left out; it is an optional local override only. Do not pack the repository
root: it holds `target/` and `tools/`, and the archive is then too large. With
Node installed, `node tools/verify-pack.js` checks a built package against the
sources.

The workflow `.github/workflows/package.yml` runs the builder from `main` on
the release tag's sources when a release is published, and attaches the file
to the release.

## Known gaps

- The four cosmetic parts (`charm.brass-olive`, `charm.spent-case`,
  `paint.olive`, `paint.worn`) change no stat and nothing draws them.
- The plugin cannot yet write attachment slots or weapon stats in game: the
  needed `CWeaponInfo` offsets and hooks are listed in `docs\BBC-MODS.md` and
  are not verified on stock LarpCity. It still plans and logs loadouts and the
  editor still works.
- The stock engine and BBC-mods have no verified path-based mesh loader or
  RPF9 writer, so the high-detail Sketchfab GLBs cannot render in game. Every
  non-stock part now binds one of the 76 existing game model keys from
  `config-attachment-models.toml` (direct or closest geometry fallback), and
  both runtime and editor fit and preview that same game model. Parts in slots
  with no matching game mesh (barrel, stock, bipod, laser, sling, charm, paint)
  therefore show the closest stock shape from another slot. Code shapes remain
  only for an empty model-table row or a missing host catalog entry.
  `docs/NATIVE-GAPS.md` lists the missing names and functions.
- No game was booted in this repository; all game-side behavior beyond the
  fake-image checks is untested. Other game builds were not tested.
- The in-game editor panel is a Windows GDI window owned by the plugin and
  has not been run inside LarpCity here. The browser loadout editor remains a
  separate offline page opened from disk.

## Checks

Run these from the repo root in PowerShell on Windows, or in any shell on
Linux. The browser tests skip with exit 0 when Chrome or Edge is not found.

```text
cargo test
py -3 tools/balance_check.py
node tools/bolt-on-gui/verify.js
node tools/bolt-on-gui/test-logic.js
node tools/bolt-on-gui/test-fit.js
node tools/bolt-on-gui/test-parts.js
node tools/bolt-on-gui/test-builds.js
node tools/bolt-on-gui/test-viewer.js
node tools/bolt-on-gui/test-models.js
node tools/bolt-on-gui/test-icons.js
node tools/bolt-on-gui/test-guide.js
node tools/bolt-on-gui/test-load.js
node tools/bolt-on-gui/test-touch.js
node tools/bolt-on-gui/test-sounds.js
node tools/bolt-on-gui/test-sound-bands.js
node tools/bolt-on-gui/test-share.js
node tools/pack.js
node tools/verify-pack.js
```

On Linux, use `python3 tools/balance_check.py`. On Windows without Python, the
balance check is the only script that needs Python; the Cargo tests, editor
tests and package build do not. The CI workflow runs the full suite on both
`ubuntu-24.04` and `windows-latest` (Windows PowerShell, no bash).

The tests need no game and no loader. Run the plugin tests with `cargo test --manifest-path native/bolt-on-mod/Cargo.toml`, or run `tools\test-mod.ps1` on Windows PowerShell for the catalogue check, native tests, PowerShell build, real DLL export check and installer check. `every_part_agrees_with_the_editor_and_the_models`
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
from two recordings of a real sidearm that Nate supplied. The page is 661,949
bytes and the plain editor 306,188; `docs/LOADING.md` has what it held before,
biggest part first, and what each cut cost, and `docs/SOUNDS.md` has the shape
every shot clip is held to.
