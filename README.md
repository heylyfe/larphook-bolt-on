# Bolt-On

A gun-attachments mod for LarpCity, made for the LarpHook loader.

It adds 47 parts in 9 slots: muzzle, barrel, optic, underbarrel, magazine,
stock, ammo, charm and paint. Each part changes the gun's stats and gives
something back. The mod writes its plan, one line per part and the net change
against the stock gun into the LarpHook log.

The mod is Lua and runs in the LarpHook sandbox. The weapon applier is not
built: `BoltOn.apply` returns `UNSUPPORTED` until the game gives a verified
weapon interface.

## What is here

| Path | What it is |
|---|---|
| `main.lua` | The whole mod: catalogue, fit rules, planner, storage, apply and revert |
| `mod.toml` | The manifest the loader reads |
| `config.toml` | The shipped rifle loadout |
| `docs/ATTACHMENTS_MOD.md` | Design, phases, exact numbers, test table |
| `tools/bolt-on-gui` | The loadout editor (one HTML file) |
| `tools/bolt-on-models` | The Blender builder, the models and the renders |
| `tests/bolt_on.rs` | The mod's tests, run with `cargo test` |

## Install it

1. Install LarpHook in LarpCity (`Larp\mods\LarpHook.dll`).
2. Copy this folder to `Larp\mods\LarpHook\packages\bolt-on`.
3. Start the game with `run --execute`. The log shows
   `catalogue 47 items in 9 slots`.
4. To remove the mod, delete the folder. It changes no save file.

## Edit a loadout

1. Open `tools/bolt-on-gui/bolt-on-editor.html` in Chrome, Edge or Firefox. It
   is one file with everything inside, so it needs no server.
2. Pick a gun family, then one part per slot. The sheet shows every stat and
   the change for each part.
3. Press **Export config.toml** and put the file at
   `Larp\mods\LarpHook\packages\bolt-on\config.toml`.

## Rebuild the models

Install Blender 5.3, then run the builder and the picture pass:

```text
"C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python tools/bolt-on-models/build_models.py
"C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python tools/bolt-on-models/make_thumbs.py
py -3 tools/bolt-on-gui/make_thumbs.py
node tools/bolt-on-gui/build.js
```

The models are primitives on proxy guns. This repository has no real gun
meshes, so the fit is geometric only.

## Checks

```text
cargo test
node tools/bolt-on-gui/verify.js
node tools/bolt-on-gui/test-logic.js
```

The tests need no game and no loader. One test compares the editor's catalogue
with `main.lua`, so the two cannot drift.
