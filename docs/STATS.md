# Bolt-On gun stats and attachment effects

This page records what was found in GTA VI 1.0.2.1 memory and what the mod
writes, so Nate can tune the part effects.

## What is in game memory

Verified against public GTA VI 1.0.2.1 research (Kerosene, `research/weapons/NOTES.md`,
checked in game with an assault rifle `298D4E30`):

- weapon definition lookup: RVA `0x0081790`, entry bytes
  `41 57 41 56 41 54 56 57 53 48 83 EC 28 85 C9 0F`
  (`CWeaponInfoManager`, takes the weapon hash in `ecx`);
- `CWeaponInfo = [definition + 0x28]`;
- accuracy stats block = `[CWeaponInfo + 0x68]`;
- verified `f32` fields in that block:

| Offset | Field | Effect in game |
| --- | --- | --- |
| `+0x24` | `AccuracySpread` | base bullet spread; lower is tighter |
| `+0x50` | `RecoilAccuracyMax` | bloom cap; lower is tighter |
| `+0x54` | `RecoilErrorTime` | kept at baseline by Bolt-On |
| `+0x58` | `RecoilRecoveryRate` | kept at baseline by Bolt-On |
| `+0x5C` | bloom per shot | bloom growth per shot; lower is tighter |

The block is per weapon type and holds plain writable floats. Kerosene verified
in game that writing `+0x24` and `+0x50` changes real shot spread and bloom, and
restoring puts the old values back.

### Raw damage per shot

Public GTA VI 1.0.2.1 Cheat Engine table `GTA6_VIctory_v2.0.CT` (FearLess
Revolution thread 41660, post by `neoru_droid`, 2026-12-07) walks the weapon
catalog and writes the raw damage fields for its "One-Shot Bullets (100x
Damage)" script. It uses this chain:

- weapon definition from the catalog (`CWeaponInfoManager` lookup RVA
  `0x0081790`, or the catalog walk at `base + 0x0A922FC0` / `base + 0x0AB83EC0`);
- `CWeaponInfo = [definition + 0x28]`;
- weapon data block = `[CWeaponInfo + 0x10]`;
- `+0x0B0` raw damage per shot (`Damage`, `f32`);
- `+0x0B8` minimum raw damage (`dmgMin`, `f32`; the table writes it only when
  the stock value is greater than zero).

The table writes both fields and restores the saved values when its script is
disabled. Bolt-On uses the same chain through the verified lookup and writes
both fields, scaled by the same factor as the Damage bar. The stock values are
saved per weapon id and restored exactly.

### Fields not found

The four menu stat rows (Damage, Accuracy, Handling, Range out of 10) still have
no verified runtime address. They come from the item-catalog stat rows, not from
the accuracy block or the raw damage block. What was checked:

- public 1.0.2.1 Cheat Engine tables `gta6_v6.10.CT` and `GTA6_VIctory_v2.0.CT`:
  they edit raw damage, spread, recoil and fire rate, but not the menu stat
  rows;
- Kerosene `research/weapons/NOTES.md` and `src/weaponmods.cpp`: the verified
  runtime fields are the accuracy block and recoil states; the shop bars are
  read from the catalog file (`shopBars`), not written at runtime;
- VISE / letilav `docs/re-deep`: `CItemInfoManager` is at `.data:0x0A922F88`,
  item definitions live in `g_ItemDatabaseBase` at `0x0AB83EC0`, and an item
  definition has a meta pointer at `+0x10`; no runtime pointer or offset for
  the stat rows array is documented;
- PSO schema `0x756e62e7` (catalog root) has the stat rows array `0x5b4e9b84` at
  `+0x30` (item struct `0x2e4cd800`, 28 bytes: key `+0x00`, stat id `+0x04`,
  value `+0x08`), and item meta `0x78a842ad` has the stat row keys at `+0x50`.
  These are file/parser layouts, not verified runtime addresses. The runtime
  `CItemInfoManager` layout is not documented, and the runtime item meta layout
  differs from the PSO layout (for example `CModItemMeta` has slot hash at
  `+0x0C` and category hash at `+0x18`), so chasing those pointers in game
  would be an unverified guess;
- web and GitHub searches for `0x5b4e9b84`, `0x1e720953`, `0x756e62e7`,
  `0x0A922F88`, `0x0A922FC0` and GTA VI menu stat offsets found no public
  runtime offset.

Bolt-On does not guess these offsets. Non-optic parts change the real accuracy
block and raw damage in memory (so the gun behaves differently and deals
scaled damage). The Damage, Accuracy, Handling and Range menu bars are modelled
and shown in the editor for comparison, but the game's menu bars are not written
until a verified runtime offset or hook is found. A real PC test with a
memory-safe scan near the held weapon's item definition/meta is still needed for
the four menu bars. Weapon range (`WeaponRanges`) is also not written.

### Optics and zoom

