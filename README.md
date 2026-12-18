![Bolt-On header: offline viewer render of a fitted rifle beside the stock silhouette](docs/preview/readme-header.png)

*Render from the offline parts viewer, not an in-game screenshot.*

**Bolt-On adds gun attachments to LarpCity through BBC-mods, with an in-game attachment editor and an offline loadout editor.**

[![CI](https://github.com/heylyfe/larphook-bolt-on/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/heylyfe/larphook-bolt-on/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/heylyfe/larphook-bolt-on)](https://github.com/heylyfe/larphook-bolt-on/releases/latest)

## What it does

- **58 add-on parts across 14 slots:** muzzle, barrel, optic, underbarrel, laser, magazine, stock, ammo, charm, paint, bipod, bayonet, flashlight and grenade_launcher.
- **Real laser slot:** `laser.dbla` fits SMGs, rifles, snipers and LMGs and spawns a thin beam and dot entity that follow the gun and aim. See [docs/GUIDE.md](docs/GUIDE.md#laser) for what is real and the limits.
- **New slots:** `flashlight.torch` spawns a wide visible beam and dot entity (same verified spawn/matrix path as the laser; no dynamic light). `bipod.harris` writes its accuracy change to the real accuracy block and models its handling. `bayonet.blade` and `grenade_launcher.m203` are model plus modelled stats only: there is no verified melee or extra fire-mode hook. See [docs/GUIDE.md](docs/GUIDE.md#bipod-bayonet-flashlight-and-launcher).
- **Attachment editor:** works like Battlefield 6's. The gun sits in the centre and parts snap on. Up/Down picks a slot, Left/Right picks a part, Enter stages it. Parts that do not fit the held gun's family/class slot list are dimmed and cannot be picked, staged or saved, with a short reason; the list refreshes when the held gun changes while the editor is open, and falls back to the last-known gun or says no gun detected. Core side-by-side compare (**C**) is always on: stock vs the current build, or any two of stock, current build and the last compared build, with real stat bars, per-stat changes, fitted models and fitted part names on both sides (non-fitting selections are skipped). Three optional extras are controlled by `settings.ini` `[extras]` (`badge`, `photo_mode`, `loadout_card`, each `0` or `1`); `badge` defaults on and the two editor extras default off:
  - **On-screen badge** (`badge = 1`, on by default): a small, low-opacity, click-through **BOLT-ON ON** corner indicator in the top-right while the mod is on and effects are active. It takes no input, does not flicker or cover the gun or crosshair, and hides on F8 off. Set `badge = 0` and press F3 to turn it off; F8 and saves keep the setting.
  - **Photo mode** (`photo_mode = 1`): press **P** (or click **Photo**) to hide every panel and show only the gun and fitted parts on a clean background. Drag or use the arrow keys to move the gun, use the mouse wheel or +/- to zoom, and press **B** to cycle plain dark, plain light and the editor backdrop. Press **Enter** or **S** to save a 1280×720 PNG to `<Larp>\screenshots\bolt-on\<gun-name>_<timestamp>.png`; the saved picture has no hint line, buttons or window frame. **Esc** or **P** returns to the normal editor unchanged.
  - **Loadout card** (`loadout_card = 1`): press **L** (or click **Loadout Card**) to save a 1280×720 loadout card PNG to `<Larp>\screenshots\bolt-on\loadout-<gun-name>_<timestamp>.png`; a second save in the same second gets a `-2` suffix. The card shows the gun side view, the gun name, every fitted part by slot and display name, and the changed stats. A stock gun exports a card that says it is stock. The card is read-only and does not change the loadout, `settings.ini` or the game.
  - When an extra is off, its button, label, badge or keys are hidden/do nothing and its drawing code does not run. F9, F10, compare, `[part_effects]`, the laser and flashlight beams, optic zoom and stats always stay on.
- **Attachment models:** every add-on part maps to one or more game models in `config-attachment-models.toml`. The offline viewer shows the GLB models and lets you tune fit.
- **Sounds:** muzzle, barrel and magazine parts can change shot and reload sounds. A gun with no fitted part keeps its stock sounds. Fitted clips are loudness-matched to the stock gun: non-suppressor parts stay within 1 dB, brakes are about 1 to 2 dB louder, and suppressors are 8 to 14 dB quieter. See [sound-clips/SOUND-AUDIT.md](sound-clips/SOUND-AUDIT.md).
- **F5 self-check:** walks all 58 parts on the held gun and writes `logs\bolt-on-selfcheck.log`.
- **Optional stream override:** off by default. It can show our cooked `.zdr` meshes instead of stock attachment models. See [docs/GUIDE.md](docs/GUIDE.md#stream-override-and-custom-mesh-options).
- **Light overhead:** when the mod is off, each tick only checks F8 and the reload key. Hooks install only when needed, the sound list loads on first use, and weapon info is cached per held gun. Every 60 seconds `logs\bolt-on.log` gets a `tick timing:` line with the tick count, average time and worst time in microseconds.

## Packages

- **Primary: BBC-mods native Windows DLL plugin.** This is the package players
  install. It builds `BoltOn.dll` from `native/bolt-on-mod` and installs it as
  `<Larp>\bin\mods\BoltOn.dll`, with the data files under `<Larp>\mods\BoltOn\`.
  BBC-mods loads it through `<Larp>\bin\xinput1_4.dll` and
  `<Larp>\bin\bbc_mods.dll`. See
  [docs/GUIDE.md](docs/GUIDE.md#plugin-and-file-paths).
- **Bundled BBC-mods loader:** the release zip includes the unmodified official
  `bbc-mods/bbc-mods-universal-0.7.46.zip` (v0.7.46, GPL-3.0, 35,086,559
  bytes, sha256
  `af398e7d2b2f3f896dd21905b2cd726e43c301fc416b56530e9797609bd23f10`), its
  licence text in `bbc-mods/LICENSE` and source note in `bbc-mods/NOTE.md`. The
  same unmodified file is also a separate release asset named
  `bbc-mods-universal-0.7.46.zip`. `tools/START-HERE.ps1` and
  `tools/install-mod.ps1` unpack the loader into `<Larp>\bin` only when it is
  missing, skip every existing file, and never overwrite an existing or newer
  loader unless you pass `-ReplaceBbcMods`. They never edit game files.
- **Release package:** `node tools/pack.js` builds
  `dist/Bolt-On-v<version>-windows.zip` from the plugin DLL, mod data, editor,
  tools, docs and `bbc-mods/`. `node tools/verify-pack.js` checks its layout,
  bytes and the bundled BBC-mods zip size and sha256. Build the DLL first with
  `tools/build-mod.ps1` or
  `cargo build --release --manifest-path native/bolt-on-mod/Cargo.toml`, or pass
  `--dll <path>` to `pack.js`. The release zip has the `bin/mods/BoltOn.dll`
  and `mods/BoltOn/` layout so its `tools\START-HERE.ps1` installs without a
  build. See [docs/GUIDE.md](docs/GUIDE.md#plugin-and-file-paths).

## Install

1. Run from the repo (or extract the release zip and run its included `tools\START-HERE.ps1`):

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1
   ```

   It checks Rust and Node (repo run only), builds `BoltOn.dll`, asks for the LarpCity folder (default `C:\Larp`), installs it and checks the files. If `bin\xinput1_4.dll` and `bin\bbc_mods.dll` are missing, it unpacks the bundled BBC-mods v0.7.46 loader and its bundled mods without overwriting any existing file. An existing or newer loader is kept; add `-ReplaceBbcMods` only when you want to replace it with the bundled v0.7.46. Add `-Force` to replace an existing Bolt-On install. With the release zip, the included `tools\START-HERE.ps1` uses the packaged DLL, data and BBC-mods zip without building.

2. Start LarpCity through BBC-mods (`bin\xinput1_4.dll` and `bin\bbc_mods.dll`), not `larp.exe` directly.

3. Open **Pause menu > Mod Settings > Bolt-On**. Turn on **Stock** first, then press **F1** for the editor.

Bolt-On does not edit game files. The installer writes `bin\mods\BoltOn.dll` and `mods\BoltOn\`. When the BBC-mods loader is missing, it also adds the bundled BBC-mods files without overwriting existing files.
See [docs/GUIDE.md](docs/GUIDE.md#first-run-and-acceptance-checks) for the first-run checks and the [uninstall script](tools/uninstall-mod.ps1).

## Settings

Settings live in `<Larp>\mods\BoltOn\settings.ini`. Plain text; lines starting with `;` are comments. Change a value, then press **F3** in game or restart.

```ini
; Bolt-On settings. Change a value, then press F3 in game or restart.
; 1 = on, 0 = off
mod_enabled = 1

; 1 = only guns set to 1 in [guns] can take attachments; 0 = all guns except ones set to 0.
only_listed = 0

; Optional extras. badge defaults on; photo_mode and loadout_card default off. Core features stay on.
[extras]
; Small click-through "BOLT-ON ON" corner badge while the mod is active.
badge = 1
; Photo mode: P key and Photo button, B background, Enter/S save PNG.
photo_mode = 0
; Loadout card: L key and Loadout Card button save a PNG.
loadout_card = 0

[guns]
; Exceptions only: all guns are on by default. Add a gun name = 0 to turn it off, or = 1 to turn it back on.

; Part effect overrides: part_id = field=value pairs. Missing fields use built-in defaults.
; Stock parts have no effects. Add lines to override or add effects, then press F3.
[part_effects]
; muzzle.suppressor = damage=2
; barrel.long = ads=10 move=-4

; Keybinds. One action per line. F8 is fixed for mod on/off.
; bolt-on-keys.ini is only a fallback for actions missing from [keys].
; Optional keys keep built-in defaults; add a line here by name to change one.
; Optional names: toggle, selfcheck, dump_boxes, editor_photo, editor_card, editor_background, editor_zoom_in, editor_zoom_out.
[keys]
open_editor = F1
reload = F3
mod_toggle = F8
quick_cycle = F9
stats_readout = F10

; Editor keys (active while F1 panel is open). 1-9 pick slots 0-8; 0 picks slot 9 (Paint).
editor_up = Up
editor_down = Down
editor_left = Left
editor_right = Right
editor_stage = Enter
editor_remove = Backspace
editor_compare = C
editor_save = S
editor_escape = Esc
```

- `mod_enabled`: master switch. `0` turns the mod off: stock sounds, models,
  stats and no stream overrides. The mod still loads and logs
  `mod disabled by settings.ini`.
- `only_listed`: `1` allows only guns set to `1` under `[guns]`; `0` allows
  every gun except ones set to `0`.
- `[extras]`: optional features. `badge` defaults to `1` (on); `photo_mode`
  and `loadout_card` default to `0` (off). Missing lines keep those defaults;
  bad `photo_mode`/`loadout_card` values fall back to off and a bad `badge`
  value falls back to on, each with a warning in `logs\bolt-on.log`; duplicate
  extra lines warn and the later valid value wins. F3 reload picks up edits;
  F8 and editor saves keep the section and its comments. Old
  `reticle_choice = 1` lines warn once and are ignored; guns use the normal
  game reticle.
  - `badge`: shows the small low-opacity, click-through **BOLT-ON ON**
    indicator in the top-right corner while the mod is enabled and effects are
    active. It takes no input, does not flicker or cover the gun/crosshair, and
    hides on F8 off. Set `badge = 0` and press F3 to turn it off.
  - `photo_mode`: turns on the **Photo** button and **P** key, photo framing,
    **B** background cycle and **Enter**/**S** photo PNG save. When off, photo
    mode is hidden and not drawn, and its keys do nothing.
  - `loadout_card`: turns on the **Loadout Card** button and **L** key, and
    lets the card PNG renderer run. When off, both do nothing and no card
    drawing code runs.
  - Core features are always on and not gated by `[extras]`: side-by-side
    compare (**C**), F9 quick cycle, F10 stats readout, `[part_effects]`, the
    laser, optic zoom and stats.
- `[guns]`: exceptions only. Every gun is on by default, the same set as the
  old 59-line list of `= 1` entries. Add a gun name `= 0` to keep that gun
  stock, or `= 1` to turn it back on. Any gun not listed stays on by default
  when `only_listed = 0`. An old `settings.ini` with the full 59-line list still
  loads the same way and logs one short warning, not 59. Gun names are read
  case-insensitively with surrounding spaces ignored; the last duplicate wins.
- The per-gun attachment options are not listed in `settings.ini`. Which slots
  a gun can take comes from its family and the `[gun_slots]` class rows in
  `config.toml`. The `laser` slot fits `smg`, `rifle`, `sniper`, `lmg` and `shotgun`; the
  new slots fit `bipod` (smg, rifle, sniper, lmg), `bayonet` (smg, rifle,
  sniper, shotgun), `flashlight` (all six families) and `grenade_launcher`
  (smg, rifle, shotgun). Class rows add the slots each class can take, and the
  family fit rules still apply on top. `settings.ini` only controls whether the
  gun is allowed at all.
- `[part_effects]`: optional overrides for part effects. The 46 non-stock
  parts with effects have built-in defaults in code; stock parts have no
  effects. The shipped file has an empty section with commented examples. Add
  `part_id = field=value` lines to override one field or add an effect, then
  press F3. Missing lines or fields use the built-in defaults, so an empty or
  missing section gives the same effects as before. A line overrides only the
  fields it names, not the whole part. You can add an effect for a stock part
  or a field not in the defaults.
  - `damage`, `accuracy`, `handling`, `range`: menu-bar changes in 0-10 bar
    points, clamped to -10..10. Raw damage scales by 4% per Damage point.
  - `plan_damage`, `plan_range`: changes to the plan's damage and range stat
    percentages (the catalogue calls these `damage` and `range`), clamped to
    -1000..1000.
  - `ads`, `move`, `noise`, `recoil`, `spread`, `reload`, `capacity`: plan
    percentage changes, clamped to -1000..1000.
  - `zoom`: absolute optic zoom, clamped to 1..8. `pen`: absolute armour
    piercing, clamped to 0..100.
  - Unknown part ids, unknown fields and bad or non-finite numbers are ignored
    with a warning in `logs\bolt-on.log`; bad values never zero a stat. Valid
    out-of-range numbers are clamped.
  - An old `settings.ini` with the full 42-line table still loads the same
    effects and logs one short warning, not 42; the four new parts use their
    built-in defaults. F3 reloads edits; removing the section returns to the
    built-in defaults. F8 and the editor keep the table and its comments intact
    when saving.
  - Example: make the suppressor give +2 Damage instead of -0.3, while keeping
    its other built-in values: `muzzle.suppressor = damage=2`.
  - Built-in defaults (same parts, fields and values as the old shipped table):

```ini
[part_effects]
muzzle.suppressor = damage=-0.3 accuracy=0.3 handling=-0.4 range=-0.8 plan_damage=-8 ads=6 move=-3 noise=-55 recoil=-12 plan_range=-12
muzzle.oilcan = damage=-0.2 accuracy=0.1 handling=-0.2 range=-1.2 plan_damage=-5 ads=3 move=-1 noise=-45 recoil=-6 plan_range=-18
muzzle.compensator = damage=0 accuracy=0.8 handling=-0.2 range=0 ads=2 move=-1 noise=8 recoil=-18 spread=6
muzzle.brake = damage=0 accuracy=0.6 handling=-0.4 range=-0.2 move=-2 noise=25 recoil=-24 spread=5
muzzle.flashhider = damage=0 accuracy=0.4 handling=0 range=0 noise=5 recoil=-4 spread=-6
muzzle.choke = damage=0 accuracy=0.4 handling=-0.3 range=0.6 ads=5 move=-1 plan_range=8 spread=-10
barrel.long = damage=0.3 accuracy=0.5 handling=-1 range=1.6 plan_damage=6 ads=10 move=-4 noise=8 plan_range=18
barrel.short = damage=-0.2 accuracy=-0.6 handling=1.2 range=-1.2 ads=-12 move=5 noise=5 plan_range=-14 spread=8
barrel.heavy = damage=0 accuracy=1 handling=-1.1 range=0.2 ads=12 move=-6 recoil=-14 spread=-8
barrel.light = damage=0 accuracy=-0.4 handling=0.9 range=-0.2 ads=-6 move=8 recoil=8 spread=4
barrel.match = damage=0 accuracy=1.1 handling=-0.4 range=0.8 ads=4 move=-2 plan_range=8 spread=-10
optic.reddot = damage=0 accuracy=0 handling=0 range=0 ads=-8 move=-2 spread=-4 zoom=1.2
optic.holo = damage=0 accuracy=0 handling=0 range=0 ads=-6 move=-2 spread=-5 zoom=1.4
optic.prism2x = damage=0 accuracy=0 handling=0 range=0 ads=4 plan_range=10 spread=-8 zoom=2
optic.scope4x = damage=0 accuracy=0 handling=0 range=0 ads=14 plan_range=25 spread=-14 zoom=4
optic.scope8x = damage=0 accuracy=0 handling=0 range=0 ads=28 move=-4 plan_range=40 spread=-18 zoom=8
optic.thermal = damage=0 accuracy=0 handling=0 range=0 ads=16 move=-4 plan_range=30 spread=-10 zoom=3
optic.nightvision = damage=0 accuracy=0 handling=0 range=0 ads=4 move=-2 plan_range=8 spread=-2 zoom=1.6
optic.canted = damage=0 accuracy=0 handling=0 range=0 ads=-6 move=-1 spread=-2
optic.micro = damage=0 accuracy=0 handling=0 range=0 ads=-7 move=-1 spread=-1 zoom=1.1
underbarrel.angled = damage=0 accuracy=0.5 handling=0.4 range=0 ads=-5 move=-2 recoil=-8 spread=-4
underbarrel.vertical = damage=0 accuracy=0.8 handling=-0.3 range=0 ads=4 move=-2 recoil=-14 spread=-2
underbarrel.bipod = damage=0 accuracy=0.4 handling=-1 range=0.3 ads=10 move=-8
underbarrel.laser = damage=0 accuracy=0.5 handling=0 range=0 move=-1
underbarrel.flashlight = damage=0 accuracy=0 handling=-0.1 range=0 move=-2
underbarrel.sling = damage=0 accuracy=0 handling=0.6 range=0 ads=-6 move=2 reload=5
laser.dbla = damage=0 accuracy=0.6 handling=-0.1 range=0 move=-1 spread=-5
magazine.extended = damage=0 accuracy=0 handling=-0.2 range=0 move=-2 reload=12 capacity=60
magazine.drum = damage=0 accuracy=-0.3 handling=-1.5 range=0 ads=12 move=-10 reload=45 capacity=150
magazine.quickdraw = damage=0 accuracy=0 handling=0.4 range=0 reload=-25 capacity=-15
magazine.taped = damage=0 accuracy=-0.2 handling=-0.5 range=0 move=-4 reload=40 capacity=100
magazine.belt = damage=0 accuracy=-0.3 handling=-0.7 range=0 ads=3 move=-5 reload=20 capacity=100
stock.heavy = damage=0 accuracy=1 handling=-1.2 range=0 ads=14 move=-8 recoil=-20
stock.light = damage=0 accuracy=-0.5 handling=1 range=0 ads=-12 move=6 recoil=10
stock.folding = damage=0 accuracy=-0.3 handling=0.7 range=0 ads=-8 move=4 recoil=6
stock.riser = damage=0 accuracy=0.6 handling=-0.2 range=0.4 ads=4 plan_range=8 spread=-8
stock.skeleton = damage=0 accuracy=-0.2 handling=0.8 range=0 ads=-6 move=7 recoil=4
ammo.ap = damage=-0.4 accuracy=0 handling=-0.2 range=0.8 plan_damage=-8 plan_range=10 pen=2
ammo.hollow = damage=0.7 accuracy=0 handling=-0.1 range=-0.6 plan_damage=14 plan_range=-10 pen=0
ammo.tracer = damage=-0.1 accuracy=0.4 handling=0 range=0.2 plan_damage=-2 spread=-5 pen=1
ammo.rubber = damage=-2.5 accuracy=0 handling=0.6 range=-0.5 plan_damage=-45 noise=-10 recoil=-10 pen=0
ammo.subsonic = damage=-0.2 accuracy=0.2 handling=-0.2 range=-1 plan_damage=-5 noise=-25 plan_range=-15 pen=1
bipod.harris = damage=0 accuracy=0.8 handling=0.3 range=0 ads=8 move=-5 recoil=-4 spread=-8
bayonet.blade = damage=0 accuracy=0 handling=-0.2 range=0 ads=2 move=-1 recoil=-2
flashlight.torch = damage=0 accuracy=0 handling=-0.1 range=0 move=-2
grenade_launcher.m203 = damage=0 accuracy=0 handling=-1.2 range=0 ads=8 move=-5 recoil=-6
```

- `[keys]`: keybinds, one action per line, with the same action names as
  `bolt-on-keys.ini`. The shipped file lists only the core keys: global
  `open_editor`, `reload`, `mod_toggle`, `quick_cycle`, `stats_readout`, and
  editor `editor_up`, `editor_down`, `editor_left`, `editor_right`,
  `editor_stage`, `editor_remove`, `editor_compare`, `editor_save`,
  `editor_escape`. Optional keys `toggle` (F2), `selfcheck` (F5), `dump_boxes`
  (F7), `editor_photo` (P), `editor_card` (L), `editor_background` (B),
  `editor_zoom_in` (+) and `editor_zoom_out` (-) still work at their built-in
  defaults; add a line under `[keys]` by name to change one. The optional
  editor keys only act while their `[extras]` switch is on, as before.
  `mod_toggle` is fixed to F8; another value warns and keeps F8. Unknown actions
  and unknown keys warn in the log and keep the default. Duplicate action lines
  warn and the later valid value wins. A key already used by another action
  (including the fixed F8, F1 or another editor key) warns and keeps the
  default, so two actions never fire from one key. `bolt-on-keys.ini` is only a
  fallback: it is read for actions missing from `[keys]`, so old installs that
  have no `[keys]` section keep working. F3 reload picks up key edits. F8 and
  editor saves keep `[keys]` and its comments intact. `stand_in_model` is also
  accepted in `[keys]` (or the fallback file).

A missing file or a bad value falls back to the safe default (enabled and all
guns allowed at top level; badge on, editor extras off and all keys default)
with a warning in `logs\bolt-on.log`; it never crashes. The attachment editor
header shows whether the mod is on and whether the held gun is allowed.

### Hotkeys and reload

- **F8** flips `mod_enabled`, writes the new value back to `settings.ini`
  (keeping comments, `[extras]`, `[part_effects]` and `[keys]`), and logs the
  new state. Turning it off mid-game restores stock weapons, models, stats and
  sounds right away.
- **F9** is the quick-test part cycle on the held gun. With the mod on and an
  allowed gun held, each press moves through all 14 slots to the next slot that
  has choices for that gun, fits the next valid part in that slot, applies stats, model and sound at
  once, and shows a short on-screen line such as `Muzzle: Suppressor`. Slots
  run in the editor order and wrap back to the start. It uses the same fit
  rules as the editor (family and conflicts), so it does not cycle optic zoom
  on its own; the normal optic zoom for the fitted optic applies. F9 saves to
  `config.toml`, the same file the editor writes, so the choice survives a
  restart and **F3** reloads it. `settings.ini` stays the master switch and
  per-gun allow list. If the mod is off, no gun is held, or the gun is not
  allowed, F9 does nothing.
- **F10** writes one compact stats block for the held gun to
  `logs\bolt-on.log` and shows `Stats: <gun> -> log` on screen. The block has
  the gun name, the build (all 14 slots with fitted part name or `empty`),
  Damage, Accuracy, Handling and Range out of 10 with stock, fitted and
  difference, hidden raw damage and minimum raw damage per shot with stock,
  fitted and difference, and the fitted optic zoom. It uses the same
  calculation as the stats panel. If the gun is not in the weapon database, it
  logs a plain "not in the weapon database" line instead of guessing. It does
  nothing when the mod is off, no gun is held, or the gun is not allowed. See
  [docs/GUIDE.md](docs/GUIDE.md#stats-and-part-effects).
- **F3** reloads `settings.ini` (plus keys, models, sounds and `config.toml`)
  so edits apply without a restart, including `[extras]`, `[keys]` and
  `[part_effects]` edits. It restores every applied gun to stock before
  applying the reloaded loadout, so stat changes never stack.
- **F1** opens the attachment editor and logs the current plan and keys.
- F9 default is `quick_cycle = F9` and F10 default is `stats_readout = F10` in
  `settings.ini` `[keys]`. Rebind either if the game overlay uses it; they are
  separate from the other built-in global defaults (F1, F2, F3, F5, F7, the
  fixed F8, and the BBC-mods F4/F6 keys).

## Keybinds

| Key | Action |
| --- | --- |
| F1 | Open the attachment editor |
| F2 | Toggle attachments on/off |
| F3 | Reload settings, keys, models and sounds |
| F5 | Start or stop the 58-part self-check |
| F7 | Start or stop the model box dump |
| F8 | Flip `mod_enabled` in `settings.ini` |
| F9 | Quick-test parts on the held gun (no editor) |
| F10 | Write the held gun's stats block to `logs\bolt-on.log` |

Editor keys (active while the F1 panel is open; `P`, `L`, `B` and `Enter`/`S` photo save only work when their `[extras]` switch is `1`):

| Key | Action |
| --- | --- |
| Up / Down | Move between slots |
| Left / Right | Move between parts in the slot |
| 1 to 9 / 0 | Pick slots 0 to 8 / slot 9 (Paint); use Up/Down or click for the four new slots |
| Enter | Stage the highlighted part |
| Backspace | Remove the part in the selected slot |
| C | Open or close side-by-side compare |
| P | Open or close photo mode |
| L | Save a loadout card |
| B | Cycle the photo background (photo mode) |
| Enter or S | Save a photo PNG (photo mode) |
| + / - | Zoom in or out (photo mode) |
| Esc | Close compare first, then the panel |

The shipped `<Larp>\mods\BoltOn\settings.ini` `[keys]` lists only the core keys: `open_editor`, `reload`, `mod_toggle`, `quick_cycle`, `stats_readout`, and editor `editor_up`, `editor_down`, `editor_left`, `editor_right`, `editor_stage`, `editor_remove`, `editor_compare`, `editor_save`, `editor_escape`. Optional keys `toggle` (F2), `selfcheck` (F5), `dump_boxes` (F7), `editor_photo` (P), `editor_card` (L), `editor_background` (B), `editor_zoom_in` (+) and `editor_zoom_out` (-) still work at their built-in defaults; add a line under `[keys]` by name to change one, then press F3 or restart. The optional editor keys only act while their `[extras]` switch is on. F8 (`mod_toggle`) is fixed. Duplicate action lines warn and the later valid value wins; a key already used by another action warns and keeps its default. `bolt-on-keys.ini` stays installed as a fallback and is read only for actions missing from `settings.ini` `[keys]`; the repo copy is [bolt-on-keys.ini](bolt-on-keys.ini). The built-in defaults avoid the BBC-mods First Person (F4) and Custom Radio (F6, Home, End, PgUp, PgDn, `[`, `]`) keys. F9 is `quick_cycle` and F10 is `stats_readout`; if the game overlay uses either key, rebind it in `[keys]`.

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

- First-run test plan and real-PC checks: [docs/GUIDE.md](docs/GUIDE.md#first-run-and-acceptance-checks).

Common fixes:

- **No Mod Settings > Bolt-On tab:** BBC-mods is not loaded. Check `bin\xinput1_4.dll` and `bin\bbc_mods.dll`; `tools\START-HERE.ps1` installs the bundled v0.7.46 loader when both are missing. Existing loader files are kept unless you pass `-ReplaceBbcMods`.
- **Wrong game path:** use the folder that holds `bin\larp.exe`, for example `C:\Larp`.
- **DLL blocked:** Windows or antivirus may block `BoltOn.dll`. Unblock the file or allow it, then install again.

## Docs and credits

- User guide, checks, stats, optics, laser, new slots, sounds and limits: [docs/GUIDE.md](docs/GUIDE.md).
- Open work and the dropped live reticle editor: [docs/ROADMAP.md](docs/ROADMAP.md).
- Model recipes, fit and audit: [docs/GUIDE.md](docs/GUIDE.md#attachment-models-and-recipes).
- Sounds: [docs/GUIDE.md](docs/GUIDE.md#sounds) and [sound-clips/SOUND-AUDIT.md](sound-clips/SOUND-AUDIT.md).
- **Credits:** BBC-mods by fxceless, including the bundled unmodified `bbc-mods/bbc-mods-universal-0.7.46.zip` (GPL-3.0). See [CREDITS.md](CREDITS.md), [bbc-mods/NOTE.md](bbc-mods/NOTE.md) and the full attachment model sources and licences in [docs/ASSET-CREDITS.md](docs/ASSET-CREDITS.md).
- **Licence:** GPL-3.0-or-later. See [LICENSE](LICENSE). Bolt-On is not affiliated with LarpCity.
