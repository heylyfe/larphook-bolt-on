# Bolt-On settings.ini

The player settings file is `<Larp>\mods\BoltOn\settings.ini`. Install copies
it there and the mod pack ships it. Plain text; lines starting with `;` are
comments.

```ini
; Bolt-On settings. Change a value, then press F3 in game or restart.
; 1 = on, 0 = off
mod_enabled = 1

; Only allow guns listed below (1 = only the guns set to 1 can take attachments, 0 = every gun can, except the ones set to 0)
only_listed = 0

[guns]
; 1 = this gun can have attachments, 0 = this gun stays stock
Kozlov KZ-59 = 1

[part_effects]
; one line per part: part_id = field=value pairs
muzzle.suppressor = damage=-0.3 accuracy=0.3 handling=-0.4 range=-0.8 plan_damage=-8 ads=6 move=-3 noise=-55 recoil=-12 plan_range=-12

[reticles]
; one line per optic: optic_id = reticle
optic.reddot = dot
optic.holo = holo
```

- `mod_enabled`: master switch. `0` turns the mod off: stock sounds, models,
  stats and no stream overrides. The mod still loads and logs
  `mod disabled by settings.ini`.
- `only_listed`: `1` allows only guns set to `1` under `[guns]`; `0` allows
  every gun except ones set to `0`.
- `[guns]`: all 59 gun names from `config.toml`. `1` allows attachments, `0`
  keeps that gun stock.
- The per-gun attachment options are not listed in `settings.ini`. Which slots
  a gun can take comes from its family and the `[gun_slots]` class rows in
  `config.toml`; the new `laser` slot is in the pistol, revolver, smg,
  assault-rifle, shotgun, sniper and machine-gun class rows, while the
  catalogue fit rules enable it only for `smg`, `rifle`, `sniper` and `lmg`.
  `settings.ini` only controls whether the gun is allowed at all.
- `[part_effects]`: optional part effect tune table. One line per part, with
  `part_id = field=value` pairs separated by spaces. The shipped file lists
  every non-stock part that has a stats effect using its current default
  values; missing lines or fields fall back to the built-in defaults, so an
  old `settings.ini` without this section behaves the same as before.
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
  - The table applies to the editor stats and preview/compare, the stats
    panel, game-applied stats, and the F10 readout. F3 reloads edits. F8 and
    the editor keep the table and its comments intact when saving.
  - Example: make the suppressor give +2 Damage instead of -0.3, while keeping
    its other built-in values:
    `muzzle.suppressor = damage=2` (missing fields stay built-in).
- `[reticles]`: optional per-optic reticle choice. One line per optic,
  `optic_id = reticle`. Choices are `crosshair`, `dot`, `holo`, `chevron` and
  `ring`. The optic list itself stays in `config.toml`; this table only picks
  the reticle for a fitted add-on optic. Missing optics use their built-in
  default (`optic.reddot`, `optic.canted` and `optic.micro` use `dot`;
  `optic.holo` uses `holo`; `optic.prism2x` uses `chevron`; the scopes,
  thermal and night vision use `crosshair`). Unknown optic ids, non-optic ids
  and bad values are ignored with a warning in `logs\bolt-on.log`; a bad value
  falls back to that optic's default. The chosen reticle is drawn in the F1
  editor preview, side-by-side compare, photo mode, loadout card and optic
  slot card, and is recorded in the log and the F10 readout. It is not yet drawn over the live
  aimed view. F3 reloads edits; F8 and editor saves keep the table and its
  comments intact.

## Hotkeys and reload

- **F8** flips `mod_enabled`, writes the new value back to `settings.ini`
  (keeping comments, the `[part_effects]` table and the `[reticles]` table),
  and logs the new state. Turning it off mid-game restores stock weapons,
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
  so edits apply without a restart, including `[part_effects]` and `[reticles]`
  edits. It restores every applied gun to stock before applying the reloaded
  loadout, so stat changes never stack.
- **F10** writes one compact stats block for the held gun to
  `logs\bolt-on.log` and shows `Stats: <gun> -> log` on screen. The block has
  the gun name, the build (each slot with its fitted part name or `empty`),
  Damage, Accuracy, Handling and Range out of 10 with stock, fitted and
  difference, hidden raw damage and minimum raw damage per shot with stock,
  fitted and difference, the fitted optic zoom and the chosen reticle
  (`reticle: dot`, or `reticle: none` when no add-on optic is fitted). It uses
  the same calculation as the stats panel. If the gun is not in the weapon database,
  it logs a plain "not in the weapon database" line instead of guessing. It
  does nothing when the mod is off, no gun is held, or the gun is not
  allowed. See [STATS.md](STATS.md).
- **F9** default is `quick_cycle = F9` and **F10** default is
  `stats_readout = F10` in `bolt-on-keys.ini`. Rebind either if the game
  overlay uses it; they are separate from the other global defaults (F1, F2,
  F3, F5, F7, the fixed F8, and the BBC-mods F4/F6 keys). The same file also
  lists every editor key with its default, active only while the F1 panel has
  focus.

Gun stat fields, part effects and the verified memory path are documented in
[STATS.md](STATS.md).

A missing file or a bad value falls back to enabled (all guns allowed) with a
warning in `logs\bolt-on.log`; it never crashes. The attachment editor header
shows whether the mod is on and whether the held gun is allowed.