No verified `CWeaponInfo` zoom or aimed-FOV field was found. Optics now drive
the real camera FOV through a checked camera frame hook (RVA `0x04A2_47E0`,
frame FOV at `+0x50`) while the game is aiming. The per-optic values are in
`[optic_zoom]` in `config.toml`; see `docs/OPTICS.md` for the research, the
values, the restore rules and the limits.

## Part effects (0-10 bars; tune in `settings.ini` `[part_effects]`)

Effects add to the gun's stock bars and clamp to 0-10. Raw damage per shot
scales by 4% per Damage-bar point and stays at least 1; the real `+0x0B0` and
`+0x0B8` fields are written with that scaled value. Optics, charm and paint
have zero menu-bar effect. Optics drive the camera zoom through `[optic_zoom]`
and the camera FOV hook; see `docs/OPTICS.md`.

### Tune table in `settings.ini`

Edit `[part_effects]` in `settings.ini` to change part effects without editing
code. Each line has a part id and space-separated `field=value` pairs:

```ini
[part_effects]
; one line per part
muzzle.suppressor = damage=2 accuracy=0.3 handling=-0.4 range=-0.8 plan_damage=-8 ads=6 move=-3 noise=-55 recoil=-12 plan_range=-12
```

Fields:

- `damage`, `accuracy`, `handling`, `range`: menu-bar changes in 0-10 bar
  points (clamped to -10..10). These feed the editor panel, preview and
  compare, the F10 readout, and the real applied stats.
- `plan_damage`, `plan_range`: the plan's damage and range percentage changes
  (the catalogue names them `damage` and `range`), clamped to -1000..1000.
- `ads`, `move`, `noise`, `recoil`, `spread`, `reload`, `capacity`: plan
  percentage changes, clamped to -1000..1000.
- `zoom` (clamped to 1..8) and `pen` (clamped to 0..100): absolute values.

The shipped `settings.ini` lists every non-stock part that has an effect with
its current default values. Missing parts and missing fields use the built-in
defaults below; an old `settings.ini` without `[part_effects]` works
unchanged. Unknown part ids, unknown fields and bad numbers are ignored with a
warning in `logs\bolt-on.log`; valid out-of-range numbers are clamped. Bad
values never crash or zero a stat. F3 reloads the table, and F8 keeps it and
its comments intact. Only the listed defaults stay in code; editing the table
changes the stats, plan, game write, F10 readout, editor preview and compare.

| Part id | Damage | Accuracy | Handling | Range |
| --- | ---: | ---: | ---: | ---: |
| `muzzle.suppressor` | -0.3 | +0.3 | -0.4 | -0.8 |
| `muzzle.oilcan` | -0.2 | +0.1 | -0.2 | -1.2 |
| `muzzle.compensator` | 0 | +0.8 | -0.2 | 0 |
| `muzzle.brake` | 0 | +0.6 | -0.4 | -0.2 |
| `muzzle.flashhider` | 0 | +0.4 | 0 | 0 |
| `muzzle.choke` | 0 | +0.4 | -0.3 | +0.6 |
| `barrel.long` | +0.3 | +0.5 | -1.0 | +1.6 |
| `barrel.short` | -0.2 | -0.6 | +1.2 | -1.2 |
| `barrel.heavy` | 0 | +1.0 | -1.1 | +0.2 |
| `barrel.light` | 0 | -0.4 | +0.9 | -0.2 |
| `barrel.match` | 0 | +1.1 | -0.4 | +0.8 |
| `underbarrel.angled` | 0 | +0.5 | +0.4 | 0 |
| `underbarrel.vertical` | 0 | +0.8 | -0.3 | 0 |
| `underbarrel.bipod` | 0 | +0.4 | -1.0 | +0.3 |
| `underbarrel.laser` | 0 | +0.5 | 0 | 0 |
| `laser.dbla` | 0 | +0.6 | -0.1 | 0 |
| `underbarrel.flashlight` | 0 | 0 | -0.1 | 0 |
| `underbarrel.sling` | 0 | 0 | +0.6 | 0 |
| `magazine.extended` | 0 | 0 | -0.2 | 0 |
| `magazine.drum` | 0 | -0.3 | -1.5 | 0 |
| `magazine.quickdraw` | 0 | 0 | +0.4 | 0 |
| `magazine.taped` | 0 | -0.2 | -0.5 | 0 |
| `magazine.belt` | 0 | -0.3 | -0.7 | 0 |
| `stock.heavy` | 0 | +1.0 | -1.2 | 0 |
| `stock.light` | 0 | -0.5 | +1.0 | 0 |
| `stock.folding` | 0 | -0.3 | +0.7 | 0 |
| `stock.riser` | 0 | +0.6 | -0.2 | +0.4 |
| `stock.skeleton` | 0 | -0.2 | +0.8 | 0 |
| `ammo.ap` | -0.4 | 0 | -0.2 | +0.8 |
| `ammo.hollow` | +0.7 | 0 | -0.1 | -0.6 |
| `ammo.tracer` | -0.1 | +0.4 | 0 | +0.2 |
| `ammo.rubber` | -2.5 | 0 | +0.6 | -0.5 |
| `ammo.subsonic` | -0.2 | +0.2 | -0.2 | -1.0 |

