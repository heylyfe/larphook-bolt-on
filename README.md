# Bolt-On

A gun-attachments mod for LarpCity, made for the LarpHook loader.

It adds 47 parts in 9 slots: muzzle, barrel, optic, underbarrel, magazine,
stock, ammo, charm and paint. Each part changes the gun's stats and gives
something back. The mod writes its plan, one line per part and the net change
against the stock gun into the LarpHook log.

The mod is Lua and runs in the LarpHook sandbox. The weapon applier is not
built: `BoltOn.apply` returns `UNSUPPORTED` until the game gives a verified
weapon interface.

The package ships a model for every item, 47 files in `assets/models/`, named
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
| `docs/ATTACHMENTS_MOD.md` | Design, phases, exact numbers, test table |
| `docs/ASSET_GAPS.md` | Why the parts cannot show in the game yet, and the smallest loader change that unblocks it |
| `tools/bolt-on-gui` | The loadout editor (one HTML file) |
| `tools/bolt-on-models` | The Blender builder, the models and the renders |
| `tests/bolt_on.rs` | The mod's tests, run with `cargo test` |

## Install

1. Download `larp.bolt-on-1.1.1.larpmod` from the
   [v1.1.1 release](https://github.com/heylyfe/larphook-bolt-on/releases/tag/v1.1.1).
2. Install LarpHook in LarpCity, so `Larp\mods\LarpHook.dll` exists.
3. Install the package with the loader's CLI:

   ```text
   larphook-cli --root "C:\path\to\Larp" mods install larp.bolt-on-1.1.0.larpmod
   ```

   Without the CLI, unzip the file into
   `Larp\mods\LarpHook\packages\larp.bolt-on`.
4. Start the game with `run --execute`. The log shows
   `catalogue 47 items in 9 slots` and one line such as
   `model assets: 47 models, 1011172 bytes, 0 failed`.
5. To remove it, delete the `larp.bolt-on` folder. It changes no save file.

The package holds `main.lua`, `mod.toml`, `config.toml` and `assets/models/`.
It has no editor. It needs a loader with `Larp.Assets` (loader commit
`c1c8fae` or later).

## Build it yourself

### The editor

1. Open `tools/bolt-on-gui/bolt-on-editor.html` in a browser. It is one file.
2. Pick a family, then one part per slot.
3. Press **Export config.toml** and put the file at
   `Larp\mods\LarpHook\packages\larp.bolt-on\config.toml`.

After a catalogue change, run `node tools/bolt-on-gui/embed.js`, then
`node tools/bolt-on-gui/build.js`.

### The models

1. Install Blender 5.3.
2. Build the models and the sheet pictures:

   ```text
   "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python tools/bolt-on-models/build_models.py
   ```

3. Make the small pictures and rebuild the page:

   ```text
   "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python tools/bolt-on-models/make_thumbs.py
   py -3 tools/bolt-on-gui/make_thumbs.py
   node tools/bolt-on-gui/build.js
   ```

The models are primitives on proxy guns. This repository has no real gun
meshes, so the fit is geometric only.

### The package

1. Copy `main.lua`, `mod.toml`, `config.toml` and `assets/` into a folder named
   `bolt-on`.
2. Run `larphook-cli --root <Larp folder> mods pack <folder> --output larp.bolt-on-1.1.0.larpmod`.

`mods pack` zips every file in the folder. Do not pack the repository root:
it holds `target/` and `tools/`, and the archive is then too large.

## Checks

```text
cargo test
node tools/bolt-on-gui/verify.js
node tools/bolt-on-gui/test-logic.js
```

The tests need no game and no loader. One test compares the editor's catalogue
with `main.lua`, so the two cannot drift.
