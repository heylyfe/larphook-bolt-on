# Bolt-On

A gun-attachments mod for stock LarpCity with BBC-mods. `BoltOn.dll` is a
BBC-mods plugin; it does not replace `larp.exe` and changes no game file.

## First run

On Windows, install BBC-mods into your LarpCity folder first, then run from the
repo folder:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1
```

It checks PowerShell 5.1+, Rust and Node, builds the mod, asks for the LarpCity
folder (default `C:\Larp`), installs it, checks the installed files, and prints
the test steps and log paths. Add `-Force` to replace an existing install.

For later checks, run:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1
```

It prints plain `OK`, `WARN` or `FAIL` lines for the game root, mod DLL and
folders, config, keys, model and part counts, log size and recent `attach:`
errors, with a fix hint for each WARN or FAIL.

Settings live in `<Larp>\mods\BoltOn\settings.ini`: `mod_enabled` turns the
whole mod on or off, `only_listed` and `[guns]` choose which guns can take
attachments. Edit the file and press **F3** in game (or restart), or press
**F8** to flip `mod_enabled` and save it. See [docs/SETTINGS.md](docs/SETTINGS.md).

Follow the step-by-step check in [docs/TEST-PLAN.md](docs/TEST-PLAN.md). The
docs index is [docs/README.md](docs/README.md).

## Current state

- **Catalogue:** 60 items in 9 slots (muzzle, barrel, optic, underbarrel,
  magazine, stock, ammo, charm, paint): 7 stock defaults plus **53 add-on
  parts**. This is the exact count in `config.toml`, `catalogue.rs`,
  `catalogue.json` and `assets/models/index.json`.
- **Load paths:** BBC-mods scans `Larp\mods\*.dll` and `Larp\bin\mods\*.dll`.
  The installer uses `Larp\bin\mods\BoltOn.dll`; loadout, keybinds and assets
  live in `Larp\mods\BoltOn\`. Both DLL drop locations resolve that data folder.
- **In game:** a gun with no fitted sound-changing part keeps its stock shape
  and normal shot/reload sounds; the mod plays nothing. Fitted muzzle, barrel
  and magazine parts select their own shot/reload clips or filter recipes.
  All 53 add-on parts resolve to a real game model recipe and pass the per-slot
  fit clamps. The Mod Settings tab has attachments, spawn, sounds, keybinds,
  set switches, the attachment editor and the self-check.
- **Not yet on stock LarpCity:** verified game slot/stat writes, a reload hook,
  and verified `attach:<slot>` nodes. The runtime plans and logs loadouts,
  spawns fitted part objects from the gun box, and uses the R-key edge as a
  reload sound fallback. No real game was started in this repo; the in-game
  editor window and live hooks are untested in LarpCity.

Details: [docs/BBC-MODS.md](docs/BBC-MODS.md), [docs/INGAME.md](docs/INGAME.md),
[docs/NATIVE-GAPS.md](docs/NATIVE-GAPS.md), [docs/PART-MODELS.md](docs/PART-MODELS.md),
[docs/MODEL-AUDIT.md](docs/MODEL-AUDIT.md).

## Manual build, install, start

Use these commands only if you want to run the steps by hand instead of
`tools\START-HERE.ps1`.

1. **Build** (Windows PowerShell, Rust installed):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
   ```

   Writes `dist\BoltOn.dll`, `dist\bolt-on-keys.ini` and
   `dist\config-attachment-models.toml`.
2. **Install** BBC-mods first (`Larp\bin\xinput1_4.dll` and
   `Larp\bin\bbc_mods.dll`), then run (add `-Force` to replace old files):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
   ```

   Installs `C:\Larp\bin\mods\BoltOn.dll` and `C:\Larp\mods\BoltOn\config.toml`,
   `config-attachment-models.toml`, `bolt-on-keys.ini`, `settings.ini` and `assets\`.
3. **Start** LarpCity through BBC-mods. In the pause menu open **Mod Settings >
   Bolt-On**; start with the **Stock** set to hear normal gun sounds, then fit
   a part with the editor (F1) or edit `C:\Larp\mods\BoltOn\config.toml` and
   press F3. F2 toggles attachments, F8 toggles `mod_enabled` in
   `settings.ini`, F5 runs the self-check, F7 dumps model boxes. Logs: `C:\Larp\logs\bbc-mods.log` and `C:\Larp\logs\bolt-on.log`.

Follow the step-by-step check in [docs/TEST-PLAN.md](docs/TEST-PLAN.md).

## Layout

| Path | What it is |
|---|---|
| `native/bolt-on-mod/` | BBC-mods plugin DLL, runtime, editor, self-check and Rust tests |
| `config.toml` | Shipped rifle loadout, 9 gun classes and 59 gun names |
| `settings.ini` | Player settings: `mod_enabled`, `only_listed` and per-gun allow list |
| `config-attachment-models.toml` | One explicit game-model recipe row per add-on part (53) |
| `assets/models/` | Offline viewer/icons GLBs and `index.json` (in game uses game models) |
| `assets/sounds/base/` | Base shot and reload WAVs for filtered recipes |
| `sound-clips/` | Recorded shot, reload and attachment clips |
| `tools/bolt-on-gui/` | Offline 3D and plain loadout editors plus tests |
| `tools/parts-viewer/` | Offline fit editor and model box tuning page |
| `tools/START-HERE.ps1` | One-command Windows first run: check, build, install, verify, steps |
| `tools/doctor.ps1` | Health check for an installed game root: OK/WARN/FAIL lines |
| `tools/build-mod.ps1`, `tools/install-mod.ps1` | PowerShell build and install |
| `tools/test-mod.ps1`, `tools/test-start-here.ps1` | Windows build, DLL export, install and first-run script checks |
| `docs/README.md` | One-line index of every file in `docs/` |
| `docs/TEST-PLAN.md` | One-page clean-install to staged-attachment test plan |
| `docs/ATTACHMENTS_MOD.md`, `docs/SOUNDS.md` | Design, numbers and sound rules |

The old LarpHook Lua package (`main.lua`, `mod.toml`, `.larpmod`) is still in
the repo and tested, but the BBC-mods plugin does not load it.

## Checks

```text
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --manifest-path native/bolt-on-mod/Cargo.toml
python3 tools/balance_check.py
node tools/bolt-on-gui/verify.js
node tools/bolt-on-gui/test-logic.js
node tools/bolt-on-gui/test-fit.js
node tools/bolt-on-gui/test-parts.js
node tools/bolt-on-gui/test-builds.js
node tools/bolt-on-gui/test-viewer.js
node tools/bolt-on-gui/test-models.js
node tools/bolt-on-gui/test-icons.js
node tools/bolt-on-gui/test-guide.js
node tools/bolt-on-gui/test-sound-bands.js
node tools/bolt-on-gui/test-load.js
node tools/bolt-on-gui/test-touch.js
node tools/bolt-on-gui/test-sounds.js
node tools/bolt-on-gui/test-share.js
node tools/parts-viewer/check.js
node tools/parts-viewer/test-narrow.js
node tools/parts-viewer/test-model-boxes.js
node tools/parts-viewer/test-tuning.js
node tools/pack.js dist
node tools/verify-pack.js dist
```

The four headless browser tests (`test-load`, `test-touch`, `test-sounds`,
`test-share`) fail when Chrome/Chromium is missing. Set `BOLT_ON_CHROME` to a
browser binary, or `BOLT_ON_ALLOW_NO_CHROME=1` for a local run without one.
