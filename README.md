![Bolt-On header: offline viewer render of a fitted rifle beside the stock silhouette](docs/preview/readme-header.png)

*Render from the offline parts viewer, not an in-game screenshot.*

**Bolt-On adds gun attachments to LarpCity through BBC-mods, with an in-game attachment editor and an offline loadout editor.**

[![CI](https://github.com/heylyfe/larphook-bolt-on/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/heylyfe/larphook-bolt-on/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/heylyfe/larphook-bolt-on)](https://github.com/heylyfe/larphook-bolt-on/releases/latest)

## What it does

- **54 add-on parts across 10 slots:** muzzle, barrel, optic, underbarrel, laser, magazine, stock, ammo, charm and paint.
- **Real laser slot:** `laser.dbla` fits SMGs, rifles, snipers and LMGs and spawns a thin beam and dot entity that follow the gun and aim. See [docs/LASER.md](docs/LASER.md) for what is real and the limits.
- **Attachment editor:** works like Battlefield 6's. The gun sits in the centre and parts snap on. Up/Down picks a slot, Left/Right picks a part, Enter stages it. Core side-by-side compare (**C**) is always on: stock vs the current build, or any two of stock, current build and the last compared build, with real stat bars, per-stat changes, fitted models and fitted part names on both sides. Three optional extras are off by default and controlled by `settings.ini` `[extras]` (`photo_mode`, `reticle_choice`, `loadout_card`, each `0` or `1`):
  - **Reticle choice** (`reticle_choice = 1`): with an add-on optic fitted, select the Optic slot and press **R** (or click **Reticle**) to cycle crosshair, dot, holo, chevron and ring; the choice is saved in `settings.ini` under `[reticles]`. It is shown in the editor views only: the F1 preview, side-by-side compare, photo mode, loadout card and optic slot card. It is not drawn over the live aimed view (the game has no verified draw or reticle hook; see [docs/ROADMAP.md](docs/ROADMAP.md)).
  - **Photo mode** (`photo_mode = 1`): press **P** (or click **Photo**) to hide every panel and show only the gun and fitted parts on a clean background. Drag or use the arrow keys to move the gun, use the mouse wheel or +/- to zoom, and press **B** to cycle plain dark, plain light and the editor backdrop. Press **Enter** or **S** to save a 1280×720 PNG to `<Larp>\screenshots\bolt-on\<gun-name>_<timestamp>.png`; the saved picture has no hint line, buttons or window frame. **Esc** or **P** returns to the normal editor unchanged.
  - **Loadout card** (`loadout_card = 1`): press **L** (or click **Loadout Card**) to save a 1280×720 loadout card PNG to `<Larp>\screenshots\bolt-on\loadout-<gun-name>_<timestamp>.png`; a second save in the same second gets a `-2` suffix. The card shows the gun side view with the chosen reticle, the gun name, every fitted part by slot and display name, and the changed stats. A stock gun exports a card that says it is stock. The card is read-only and does not change the loadout, `settings.ini` or the game.
  - When an extra is off, its button, label and keys are hidden/do nothing and its drawing code does not run. F9, F10, compare, `[part_effects]`, the laser, optic zoom and stats always stay on.
- **Attachment models:** every add-on part maps to one or more game models in `config-attachment-models.toml`. The offline viewer shows the GLB models and lets you tune fit.
- **Sounds:** muzzle, barrel and magazine parts can change shot and reload sounds. A gun with no fitted part keeps its stock sounds. Fitted clips are loudness-matched to the stock gun: non-suppressor parts stay within 1 dB, brakes are about 1 to 2 dB louder, and suppressors are 8 to 14 dB quieter. See [docs/SOUND-AUDIT.md](docs/SOUND-AUDIT.md).
- **F5 self-check:** walks all 54 parts on the held gun and writes `logs\bolt-on-selfcheck.log`.
- **Optional stream override:** off by default. It can show our cooked `.zdr` meshes instead of stock attachment models. See [docs/STREAM-OVERRIDE.md](docs/STREAM-OVERRIDE.md).
- **Light overhead:** when the mod is off, each tick only checks F8 and the reload key. Hooks install only when needed, the sound list loads on first use, and weapon info is cached per held gun. Every 60 seconds `logs\bolt-on.log` gets a `tick timing:` line with the tick count, average time and worst time in microseconds.

## Packages

- **Primary: BBC-mods native Windows DLL plugin.** This is the package players
  install. It builds `BoltOn.dll` from `native/bolt-on-mod` and installs it as
  `<Larp>\bin\mods\BoltOn.dll`, with the data files under `<Larp>\mods\BoltOn\`.
  BBC-mods loads it through `<Larp>\bin\xinput1_4.dll` and
  `<Larp>\bin\bbc_mods.dll`. It does not use LarpHook. See
  [docs/BBC-MODS.md](docs/BBC-MODS.md).
- **Legacy: LarpHook `.larpmod` package.** The old Lua package is still built
  by `tools/pack.js` and `tools/pack.ps1` from `main.lua` and `mod.toml`, and
  is kept only for old installs, its Lua tests and the catalogue/fit checks.
  `mod.toml` and `main.lua` say at the top that they are the legacy LarpHook
  path. The BBC-mods install does not load them.

## Install

1. Install BBC-mods into your LarpCity folder first. Then run from the repo:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1
   ```

   It checks Rust and Node, builds `BoltOn.dll`, asks for the LarpCity folder (default `C:\Larp`), installs it and checks the files. Add `-Force` to replace an existing install.

2. Start LarpCity through BBC-mods (`bin\xinput1_4.dll` and `bin\bbc_mods.dll`), not `larp.exe` directly.

3. Open **Pause menu > Mod Settings > Bolt-On**. Turn on **Stock** first, then press **F1** for the editor.

Bolt-On does not edit game files. It writes `bin\mods\BoltOn.dll` and `mods\BoltOn\` only.
See [docs/INSTALL-TEST.md](docs/INSTALL-TEST.md) and the [uninstall script](tools/uninstall-mod.ps1).

## Settings and hotkeys

Settings live in `<Larp>\mods\BoltOn\settings.ini`.

- `mod_enabled`: master switch. `0` turns the mod off, restores stock and logs `mod disabled by settings.ini`.
- `only_listed`: `1` allows only guns set to `1` under `[guns]`. `0` allows every gun except ones set to `0`.
- `[extras]`: optional editor extras, all off by default. `photo_mode`, `reticle_choice` and `loadout_card` each take `1` (on) or `0` (off). Missing or bad values fall back to off with a log warning. Core compare, F9, F10, part effects, laser, optic zoom and stats stay on always. F3 reload picks up edits; F8 and editor saves keep the section and comments.
- `[guns]`: all 59 gun names. `1` allows attachments, `0` keeps that gun stock.
- `[reticles]`: optional per-optic reticle choice. One line per optic, for example `optic.reddot = dot`. Choices are `crosshair`, `dot`, `holo`, `chevron` and `ring`. Missing optics use their built-in default; bad values warn in the log and use the default. The choice is shown in the editor views only (F1 preview, compare, photo mode, loadout card and optic slot card) and recorded in the log and F10 readout while `[extras] reticle_choice = 1`. It is not drawn over the live aimed view; see [docs/ROADMAP.md](docs/ROADMAP.md).
- `[keys]`: keybinds, one action per line, with the same action names as `bolt-on-keys.ini`. The shipped file lists only the core keys: global `open_editor`, `reload`, `mod_toggle`, `quick_cycle`, `stats_readout`, and editor `editor_up`, `editor_down`, `editor_left`, `editor_right`, `editor_stage`, `editor_remove`, `editor_compare`, `editor_save`, `editor_escape`. Optional keys `toggle`, `selfcheck`, `dump_boxes`, `editor_photo`, `editor_reticle`, `editor_card`, `editor_background`, `editor_zoom_in` and `editor_zoom_out` still work at their built-in defaults; add a line under `[keys]` by name to change one. `stand_in_model` is also accepted in `[keys]` (or the fallback file). This is the main place to edit keys. `bolt-on-keys.ini` is only a fallback, read for actions missing from `[keys]`, so old installs keep working. F3 reload picks up edits; F8 and editor saves keep `[keys]` and comments.
- **F8** flips `mod_enabled` and writes the new value back to `settings.ini`, keeping comments, `[extras]`, `[reticles]` and `[keys]`.
- **F9** quick-tests parts on the held gun without opening the editor. Each press fits the next part in the next slot for that gun, saves it to `config.toml` the same way the editor does, applies stats, model and sound at once, and shows a short on-screen line such as `Muzzle: Suppressor`. It does nothing when the mod is off, no gun is held, or the gun is not allowed.
- **F10** writes one stats block for the held gun to `logs\bolt-on.log` (gun name, each slot and fitted part, Damage/Accuracy/Handling/Range stock/fitted/diff, raw and minimum raw damage stock/fitted/diff, fitted optic zoom, and the chosen reticle only while `[extras] reticle_choice = 1`) and shows `Stats: <gun> -> log`. It uses the same stat calculation as the editor stats panel. If the gun is not in the weapon database it logs that plainly. It does nothing when the mod is off, no gun is held, or the gun is not allowed.
- **F3** reloads `settings.ini`, `config.toml`, keys, models and sounds.

See [docs/SETTINGS.md](docs/SETTINGS.md).

## Keybinds

| Key | Action |
| --- | --- |
| F1 | Open the attachment editor |
| F2 | Toggle attachments on/off |
| F3 | Reload settings, keys, models and sounds |
| F5 | Start or stop the 54-part self-check |
| F7 | Start or stop the model box dump |
| F8 | Flip `mod_enabled` in `settings.ini` |
| F9 | Quick-test parts on the held gun (no editor) |
| F10 | Write the held gun's stats block to `logs\bolt-on.log` |

Editor keys (active while the F1 panel is open; `R`, `P`, `L`, `B` and `Enter`/`S` photo save only work when their `[extras]` switch is `1`):

| Key | Action |
| --- | --- |
| Up / Down | Move between slots |
| Left / Right | Move between parts in the slot |
| 1 to 9 / 0 | Pick slots 0 to 8 / slot 9 (Paint) |
| Enter | Stage the highlighted part |
| Backspace | Remove the part in the selected slot |
| R | Cycle the fitted optic's reticle |
| C | Open or close side-by-side compare |
| P | Open or close photo mode |
| L | Save a loadout card |
| B | Cycle the photo background (photo mode) |
| Enter or S | Save a photo PNG (photo mode) |
| + / - | Zoom in or out (photo mode) |
| Esc | Close compare first, then the panel |

The shipped `<Larp>\mods\BoltOn\settings.ini` `[keys]` lists only the core keys: `open_editor`, `reload`, `mod_toggle`, `quick_cycle`, `stats_readout`, and editor `editor_up`, `editor_down`, `editor_left`, `editor_right`, `editor_stage`, `editor_remove`, `editor_compare`, `editor_save`, `editor_escape`. Optional keys `toggle` (F2), `selfcheck` (F5), `dump_boxes` (F7), `editor_photo` (P), `editor_reticle` (R), `editor_card` (L), `editor_background` (B), `editor_zoom_in` (+) and `editor_zoom_out` (-) still work at their built-in defaults; add a line under `[keys]` by name to change one, then press F3 or restart. The optional editor keys only act while their `[extras]` switch is on. F8 (`mod_toggle`) is fixed. Duplicate action lines warn and the later valid value wins; a key already used by another action warns and keeps its default. `bolt-on-keys.ini` stays installed as a fallback and is read only for actions missing from `settings.ini` `[keys]`; the repo copy is [bolt-on-keys.ini](bolt-on-keys.ini). The built-in defaults avoid the BBC-mods First Person (F4) and Custom Radio (F6, Home, End, PgUp, PgDn, `[`, `]`) keys. F9 is `quick_cycle` and F10 is `stats_readout`; if the game overlay uses either key, rebind it in `[keys]`.

## Troubleshooting

- Logs: `<Larp>\logs\bolt-on.log` and `<Larp>\logs\bbc-mods.log`. The log has a `tick timing: <n> ticks in 60.0 s, average <n> us, worst <n> us` line about once a minute.
- Check the install with [tools/doctor.ps1](tools/doctor.ps1):

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1 -Root "C:\Larp"
  ```

- After a play session, run [tools/acceptance.ps1](tools/acceptance.ps1):

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\acceptance.ps1 -Root "C:\Larp"
  ```

- Full first-run test plan: [docs/TEST-PLAN.md](docs/TEST-PLAN.md).

Common fixes:

- **No Mod Settings > Bolt-On tab:** BBC-mods is not loaded. Check `bin\xinput1_4.dll` and `bin\bbc_mods.dll`.
- **Wrong game path:** use the folder that holds `bin\larp.exe`, for example `C:\Larp`.
- **DLL blocked:** Windows or antivirus may block `BoltOn.dll`. Unblock the file or allow it, then install again.

## What needs a real PC

- All part fits are guesses until you run the **F7** box dump and import the real boxes. See [docs/TEST-PLAN.md](docs/TEST-PLAN.md).
- **F8**, **F3** reload and stock restore are tested with a fake host only. They are untested in the live game.
- **F9** quick-test cycle is tested with a fake host only (cycle order, wrap, saved `config.toml`, F3 reload, F8 stock restore, no-op when off or not allowed). The live game still needs a check that the transient on-screen line is visible and readable over the game, that stats/model/sound change on the first press, and that the game overlay does not consume F9.
- **F10** stats readout is tested with a fake host only (log block contents, stock vs fitted maths, missing gun, quiet no-op when off, no gun or not allowed). The live game still needs a check that the block lands in `logs\bolt-on.log`, that `Stats: <gun> -> log` is visible, that real database guns and minimum raw damage match the game, and that the game overlay does not consume F10.
- **Settings `[keys]`** are tested with unit/runtime tests and a fake host only. A real PC should edit a key in `settings.ini` `[keys]`, press F3, confirm the new key works and that `settings.ini` keeps its comments after F8; also check an old install with only `bolt-on-keys.ini` still works.
- **Optional extras** are tested with the pure editor/photo/card renderers and a fake host only. A real PC should set `[extras]` `photo_mode`, `reticle_choice` and `loadout_card` to `1` one at a time, confirm the matching button and label appear in the live F1 window and work, then press F3 after setting each back to `0` and confirm the button/label disappears and the key does nothing (including closing an open photo view cleanly).
- **Reticle choice** (`reticle_choice = 1`) is tested with the pure editor/photo renderers and a fake host only. A real PC should confirm the **Reticle** button and **R** key in the live F1 window, that each reticle is readable on the dark and light photo backgrounds, that the choice survives F3 reload and F8 off/on with comments intact, and that the live aimed view is unchanged (the reticle is not drawn over the game).
- **Loadout card** (`loadout_card = 1`) is tested with the offscreen renderer and a fake host only. A real PC should confirm the **Loadout Card** button and **L** key in the live F1 window, that the saved PNG lands in `<Larp>\screenshots\bolt-on\loadout-<gun-name>_<timestamp>.png`, that the in-editor notice and `logs\bolt-on.log` line show the path, that the card is readable at 1280×720 for a stock gun and a fully fitted gun, and that saving it changes no loadout or settings. The card uses the same bounds-based side view as photo mode, not the live game renderer.
- The laser beam, dot and `WorldProbe` raycast are tested with a fake host only. A real game session must confirm the beam is visible, the dot lands where it should, and cleanup works on gun change and F8 off; see [docs/LASER.md](docs/LASER.md).
- No live LarpCity session was run in this repo. The in-game editor window and live hooks also need a real PC test. The side-by-side compare view is covered by editor state tests and an offscreen screenshot; a real PC should confirm the two-gun layout, source buttons and C/Esc keys in the live window. Photo mode is covered by editor state tests and the offscreen PNG renderer; a real PC should confirm the **Photo** button and **P** key, drag and wheel framing, background cycling with **B**, the hint line staying out of saved pictures, and PNG files landing in `<Larp>\screenshots\bolt-on\`. Reticle choice is covered by editor state, photo PNG and offscreen screenshot tests; it is drawn in the editor views only. A real PC should confirm the **Reticle** control, the optic slot card glyph, and that the live aimed view is unchanged (no reticle is drawn over the game). Loadout card export is covered by card layout, PNG, naming and read-only tests; a real PC should confirm the **Loadout Card** button and **L** key, the saved path and log line, and the card picture on screen.

## Docs and credits

- All docs: [docs/README.md](docs/README.md).
- Load path and paths: [docs/BBC-MODS.md](docs/BBC-MODS.md).
- What works in game: [docs/INGAME.md](docs/INGAME.md).
- Open work and the live reticle: [docs/ROADMAP.md](docs/ROADMAP.md).
- Model recipes and fit: [docs/PART-MODELS.md](docs/PART-MODELS.md) and [docs/MODEL-AUDIT.md](docs/MODEL-AUDIT.md).
- Sounds: [docs/SOUNDS.md](docs/SOUNDS.md) and [docs/SOUND-AUDIT.md](docs/SOUND-AUDIT.md).
- **Credits:** BBC-mods by its authors. See [CREDITS.md](CREDITS.md) and the full attachment model sources and licences in [docs/ASSET-CREDITS.md](docs/ASSET-CREDITS.md). Sound clips and recipes are in [docs/SOUNDS.md](docs/SOUNDS.md).
- **Licence:** GPL-3.0-or-later. See [LICENSE](LICENSE). Bolt-On is not affiliated with LarpCity.
