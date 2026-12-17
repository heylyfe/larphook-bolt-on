# Bolt-On settings.ini

The player settings file is `<Larp>\mods\BoltOn\settings.ini`. Install copies
it there and the mod pack ships it. Plain text; lines starting with `;` are
comments.

```ini
; Bolt-On settings. Change a value, then press F3 in game or restart.
; 1 = on, 0 = off
mod_enabled = 1

; 1 = only guns set to 1 in [guns] can take attachments; 0 = all guns except ones set to 0.
only_listed = 0

; Optional editor extras. All default off; core features stay on.
[extras]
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
- `[extras]`: optional editor extras. Both default to `0` (off), so a fresh
  install has only the core features. Missing lines and bad values fall back to
  off with a warning in `logs\bolt-on.log`; duplicate extra lines warn and the
  later valid value wins. F3 reload picks up edits; F8 and editor saves keep
  the section and its comments. Old `reticle_choice = 1` lines warn once and
  are ignored; guns use the normal game reticle.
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
  `config.toml`; the new `laser` slot is in the pistol, revolver, smg,
  assault-rifle, shotgun, sniper and machine-gun class rows, while the
  catalogue fit rules enable it only for `smg`, `rifle`, `sniper` and `lmg`.
  `settings.ini` only controls whether the gun is allowed at all.
- `[part_effects]`: optional overrides for part effects. The 42 non-stock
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
    effects and logs one short warning, not 42. F3 reloads edits; removing the
    section returns to the built-in defaults. F8 and the editor keep the table
    and its comments intact when saving.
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
  editor keys only act while their `[extras]` switch is on, as before. `mod_toggle` is fixed to F8; another value warns and keeps F8.
  Unknown actions and unknown keys warn in the log and keep the default.
  Duplicate action lines warn and the later valid value wins. A key already
  used by another action (including the fixed F8, F1 or another editor key)
  warns and keeps the default, so two actions never fire from one key.
  `bolt-on-keys.ini` is only a fallback: it is read for actions missing from
  `[keys]`, so old installs that have no `[keys]` section keep working. F3
  reload picks up key edits. F8 and editor saves keep `[keys]` and its comments
  intact. `stand_in_model` is also accepted in `[keys]` (or the fallback file).

## Hotkeys and reload

- **F8** flips `mod_enabled`, writes the new value back to `settings.ini`
  (keeping comments, `[extras]`, `[part_effects]` and `[keys]`), and logs the
  new state. Turning it off mid-game restores stock weapons,
  models, stats and sounds right away.
- **F9** is the quick-test part cycle on the held gun. With the mod on and an
  allowed gun held, each press moves to the next slot that has choices for that
  gun, fits the next valid part in that slot, applies stats, model and sound at
  once, and shows a short on-screen line such as `Muzzle: Suppressor`. Slots
  run in the editor order and wrap back to the start. It uses the same fit
  rules as the editor (family and conflicts), so it does not cycle optic zoom
  on its own; the normal optic zoom for the fitted optic applies.
- **F9 saves to `config.toml`**, the same file the editor writes, so the choice
  survives a restart and **F3** reloads it. `settings.ini` stays the master
  switch and per-gun allow list. If the mod is off, no gun is held, or the gun
  is not allowed, F9 does nothing.
- **F3** reloads `settings.ini` (plus keys, models, sounds and `config.toml`)
  so edits apply without a restart, including `[extras]`, `[keys]` and
  `[part_effects]` edits. It restores every applied gun to stock before
  applying the reloaded loadout, so stat changes never stack.
- **F10** writes one compact stats block for the held gun to
  `logs\bolt-on.log` and shows `Stats: <gun> -> log` on screen. The block has
  the gun name, the build (each slot with its fitted part name or `empty`),
  Damage, Accuracy, Handling and Range out of 10 with stock, fitted and
  difference, hidden raw damage and minimum raw damage per shot with stock,
  fitted and difference, and the fitted optic zoom. It uses the same
  calculation as the stats panel. If the gun is not in the weapon database,
  it logs a plain "not in the weapon database" line instead of guessing. It
  does nothing when the mod is off, no gun is held, or the gun is not
  allowed. See [STATS.md](STATS.md).
- **F9** default is `quick_cycle = F9` and **F10** default is
  `stats_readout = F10` in `settings.ini` `[keys]`. Rebind either if the game
  overlay uses it; they are separate from the other built-in global defaults
  (F1, F2, F3, F5, F7, the fixed F8, and the BBC-mods F4/F6 keys). The shipped
  `[keys]` lists the core global keys and the core editor keys (arrows, stage,
  remove, compare, save, escape), active only while the F1 panel has focus.
  Optional global keys (F2, F5, F7) and optional editor keys (P, L, B, +, -)
  keep their built-in defaults and can be added to `[keys]` by name.
  `bolt-on-keys.ini` remains installed as the fallback for missing actions.

Gun stat fields, part effects and the verified memory path are documented in
[STATS.md](STATS.md).

A missing file or a bad value falls back to the safe default (enabled and
all guns allowed at top level; all extras off and all keys default) with a
warning in `logs\bolt-on.log`; it never crashes. The attachment editor header
shows whether the mod is on and whether the held gun is allowed.