Stock parts (`.none`, `.standard`, `.irons`), optics, charm and paint: zero
menu-bar effect. Optics have a camera zoom value in `docs/OPTICS.md`.

`laser.dbla` is the dedicated `laser` slot part (price 300, spread -5,
move -1 in the catalogue). Its Accuracy +0.6 / Handling -0.1 bars are the
menu-card mapping; the real visible beam and dot are described in
[`LASER.md`](LASER.md). `laser.none` is stock and changes no stat.

### Accuracy block scaling

For an Accuracy-bar delta `d` (clamped to -3..+3 points):

- `AccuracySpread` × `(1 - 0.08 * d)`
- `RecoilAccuracyMax` × `(1 - 0.06 * d)`
- bloom per shot × `(1 - 0.07 * d)`

All scaled values stay finite and positive. `RecoilErrorTime` and
`RecoilRecoveryRate` are written back at their read baseline values.

## Restore and no double-apply

The runtime keeps one stock baseline per weapon id (`baselines`) and the host
keeps the saved accuracy block and raw damage values per weapon id
(`saved_weapon`). A repeat apply always builds from the stock baseline, never
from already modified memory. Stock values are restored exactly when:

- a part comes off (loadout reload / F3),
- the mod is turned off with F8 or `settings.ini` (`mod_enabled = 0`),
- the held gun is not allowed by `settings.ini`,
- the held gun changes,
- F3 reloads keys/settings/config.

## F10 stats readout to the log

With the mod on and an allowed gun held, press **F10** (`stats_readout = F10`
in `settings.ini` `[keys]`, or fallback `bolt-on-keys.ini`). One press writes one block to `logs\bolt-on.log` and
shows `Stats: <gun name> -> log` on screen. The four menu stats use the same
`apply_effect` calculation as the editor stats panel. Stock values come from
the weapon database (Hillinger Heathen, Kozlov KZ-59 and Duke 556). The build
line lists every slot in editor order with its fitted part name, or `empty`
when no part is fitted; parts that do not fit the held gun's family are left
out. `Min raw damage` uses the weapon's game baseline and the same raw-damage
scaling as the stat write; `0.00` means the game exposes no separate minimum
value. `optic zoom` shows the fitted optic's zoom value, or `none`. When
`[extras] reticle_choice = 1`, the block also ends with `reticle: <choice>`
(`reticle: none` when no add-on optic is fitted). With the extra off (the
default), no reticle line is written.

Example block for Hillinger Heathen with suppressor, long barrel, scope 4x and
hollow point ammo:

```text
stats readout: Hillinger Heathen
build: Muzzle=Suppressor | Barrel=Long barrel | Optic=Scope 4x | Underbarrel=empty | Laser=empty | Magazine=empty | Stock=empty | Ammo=Hollow point | Charm=empty | Paint=empty
menu stats (0-10):
  Damage: stock 5.00, fitted 5.70, diff +0.70
  Accuracy: stock 6.20, fitted 7.00, diff +0.80
  Handling: stock 5.80, fitted 4.30, diff -1.50
  Range: stock 6.20, fitted 6.40, diff +0.20
raw damage per shot:
  Raw damage: stock 30.00, fitted 30.84, diff +0.84
  Min raw damage: stock 15.00, fitted 15.42, diff +0.42
optic zoom: 4.00
```

If the held gun is not in the weapon database, F10 logs one plain line instead
of guessed numbers:

```text
stats readout: "Unknown Test Gun" is not in the weapon database; no stats logged
```

When the mod is off, no gun is held, or the held gun is not allowed, F10 is a
quiet no-op: no log line and no on-screen line. The readout does no work unless
F10 is pressed, and log rotation is unchanged.

## Editor panel

The in-mod editor shows Damage, Accuracy, Handling and Range as bars out of 10
plus raw damage per shot (one decimal). The fitted values are current; the
hovered (or keyboard-focused) part is previewed with a brighter bar segment and
a `+`/`-` number beside each stat. Optics preview no menu-bar change; their
zoom is in `docs/OPTICS.md`. The laser slot shows its Accuracy and Handling
preview like any other fitted part.

The compare view (press **C** or click **Compare**) shows the same five rows
for both sides in the same order, using the same `stats::stock_for_name` +
`stats::apply_effect` calculation as the panel. The left side defaults to
Stock and the right side to Current build; either side can be switched to
Stock, Current build or Last compared. The middle column shows the change from
left to right (`+`/`-` to one decimal, `0.0` when equal). Both sides draw the
fitted attachment models and list the fitted part name per slot.

Stock baselines for the editor: Hillinger Heathen `5.0 / 6.2 / 5.8 / 6.2`,
raw `30.0`; Kozlov KZ-59 `5.4 / 5.2 / 5.2 / 6.5`, raw `20.0`; Duke 556
`5.0 / 6.0 / 5.8 / 6.2`, raw `25.0`. Other guns use a family placeholder for
display until their catalog entry is added; the runtime accuracy write still
uses the real block read from memory.
