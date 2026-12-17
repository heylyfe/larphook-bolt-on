# Bolt-On: gun attachments mod (legacy LarpHook path)

> **Legacy path.** This document describes the old LarpHook Lua package
> (`main.lua` and `mod.toml`) and its `.larpmod` installer. LarpHook has no
> reliable weapon apply path, so the Lua `BoltOn.apply` returns `UNSUPPORTED`.
> The primary Bolt-On package is the BBC-mods native Windows DLL plugin in
> `native/bolt-on-mod` (`bin\mods\BoltOn.dll` via `bin\xinput1_4.dll`); see
> [GUIDE.md](GUIDE.md#plugin-and-file-paths). The BBC-mods install does not load `main.lua`.

Design for `larp.bolt-on`, the legacy LarpHook package that adds attachments to guns.
Every number below is final and lives in the catalogue.

Phase A1 is built in this repository and tested by the suite listed under
Phases.

Status on 2026-12-15: the package layout and `mod.toml` match LarpHook 0.5.0,
and LarpCity v1.3.1 loads LarpHook from `Larp\mods\` at startup (normal
`--execute` starts; `LARP_NO_MODS=1` turns mods off). In-game effects stay
blocked as [GUIDE.md](GUIDE.md#what-is-missing-and-legacy) records: no draw hook, no audio hook and no
verified weapon read/write path yet.

## What the game gives us

- `data/ttdb/weapons/ttdb_weapons.ttpf` (1.4 GB) and `weapon_liveries.ttpf`
  (740 MB) are texture page stores, not stat tables. Both start with `RDS5` and
  hold an `ETPF` index of texture pages, keyed by 64-bit texture hashes. Stat
  tables are not in these files.
- The archives next to the executable (`data.rpf`, `common.rpf` and 11 more)
  start with `RPF9`. No reader or writer for this title's archives is verified.
- The game executable has no words for attachment, optic, silencer or magazine.
  It has "livery", "weaponinfo", "WeaponReady", "WeaponReloading" and
  "weaponanimcontrollerdata". There is no attachment system to extend.
- LarpHook gives Lua, timers, events, storage, config and logs. It gives no
  weapon, player, frame or UI access. No mod can change a gun in game today.

So this mod owns the whole system: the parts, the rules and the numbers. It
only needs one thing from the game later: read and write a weapon's stat block.

## Chosen way to implement it

**One Lua package with a TOML catalogue, and one small applier interface.**

Reasons:

1. It runs with today's framework. No native build, no game hook, no risk.
2. All numbers sit in one table at the top of `main.lua`. A modder changes
   balance without touching logic.
3. The future native applier reads the same file. No second source of truth.
4. It is testable now: load the package, plan a loadout, check the sum. The game
   is not needed.

Rejected:

- **Native DLL that writes weapon stats now.** There is no verified way to
  reach a weapon. This would need guessed offsets, which the project forbids.
- **Replace the weapon table in an archive.** These files hold textures, not
  stats. A stats table, if one exists in an RPF9 archive, needs a verified
  reader and writer for this title. A bad write breaks the game with no
  rollback, and the change would outlive the mod.

### Phases

| Phase | Work | State |
|---|---|---|
| A1 | Catalogue, fit rules, stat maths, loadout planner | Built |
| A2 | Save and load loadouts per gun, text stat sheet | Built |
| B | Applier: write the planned stats to the real weapon | Blocked: needs a verified weapon read/write path |

The Bolt-On suite has 38 tests in `tests/bolt_on.rs`. Run
`cargo test --test bolt_on`. A1 and A2 share this one file,
so the suite size is stated once here. The test
`the_doc_lists_every_test_in_this_suite` fails when this number, or a test name
in the table below, does not match the file.

Phase B stays a stub that returns `UNSUPPORTED`. It never guesses.

### Phase B: the verified weapon path

The plan is in stages. Each stage has a gate. A gate is a test in this repo, or
a test that a person watches in the game. No gate passes on a guess.

| Stage | Work | Gate |
|---|---|---|
| B0 | Study `game_scarlett_master.exe` with no writes: follow the `weaponinfo` and weapon-state names to the code that reads a gun's stats. Write down the field order. | A field table, with each field tied to one number a player reads on screen |
| B1 | Read-only probe: a native test build logs one gun's capacity from memory. | The value matches the game screen for two guns, and again after a restart |
| B2 | One write with restore: capacity plus one, reload, see one more round, then restore. | The extra round shows, the restore brings the old count back, and no save file changes |
| B3 | Adapter: `weapon_stats` read, write and restore through the native interface, used by `BoltOn.set_target`. | One loadout changes one gun, and an unload puts it back |
| B4 | Journal and crash test. | Kill the game with a loadout on. The next start is stock |
| B5 | Turn on `apply` and remove `UNSUPPORTED`. | The sheet matches the gun in game for three loadouts |

Rules for every stage:

- Read first. No write before B1 passes twice.
- A field counts as verified only when two separate readings agree with the
  screen. One reading is not proof.
- Memory only. The mod never writes a save file and never writes an archive.
- The game capability stays off on any build hash that `compatibility.toml` does
  not know.
- A failed restore logs the old and the new value, and the journal keeps the
  entry for another try.

State: B0 started on 2026-12-11. B1 to B5 wait for a field table and a game
session.

### B0 findings so far (2026-12-11, read only)

Build studied: `game_scarlett_master.exe`, 120,181,760 bytes, PE32+, image base
`0x140000000`, hash `3a8cd33b3575`. This build is not in `compatibility.toml`,
so every game capability stays off. All addresses below fit this file only, and
ASLR moves them at run time.

- The string `weaponinfo` sits at VA `0x14677ea86`. One function returns it:
  `0x1458150a0` (`lea rax, [rip+0xf699df]; ret`).
- The block is a vtable, not a table of records. It starts at `0x1463e3630`,
  holds 15 entries, and ends with a null at `0x1463e36a8`. The six entries
  before `0x1463e3660` are `0x1432cd8b0`, `0x145afbc80` (a jump to
  `0x141d45680`), `0x1432cda70`, `0x141d45750`, and `0x145955790` twice, a
  function that is only `ret`. The entries from `0x1463e3660`:

  | Slot | Value | Disassembly gives |
  |---|---|---|
  | `0x1463e3660` | `0x140a790c0` | a real function, not a getter |
  | `0x1463e3668` | `0x1432cdad0` | `lea rax, [rip+0x34adf0e]; ret`, returns `Weapons` |
  | `0x1463e3670` | `0x145815080` | returns `_common` |
  | `0x1463e3678` | `0x1432cdae0` | `mov ax, 0x22; ret`, returns 34 |
  | `0x1463e3680` | `0x1432cdaf0` | writes `0x6008fa03` at `[rdx]`, returns `rdx` |
  | `0x1463e3688` | `0x1458150a0` | returns `weaponinfo` |
  | `0x1463e3690` | `0x1432cdb00` | returns `something` |
  | `0x1463e3698` | `0x140004870` | `mov al, 1; ret`, always true |
  | `0x1463e36a0` | `0x14542c5c0` | walks a pointer array at `[rcx+0x20]`, count at `[rcx+0x1c]`, and calls slot `+0x10` of each element |

- The constructor is `0x1432cd710`. It installs two vtables:
  `lea rax, [rip+0x3115f10]` gives `0x1463e3630` and stores it at `[rcx-0x98]`;
  `lea rdx, [rip+0x3115f89]` gives `0x1463e36b0` and stores it at `[rcx]`. So the
  object has two bases `0x98` apart. The second vtable at `0x1463e36b0` has
  four entries; its first entry is `0x1432cd710`, the constructor itself.
- The constructor also starts a list at `this+0x18` through `0x141dcf180` and
  frees a block at `this+0x20`. The cleanup entry `0x14542c5c0` uses the same
  fields, so the list belongs to this class.
- The entry at `0x1463e3648`, `0x141d45750`, is a second constructor. It sets up
  `+0xb0`, calls `0x1432cdb10` to build the list at `+0xa0` to `+0xa8`, builds
  a node at `+0xe0`, and links it at `+0xd8`.

- `0x140004870` is two instructions, `mov al, 1; ret`. The function after it,
  `0x140004880`, writes 0 to the 32-bit field `+0x19c` and `0xffff` to the
  16-bit field `+0x184`, which is the shape of a reset for an index or a handle.
- `0x1432cdb10` clears `+0xa0` and `+0xa4`, frees the block at `+0xa8`, then
  sets `+0xa8` to null. It calls `0x145ed89a0` and reads a count at `[rax+4]`
  and an array at `[rax+8]`. Each entry is a 32-bit value. For each entry it
  adds a pointer to one shared buffer, or a null when the value is 0, and it
  grows the array through `0x145761eb0` when the array is full. This is an
  initialiser for a list of blocks, not a stat parser.
- The vtable is reached through `lea` sites in this file: `0x1432c11c5`,
  `0x1432cd719`, `0x1432cd8b9` and `0x145c6b6ce` all load `0x1463e3630`. Each of
  them loads `0x1463e36b0` too. The two getters `0x1432cdb00` and
  `0x14542c5c0` also appear in other tables at `0x1463df130` and `0x1463df620`.
- Names become 32-bit hashes at run time. The function at `0x1423fecc0` mixes a
  32-bit key like MurmurHash3 fmix32: `xor >> 16`, `imul 0x85ebca6b`,
  `xor >> 13`, `imul 0xc2b2ae35`, `xor >> 16`. The same function compares the
  `.rpf` suffix, through the string at `0x1467814a7` and the sites
  `0x1423fe870` and `0x1423fed0b`. So the game hashes a name and looks the entry
  up by hash. That is why the name getters have no direct callers.
- The file has one export, `__XMemAllocationHooks__`. Nothing is exported for
  weapons.
- The `RDS5` files under `data/ttdb/weapons` are texture page stores. They do
  not hold stats.

What this means: the names tell us the game has a `weaponinfo` data type, but a
name is not a field. Nothing static so far gives a field order, an offset or a
size. Two pointers do give a small handle on the class: `0x1432cdb10` and
`0x1432cda70` both touch `+0xa4`, and `0x1432cdb10` owns a list at `+0xa0` to
`+0xa8`. The code that fills the object is not found yet. Every class function reached so
far has no direct call and no direct jump to it: `0x1432cd710`, `0x1432cd8b0`,
`0x141d45750`, `0x14542c5c0` and the hash function `0x1423fecc0` are all called
through vtables. A direct-call scan cannot reach the loader, and my per-entry
call lists ran past function ends, so they are not recorded here. The next two
ways forward:

1. Runtime (gate B1): find the live block by a number a player can read, such
   as magazine capacity, and then walk back to the object that holds it. This
   needs one game run.
2. Static, deeper: a full disassembler with vtable and RTTI analysis, such as
   Ghidra, is needed to follow these virtual calls. Scripts that scan for
   `call` and `jmp` have reached their limit on this file. With the vtables
   named, the loader and the code that fills the fields become reachable, and
   that code gives the field order without a guess.

Gate B1 still needs two game runs by the player.

## Stat model

All values are percent change against the unmodified gun. No game stat is
invented. A gun with no attachment is 100 in every percent field.

| Field | Unit | Better when | Notes |
|---|---|---|---|
| `damage` | % | higher | |
| `rate` | % | higher | shots per second |
| `recoil` | % | lower | kick |
| `spread` | % | lower | bullet spread |
| `range` | % | higher | damage holds at distance |
| `ads` | % | lower | time to aim down sights |
| `reload` | % | lower | |
| `noise` | % | lower | radius where the shot is heard |
| `capacity` | % | higher | rounds, rounded down, minimum 1 |
| `move` | % | higher | walk speed while aiming |
| `zoom` | x | context | absolute, not a percent |
| `pen` | 0..3 | context | penetration through cover |

Percent fields add up. `zoom` and `pen` take the value of the item that sets
them. `when` limits an effect: `always`, `hip` (only when not aiming) or
`braced` (only when prone or on cover).

Every part has a cost. Each non-default item makes at least one field worse
than 100, so no part is a pure upgrade.

Example: `recoil -12` and `recoil -14` give `-26`, so the final value is `74`.

## Slots

Ten slots per gun, one item in each: `muzzle`, `barrel`, `optic`,
`underbarrel`, `laser`, `magazine`, `stock`, `ammo`, `charm`, `paint`.
The `laser` slot is the dedicated rail/underbarrel laser unit; its fitted
part spawns the visible in-game beam and dot described in [`GUIDE.md`](GUIDE.md#laser).

`charm` and `paint` are cosmetic and change no stat. There is no wear, no
durability and no cleaning. Attachments are permanent once bought.

## Fit rules

Each gun has a family tag. The catalogue lists the families an item fits.

| Slot | pistol | smg | rifle | sniper | lmg | shotgun |
|---|---|---|---|---|---|---|
| muzzle | yes | yes | yes | yes | yes | yes |
| barrel | no | yes | yes | yes | yes | no |
| optic | yes | yes | yes | yes | yes | yes |
| underbarrel | no | yes | yes | yes | yes | no |
| laser | no | yes | yes | yes | yes | no |
| magazine | yes | yes | yes | yes | yes | no |
| stock | no | yes | yes | yes | yes | no |
| ammo | yes | yes | yes | yes | yes | yes |
| charm, paint | yes | yes | yes | yes | yes | yes |

Two more rules:

- `barrel.short` refuses `underbarrel.bipod`.
- `magazine.drum` refuses `stock.folding`.

The gun family is chosen by the player in the planner. Gun ids from the game
table are added in phase B, when the table can be read.

## Catalogue

Format: `price` in game money, then only the fields the item changes.

### Muzzle

- `muzzle.none`: the bare muzzle. No change. Price 0.
- `muzzle.suppressor`: price 1400. damage -8, recoil -12, range -12, ads +6,
  noise -55, move -3.
- `muzzle.oilcan`: price 140. damage -5, recoil -6, range -18, ads +3,
  noise -45, move -1. Tag `junk`. A can on a hose. It works.
- `muzzle.compensator`: price 250. recoil -18, spread +6, noise +8, ads +2,
  move -1.
- `muzzle.brake`: price 400. recoil -24, spread +5, noise +25, move -2.
- `muzzle.flashhider`: price 30. spread -6, recoil -4, noise +5.

### Barrel

- `barrel.none`: the stock barrel. No change. Price 0.
- `barrel.long`: price 900. range +18, damage +6, ads +10, move -4, noise +8.
- `barrel.short`: price 350. ads -12, move +5, range -14, spread +8, noise +5.
- `barrel.heavy`: price 800. recoil -14, spread -8, ads +12, move -6.
- `barrel.light`: price 600. move +8, ads -6, recoil +8, spread +4.

### Optic

- `optic.irons`: the stock sights. zoom 1.0. Price 0.
- `optic.reddot`: price 150. zoom 1.2, ads -8, spread -4, move -2.
- `optic.holo`: price 300. zoom 1.4, ads -6, spread -5, move -2.
- `optic.prism2x`: price 500. zoom 2.0, ads +4, spread -8, range +10.
- `optic.scope4x`: price 700. zoom 4.0, ads +14, spread -14, range +25.
- `optic.scope8x`: price 1100. zoom 8.0, ads +28, spread -18, range +40,
  move -4.
- `optic.thermal`: price 2200. zoom 3.0, ads +16, range +30, spread -10,
  move -4. Tag `heat`: enemies show as bright shapes.
- `optic.nightvision`: price 1300. zoom 1.6, ads +4, range +8, spread -2,
  move -2. Tag `dark`: the view gets brighter at night.
- `optic.canted`: price 90. ads -6, spread -2, move -1. No zoom. A cheap fast
  sight.
- `optic.micro`: price 110. zoom 1.1, ads -7, spread -1, move -1. Small red
  dot.

The optic `zoom` values now drive the aimed camera FOV through the checked
camera frame hook. Edit `[optic_zoom]` in `config.toml` to change them; see
`docs/GUIDE.md#optics` for the research, restore rules and limits.

### Underbarrel

- `underbarrel.none`: nothing under the barrel. No change. Price 0.
- `underbarrel.angled`: price 250. recoil -8, spread -4, ads -5, move -2.
- `underbarrel.vertical`: price 220. recoil -14, spread -2, ads +4, move -2.
- `underbarrel.bipod`: price 400. recoil -30, spread -10 and both `braced`
  only; ads +10, move -8.
- `underbarrel.laser`: price 200. spread -18 and `hip` only; move -1. Tag
  `beam`: other people see the dot.
- `underbarrel.flashlight`: price 120. move -2. Tag `light`: lights the area
  in front of the gun. No stat change.
- `underbarrel.sling`: price 60. ads -6, move +2, reload +5. Tag `swap`: the
  next gun comes up faster.

### Laser

- `laser.none`: no laser unit on the rail. No change. Price 0.
- `laser.dbla`: price 300. spread -5, move -1. Tag `beam`: spawns a real
  thin beam entity and dot entity that follow the held gun and aim. Accuracy
  +0.6 and Handling -0.1 bars in the menu-card mapping. For `smg`, `rifle`,
  `sniper` and `lmg` families only. The offline model is the Steiner
  DBLA-II Tactical Laser by Igor Pakov, CC-BY; in game the unit spawns the
  recipe `w_at_pi_flashlight_02`, `w_at_flashlight_mount_02` and
  `w_at_pi_railplate_01`. See `docs/GUIDE.md#laser` for limits.

### Magazine

- `magazine.standard`: the stock magazine. No change. Price 0.
- `magazine.extended`: price 450. capacity +50, reload +12, move -2.
- `magazine.drum`: price 1200. capacity +150, reload +45, ads +12, move -10.
- `magazine.quickdraw`: price 300. reload -25, capacity -15.
- `magazine.taped`: price 40. capacity +100, reload +35, move -3. Tag `junk`.
  Two magazines and tape.

### Stock

- `stock.standard`: the stock stock. No change. Price 0.
- `stock.heavy`: price 550. recoil -20, ads +14, move -8.
- `stock.light`: price 420. ads -12, move +6, recoil +10.
- `stock.folding`: price 300. ads -8, move +4, recoil +6. Tag `fold`: the gun
  fits in a bag.
- `stock.riser`: price 260. spread -8, range +8, ads +4.

### Ammo

- `ammo.standard`: price 0. No change. pen 1.
- `ammo.ap`: price 250. damage -8, range +10. pen 2.
- `ammo.hollow`: price 200. damage +14, range -10. pen 0.
- `ammo.tracer`: price 100. spread -5, damage -2. Tag `trace`: your shots show
  where they go. pen 1.
- `ammo.rubber`: price 150. damage -45, recoil -10, noise -10. pen 0. Tag
  `stun`: the target goes down, not out.
- `ammo.subsonic`: price 200. noise -25, range -15, damage -5. pen 1.

### Charm and paint

No stats. These exist so a player can make a gun theirs.

- `charm.brass-olive`: price 40. A brass olive on a chain.
- `charm.spent-case`: price 25. One fired case on a cord.
- `paint.olive`: price 150. Dull green.
- `paint.worn`: price 200. Edges rubbed bright.

## Worked example

Gun: rifle, 30 rounds, pen 1. Loadout: suppressor, long barrel, red dot,
angled grip, extended magazine, heavy stock, subsonic.

| Field | Sum | Final |
|---|---|---|
| damage | -8 +6 -5 | 93 |
| recoil | -12 -8 -20 | 60 |
| spread | -4 -4 | 92 |
| range | -12 +18 -15 | 91 |
| ads | +6 +10 -8 -5 +14 | 117 |
| noise | -55 +8 -25 | 28 |
| capacity | +50 | 45 |
| move | -3 -4 -2 -2 -8 -2 | 79 |
| zoom | red dot | 1.2 |
| pen | subsonic | 1 |

Read it: very quiet, very steady, slow to raise, holds 45 rounds. A sneaking
build that loses a close fight.

## Package layout

The `.larpmod` zip has these files at its root (there is no wrapper folder):

```text
main.lua
mod.toml
config.toml
assets/models/<id>.glb
assets/models/index.json
assets/models/guns/...
assets/sounds/<id>.wav
assets/sounds/index.json
```

The sandbox removes `io`, `require`, `dofile` and `package`, so the Lua code is
one file with no imports. The catalogue, the rules and the planner all live in
`main.lua`.

Windows install with PowerShell only (change `C:\Larp` to your LarpCity
folder; the file is installed into
`Larp\mods\LarpHook\packages\larp.bolt-on`):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\install.ps1 -Package larp.bolt-on-1.3.0.larpmod -Root "C:\Larp"
```

With the LarpHook CLI: `larphook-cli install larp.bolt-on-1.3.0.larpmod --root "C:\path\to\Larp" --yes`.
Without either, extract the zip with Explorer into
`Larp\mods\LarpHook\packages\larp.bolt-on`.

`mod.toml` (legacy LarpHook package manifest; the top comments say it is
legacy and not used by the BBC-mods plugin):

```toml
# Legacy LarpHook package manifest. ...
schema_version = 1

[mod]
id = "larp.bolt-on"
name = "Bolt-On"
version = "1.3.0"
author = "Bolt-On contributors"
description = "Legacy LarpHook Lua package for Bolt-On gun attachments. Not used by the BBC-mods native plugin."
type = "lua"
entry = "main.lua"

[compatibility]
# Legacy LarpHook loader only. The BBC-mods plugin does not need LarpHook.
larphook = ">=0.2.0, <1.0.0"

[permissions]
storage = true
assets = true
input = false
ui = false
"ui.prompts" = true
audio = true
network = false
```

One catalogue entry in `main.lua`. `add` builds the id from the slot and the
key, and takes the family list from the slot table:

```lua
add("muzzle", "suppressor", "Suppressor", 1200,
    { damage = -8, recoil = -12, range = -12, ads = 6, noise = -55, move = -3 })
```

Fit rules and conflicts in `main.lua`:

```lua
local FAMILIES = {
    muzzle = { "pistol", "smg", "rifle", "sniper", "lmg", "shotgun" },
    barrel = { "smg", "rifle", "sniper", "lmg" },
    -- ... one line per slot, from the table above
}

local CONFLICTS = {
    { a = "barrel.short", b = "underbarrel.bipod" },
    { a = "magazine.drum", b = "stock.folding" },
}
```

## Using it today (no draw hook, no input)

There is no draw hook and no input API. The mod registers one `Customize`
prompt, but nothing draws it until the game gives the loader a draw hook, so a
player cannot see or press it yet. Set a loadout in `config.toml` and read
`larphook.log`.

```toml
family = "rifle"
rounds = 30

[items]
muzzle = "muzzle.suppressor"
barrel = "barrel.long"
optic = "optic.reddot"
```

Rules:

- `family` is required for a plan. Without it the mod logs one hint line.
- `rounds` is optional. It adds the round count to the line.
- `[items]` takes one entry per slot. A slot you leave out stays at stock.
- A bad item, a bad slot or a gun that cannot take the part logs
  `config loadout: <code>: <reason>` and plans nothing.
- After the plan line, each fitted part logs one line with its own change
  against the stock gun: `change <item id>: <field> <delta>, ...`. Only fields
  the part touches appear, with a sign. Price comes last.
- One more line follows the parts: `net vs stock: <field> <delta>, ...`. It is
  the sum of the part lines, so it shows the whole trade-off in one look.

The log line, from the shipped `config.toml`:

```text
config loadout rifle: damage 93  recoil 60  spread 92  range 91  aim 117  reload 112  noise 28  capacity 150  move 79  zoom 1.20  pen 1  rounds 45  price 3900
change muzzle.suppressor: damage -8, recoil -12, range -12, aim +6, noise -55, move -3, price 1400
change barrel.long: damage +6, range +18, aim +10, noise +8, move -4, price 900
change optic.reddot: spread -4, aim -8, move -2, zoom +0.20, price 150
change underbarrel.angled: recoil -8, spread -4, aim -5, move -2, price 250
change magazine.extended: reload +12, capacity +50, move -2, price 450
change stock.heavy: recoil -20, aim +14, move -8, price 550
change ammo.subsonic: damage -5, range -15, noise -25, price 200
net vs stock: damage -7, recoil -40, spread -8, range -9, aim +17, reload +12, noise -72, capacity +50, move -21, zoom +0.20
```

The change lines are in slot order. Each field name matches the plan line, so
`aim +6` on the suppressor and `aim 117` in the total use the same name.

The last line is the net change of the whole loadout against the stock gun. It
is the sum of the part lines, so you can check one against the other. A field
that ends at its stock value is left out. Price stays in the plan line and the
part lines, because the stock gun costs nothing to compare against.

To change the plan, edit `config.toml`. With `development_mode = true` in the
framework config the mod reloads within about 250 ms and logs the new plan. The
reload also runs `Larp.OnUnload`, so the old plan's guns go back to stock first.
Without development mode, restart the game.

## Behaviour of the package

`main.lua` at load:

1. Build the catalogue, the family table and the conflicts.
2. Check every item: unique id, known slot, known field, an effect unless it is
   a default or a cosmetic part.
3. Log one line: item count and slot count. Storage has no list call, so
   loadouts are only counted when they are loaded by name.
4. Plan the loadout from `config.toml` and log one line with the stats. A
   config the planner refuses logs the code and the reason instead.
5. Register the `Customize` prompt through `Larp.UI.prompt` at 2.5 m, with an
   `on_activate` that calls `BoltOn.customize`. The loader keeps it apart from
   the game's NPC talk prompt. A refused `ui.prompts` permission or capability
   registers nothing and throws nothing. Nothing draws the prompt yet.
6. On unload, remove the prompt and put every changed gun back. The loader also
   drops a mod's prompts, so the prompt list is clean either way.

Public Lua functions on `BoltOn`:

| Call | Returns |
|---|---|
| `BoltOn.items(slot)` | item tables, sorted by price |
| `BoltOn.fits(item_id, family_or_gun)` | `true`, or `false` and the reason; a gun id from `assets/guns/guns.json` uses that gun's class slots |
| `BoltOn.guns()` | every gun id in the registry, in list order |
| `BoltOn.gun(id)` | name, class, family, placeholder model, slots, refused parts and measured sound, or `NOT_FOUND` |
| `BoltOn.plan(family, loadout, rounds?, stance?)` | final stat table, or the first rule that fails |
| `BoltOn.save(name, family, loadout)` | `true`, or an error |
| `BoltOn.load(name)` | family and loadout table |
| `BoltOn.sheet(name)` | the stat table as text: totals, then one line per fitted part |
| `BoltOn.describe(stats)` | one line with every planned stat, for the log |
| `BoltOn.changes(loadout)` | one line per fitted part with its change against stock, in slot order |
| `BoltOn.net(stats)` | one line with the net change of the whole loadout against stock |
| `BoltOn.set_target(target)` | `true`, or a rule that fails |
| `BoltOn.apply(name, gun_id)` | `true`, or `UNSUPPORTED` with no target |
| `BoltOn.revert(gun_id)` | `true`, or the reason |
| `BoltOn.revert_all()` | count reverted and count failed |
| `BoltOn.applied()` | number of guns changed right now |
| `BoltOn.conflicts()` | the conflict pairs as `{ a = id, b = id }` |
| `BoltOn.shot_sound(loadout)` | the sound id and its file for that loadout |
| `BoltOn.shot_target(family_or_gun, loadout)` | the sound case and the shot it should have on that gun: bands, centroid, decay, level and where the numbers came from |
| `BoltOn.fire(loadout, gun?)` | asks `Larp.Audio` for the shot sound, or `nil` and the reason |
| `BoltOn.customize()` | opens the loadout editing path and returns `true` |
| `BoltOn.editing()` | `true` after the prompt opened the editor once |
| `BoltOn.prompt_id()` | the loader's prompt token, or `nil` when there is no prompt |

Every call fails with a code and a message. It never returns a guessed value.

## Stream override config

The native plugin reads an optional `[stream_overrides]` table from
`<Larp>\mods\BoltOn\config.toml` once at start. It is off by default:

```toml
[stream_overrides]
enabled = false
models = []
```

- `enabled` (`true` / `false`, default `false`): master switch. When false,
  no stream hook is installed, even if files exist in the stream folder.
- `models` (list of quoted stock model names, default `[]`): stock model
  names (lowercase, no extension) to replace with
  `<Larp>\mods\BoltOn\stream\<name>.zdr`. Only names that appear in the stock
  model catalogue and have a non-empty `.zdr` file of 64 MiB or less become
  active. Unknown, unlisted, empty or non-`.zdr` files are logged as
  warnings and ignored.

The parser ignores every other `config.toml` section, so the loadout editor
and config sets do not touch this table. Restart the game after changing it.
If the running executable does not match the checked hook bytes, the override
is disabled and one warning line is logged; the rest of Bolt-On keeps running.
`docs\STREAM-OVERRIDE.md` has the full design.

## Turn it off without deleting it

The packages loader skips any folder in `packages\` whose name starts with a
dot. So a disabled mod is only a renamed folder. Its files, its storage and its
`config.toml` stay on disk.

With the LarpHook command line:

```text
larphook-cli mods disable larp.bolt-on --root C:\path\to\Larp
larphook-cli mods enable larp.bolt-on --root C:\path\to\Larp
larphook-cli mods list --root C:\path\to\Larp
```

`mods list` shows an `on` or `off` column, so you can check the state. The
command finds the folder by the id in `mod.toml`, so the folder name can differ
from the id.

Without the command line, rename the folder `packages\larp.bolt-on` to
`packages\.disabled-larp.bolt-on`. To turn it back on, remove the
`.disabled-` prefix. Do either one while the game is closed if you can.

A disabled mod does not run: the next start logs no `[larp.bolt-on]` lines. If
the game is running, restart it as well; the loaded copy stays in memory until
then. A disabled mod reverts nothing, because it never ran. That is safe today,
when the mod only logs a plan.

## Safe to add and remove

You can add the mod or delete it at any time. Every attachment disappears from
the gun when the mod is gone.

**The rule: the mod may change a live gun in memory and nothing else.** It
never writes to a save file and never writes to the weapon table. With no save
data touched, there is nothing to clean up:

| What happens | What the gun does |
|---|---|
| Mod runs and you apply a loadout | The gun changes until the mod reverts it or the game exits |
| Clean game exit | The unload callback reverts every gun, then memory is gone |
| Game crashes | The changes were in memory only, so they are gone |
| You delete the mod folder, then start the game | No mod runs, so the gun is stock. No cleanup code runs, and none is needed |
| You delete the mod folder while the game runs | The loaded mod keeps working until the game exits. Deleting files does not unload a running mod |

Guarantees come from this shape, not from cleanup code. A mod cannot run after
you delete it, so any design that wrote into a save would leave parts on the gun
for ever.

### How a change is undone

The mod keeps the original value of each gun it changed, in memory, keyed by
gun id. To undo, it hands the saved value back to the target. The target owns
the format, so the mod never guesses a field:

```lua
local target = {
  read    = function(gun_id) end,  -- copy of the live stat block
  write   = function(gun_id, stats) end,
  restore = function(gun_id, original) end,
}
BoltOn.set_target(target)
```

The adapter must follow four rules:

1. Read live memory only. Never a save file, never `ttdb_weapons.ttpf`.
2. Return a copy, so the journal cannot change under the mod.
3. Restore every field `write` changed, even when the game changed it since.
4. Fail loudly. A failed restore logs one error line with the gun id, the
   loadout and the reason, and stays in the journal. While the mod runs, a
   second `revert_all` can try again. At unload there is no second try; see
   Limits below.

`set_target` refuses a new target while any gun still has attachments, so the
original values can never be lost.

### Limits

- **No retry after unload.** The unload callback runs once, then the framework
  drops the mod's whole state, journal included. If a restore fails there, that
  gun keeps the attachments until the game exits. The log names the gun and says
  so. The next start is stock, because the change was only in memory.
- A hot reload runs `Larp.OnUnload`, so the old version reverts its guns while
  the new version takes over. The journal is not carried across, so a reload
  always starts with stock guns and an empty journal.
- Deleting the mod's files while the game runs does not unload it. The loaded
  mod keeps working, and its cleanup runs at the next reload or exit.
- Phase B needs a verified weapon read and write path. Until then `apply`
  returns `UNSUPPORTED` and no gun changes.

## Models and the loadout editor

Two tools sit beside the mod. Neither one runs inside the game.

### Models

`tools/bolt-on-models` builds one 3D model for every catalogue item with
Blender 5.3, headless:

```text
"C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python tools/bolt-on-models/build_models.py
```

- `out/glb/` holds one `.glb` file per item id.
- `out/renders/` holds 54 PNGs: one sheet per slot, one shot per family, and one
  shot per part on a proxy gun.
- `out/bolt-on.blend` is the library scene. `out/manifest.json` lists counts and
  failures.

Every part has its origin at its mounting datum, `+X` forward and `+Z` up. The
rail is M1913-style: 21.2 mm wide, 10 mm slot pitch. Each slot has its own
interface: a threaded collar for muzzle parts, a rail clamp for optics and
underbarrel parts, a catch ledge for magazines, a latch for stocks.

Surfaces use real material values: dark anodised aluminium, steel, blued
steel, polymer, rubber, glass for optic lenses, brass and copper. Renders use
EEVEE with a three-light studio. There are no image texture files.

Limits: the models are primitives, with no image textures and no LODs. The repo has no
real gun meshes, and the game files are packed and encrypted, so the fit is
geometric: a part sits on a proxy rail or barrel. It is not proof of fit on a
real gun. Nothing here is loaded by LarpHook.

### Loadout editor

`tools/bolt-on-gui/bolt-on-3d.html` is the attachment screen. It shows a
stand-in rifle in the middle of the page with a plus sign on each of the ten
mounts. Click a plus sign, pick a part and the part appears on the gun. Drag to
turn the gun, scroll or use the zoom buttons to change the view. Keyboard and
mouse both work. The file is one page with the CSS, the scripts, the catalogue,
the 59 part models, the three rifles and the picture sheet inside, so it opens
from `file://` with no server. It is 661,949 bytes. Each model is stored as a
packed block of its own, so the page reads one rifle and the fitted parts when
it needs them, and the browser unpacks a block itself: no library and no second
file. The layout and the part list are drawn before any model, a small line says
"Drawing the gun…" until it is there, and the other two rifles and the picture
sheet wait until they are first needed. `docs/LOADING.md` records what that did
to the time from opening the file to a usable screen.

The rifle is a stand-in: the repo still has no real gun meshes. The three rifles
are our own models in `assets/models/guns/`, built by
`tools/bolt-on-models/build_guns.py` in plain Python, with no Blender and no
game asset: a short carbine, a standard rifle and a long marksman rifle. Each
has a stock, a pistol grip, a magazine well, a handguard with a top rail, a
barrel, a muzzle thread and a receiver with an ejection port. The three files
and their mount table are 298,227 bytes together. `index.json` gives the mount
offset and rotation for all ten slots on each rifle, and a small switch over
the gun picks which rifle is shown; the parts re-seat when it changes.

The parts on the rifle are the real `.glb` models from `assets/models/`, placed
by a hand-written `.glb` parser and a WebGL 1 renderer in `viewer.js`. The rifle
drops its own barrel, stock and magazine when those parts are fitted, and the
muzzle mount follows the fitted barrel. The view is a dark studio: a soft key
light, a rim light, a gradient background and a soft shadow under the gun.

`tools/bolt-on-gui/bolt-on-editor.html` is the plain one-file version, for a
browser without WebGL or when one file must stay small. It is 306,188 bytes and
has no 3D view; every part still fits from the slot list.

`tools/bolt-on-gui/guide.html` is the player guide: what Bolt-On is, that it is
not usable in the game yet, how to open the screen, the ten mounts, how prices
work, how to save a build and move it to another browser, how paints and
finishes work, a gallery of the three starter builds and a row for every part
with its picture, price and change. It is one file of 405,217 bytes, built by
`build-guide.js` from `guide.src.html`, with no script and no external link. The
gallery pictures are not drawn by hand: `shots.js` opens the real screen in a
headless Chrome once per starter build, at `?build=<id>&shot=1`, and writes the
PNGs to `shots/guide/`.

Every page carries the package version and the build day in a corner of the
screen, small and grey: `Bolt-On 1.3.0 · built 2026-12-16`. The version is read
from `mod.toml`, so a page cannot claim a version the package does not have, and
the day is read from `tools/bolt-on-gui/build-date.txt`, which the build step
writes. A screenshot therefore always shows which build it came from.

Both pages keep the stat sheet, the fit rules, the two conflicts, the storage of
the last loadout and the export to `config.toml`.

**Saved builds.** The 3D screen keeps a build list in the browser's own storage
(`bolt-on-builds-v1`): save the current build under a name, load it, rename it
and delete it. Each row shows the gun, the number of parts and the build price.
**Copy build list** writes the whole list as plain JSON text and **Read in**
reads it back, so a build moves to another browser by copy and paste. Reading is
strict: one bad build refuses the whole text with one line and the saved list is
left alone. `builds.js` holds the store, the text form and the checks, and
`test-builds.js` covers them.

**Finishes.** A fitted part can take one of five built-in finishes: matte black,
tan, olive, brushed metal and two-tone camo. `finishes.js` holds a colour, a
shader pattern and a shine value for each, and the patterns are drawn in the
fragment shader, so there is no image file. A finish applies to one part, and
**Same finish on all** and **Reset finishes** cover the whole build. A finish is
a look only: it changes no stat, no price and no fit rule. The export carries a
`[finishes]` table so a build reads back the same; the mod ignores that table.

**Pictures.** The part list was text only. Each of the 59 parts now has a small
picture beside its name in the list, and the part you pick shows its picture in
the left panel with its name, price and slot. The pictures are drawn in code at
build time from the part models themselves.
`tools/bolt-on-models/build_icons.js` reads every `.glb` with the same parser the
page uses, fits it to its own outline, renders it in a plain three-quarter view
(96 px a side, 3× oversampled and box-filtered) and writes all 59 into one sheet
with a small PNG writer of its own: `assets/models/icons/parts.png`, 111,972
bytes, with `assets/models/icons/index.json` giving each part its rectangle. The
icons have straight alpha and no background, so the dark page and the dark plate
under each picture show through. The bytes are the same on every run. The page
carries the sheet once, as one data URI in `#icon-data`, and each picture is a
CSS `background-position` into it, so the whole set costs one copy of 80 KB
instead of 59 separate images.

**Compare.** Hover or focus a part in the list and the sheet shows a new
column, "if fitted": the value that part would give and the gain or the loss
beside the current value. The part list also shows up to four changes per row.
`BoltOnLogic.compare` computes those numbers by planning the loadout with the
part fitted and subtracting the plan without it, so they cannot drift from the
mod. The test `node test-logic.js` checks that for every fitting part on four
loadouts: 192 cases.

**Buying.** Every part is bought on its own. There are no bundles and no locks.
Each row shows its own price, and the sheet shows the build price, which is the
sum of the fitted parts. The prices come from the mod's own catalogue.

**Tablet and small windows.** Above 1200 pixels wide the screen is the desktop
one. At 1200 pixels and below the parts move into a slide-over sheet: a
**Parts** button opens it, the gun dims behind it, and a tap anywhere outside
closes it, so nothing needs a hover. The slot tabs wrap to two rows and the
saved builds and finish controls stack, and every button is at least 40 pixels
tall for a finger. The gun stays centred and the page does not scroll sideways
at 1024 or 768 pixels wide. Both pages share the same CSS, so the plain version
behaves the same way.

### Prices

The prices were cut for this version: a cheap part costs 25 to 150 and the
strong ones hurt. Examples: flash hider 30, red dot 150, laser 200,
compensator 250, short barrel 350, bipod 400, muzzle brake 400, extended
magazine 450, long barrel 900, drum magazine 1,200, suppressor 1,400, 8x scope
1,100, thermal scope 2,200. The shipped rifle build costs 3,900 (it was 4,400).
`main.lua` holds the numbers; `catalogue.json` and this document copy them, and
a test and `node verify.js` keep the copies equal.

### Shot sounds

`tools/make_sounds.py` makes the gunshot sounds with the standard library only,
and it is deterministic: the same bytes on every run. Each shot is three layers
added together: a short mechanical click, a body of filtered noise with a fast
attack and a low thump, and a quiet room tail. Each file is 44.1 kHz, mono,
16-bit PCM and under 200 KB, and it ends on a fade.

Each of the four cases has three variants. The variants of a case share the
length and the shape and differ in their noise seeds and their body pitch, so a
burst of fire does not sound identical. The script writes `index.json` too, so
the list cannot drift from the files.

| Files | Bytes each | Seconds | Use |
|---|---|---|---|
| `shot.plain.1-3.wav` | 54,728 | 0.62 | no muzzle or barrel part |
| `shot.suppressed.1-3.wav` | 83,834 | 0.95 | `muzzle.suppressor` or `muzzle.oilcan` |
| `shot.compensated.1-3.wav` | 44,144 | 0.50 | `muzzle.compensator` or `muzzle.brake` |
| `shot.long-barrel.1-3.wav` | 70,604 | 0.80 | `barrel.long` |

The suppressed shot is duller than the plain shot and its tail is longer. The
compensated shot is sharper and its tail is shorter. The long-barrel shot is
deeper. `docs/GUIDE.md#sounds` gives a row for every muzzle and barrel part.

`assets/sounds/index.json` lists each file and where it is used. `BoltOn.fire`
reads that index and asks `Larp.Audio.play` for the next variant of the case, at
the default volume; it never changes the master volume. A shot with a suppressor
or an oil can is suppressed, a compensator or a brake is compensated, a long
barrel has its own sound, and every other part or no part at all keeps the
plain shot. A refused permission or capability is not an error: the mod stays
quiet.

The rule that picks the case is one table, `sound_rules` in
`assets/guns/guns.json`, which `embed.js` writes into both `main.lua` and the
editor, so the mod and the editor cannot disagree. `BoltOn.shot_target` goes one
step further: given a gun id it returns the shot that gun should have, its own
measured numbers changed by the fixed rule of the case. `docs/GUIDE.md#sounds` gives
the numbers and the rules. The mod still plays the twelve shared files above
for every gun; the per-gun shot is only made in the editor, from those numbers.

**Nothing is heard yet.** The loader has no audio hook, so the only backend is
a null one that records the request. The mod does not pretend to play anything.
The test `every_sound_listed_exists_and_is_a_valid_wav` in `tests/sounds.rs`
checks that each listed file exists, is a valid 44.1 kHz mono 16-bit WAV,
matches its declared size and length, that the three variants of a case differ
and share one length band, and that the folder holds no unlisted `.wav`. It
also measures the zero-crossing rate of each case, so the dull, sharp and deep
shapes above are measured and not only claimed.

It is not an in-game menu. LarpHook has no render hook and no input hook, and
`ui.overlay` is off, so a mod cannot draw or click inside the game. The editor is
the working substitute.

The editor keeps its own copy of the catalogue in `catalogue.json`. The test
`the_gui_catalogue_matches_the_mod` compares that copy with the mod: names,
prices, effects, conditional effects, tags, cosmetic and default flags, and the
fit rules. A drift fails the suite.

## Tests that run without the game

| Test | Checks |
|---|---|
| `catalogue_loads` | ids unique, slots known, families valid, one log line |
| `the_shipped_models_are_read_at_start` | one summary line: 59 models, total bytes, no failures |
| `every_catalogue_item_has_a_model_and_the_index_matches` | every item has a `.glb` and the index lists each id once |
| `a_broken_index_logs_one_line_and_loads_no_models` | a cut-off index logs one line and the mod still starts |
| `an_empty_index_logs_one_line_and_loads_no_models` | an empty index logs one line and the mod still starts |
| `a_missing_or_refused_model_is_counted_and_the_rest_load` | a missing file and a refused name are counted; the other 57 load |
| `every_item_trades_off` | each non-default item has one field worse than 100 |
| `fit_rules` | pistol refuses barrel and stock; scope8 fits rifle only |
| `a_gun_refuses_what_its_class_cannot_take` | a launcher refuses a suppressor, a revolver refuses a magazine, each with the slot named; family calls answer as before |
| `the_mod_and_the_editor_agree_on_every_gun` | every part on every gun and family, and every derived sound, matches `fit-fixture.json` written from the editor's rules |
| `the_gun_registry_matches_the_mod` | the gun table in `main.lua` is the one generated from `assets/guns/guns.json` |
| `a_config_gun_is_planned_against_that_gun` | `gun = "duke-556"` in the config plans against that gun, and a part it refuses is reported |
| `conflict_rules` | short barrel plus bipod is refused |
| `worked_example` | the table above comes out number for number |
| `plan_rejects_unknown_item` | error code, not a silent skip |
| `save_and_load` | a loadout survives a runtime restart |
| `applier_is_unsupported` | returns `UNSUPPORTED`, writes nothing |
| `revert_restores_the_original` | every field is back, an untouched field stays, unknown gun is `NOT_FOUND` |
| `unload_reverts_every_gun` | two guns change, the unload callback puts both back |
| `a_failed_restore_stays_for_a_retry` | a failed restore is logged, stays in the journal, and a second call puts the gun back |
| `apply_writes_no_storage` | apply adds no storage key, so nothing must be cleaned up |
| `config_loadout_is_planned` | a config loadout is planned and logged with the right numbers |
| `config_loadout_shows_each_change` | each fitted part logs its own signed change, then the net line, and nothing else |
| `sheet_lists_each_change` | the text sheet shows the totals, each part line and the net line |
| `config_loadout_reports_a_bad_item` | an unknown item logs the code and changes nothing |
| `the_shipped_config_prints_a_plan` | the shipped `config.toml` gives the worked example |
| `hot_reload_puts_the_guns_back` | a reload reverts every applied gun before the new plan |
| `the_doc_lists_every_test_in_this_suite` | the test count and every test name here match the test file |
| `the_gui_catalogue_matches_the_mod` | the GUI's catalogue copy matches the mod: names, prices, effects, tags, flags and fit rules |
| `the_customize_prompt_is_its_own_prompt` | the prompt registers with the label `Customize` at 2.5 m, and the talk prompt lives beside it |
| `activating_the_customize_prompt_opens_the_editor` | an activation from the host runs the mod's editing path |
| `unloading_removes_the_customize_prompt` | the unload callback leaves no prompt behind |
| `a_fitted_suppressor_picks_the_suppressed_sound` | every muzzle and barrel case picks the sound `assets/sounds/index.json` names |
| `a_shot_is_requested_through_the_audio_host` | one play request at the default volume, and no master-volume change |
| `repeated_shots_cycle_through_the_variants` | four shots use the three variants of the case in turn, then wrap, and the volume stays |
| `a_missing_prompt_permission_registers_nothing` | a refused permission or capability means no prompt, no error, and the mod still starts |
| `a_missing_audio_permission_means_no_request_and_no_error` | a refused permission or capability means no request and no error |
| `every_part_agrees_with_the_editor_and_the_models` | all 59 items against the editor catalogue and the model index, 54 fit pairs both ways, both conflicts, and all 59 parts on the shipped rifle: 2,040 comparisons |

`tests/sounds.rs` holds one more test,
`every_sound_listed_exists_and_is_a_valid_wav`, which checks the twelve shot
files, the three variants of each case and `assets/sounds/index.json`.

Run: `cargo test --test bolt_on`, then
`larphook-cli mods validate "C:\path\to\Larp\mods\LarpHook\packages\larp.bolt-on"`
(or validate the built `.larpmod` file).

## Phase B investigation

Read only, on 2026-12-11, on the installed build `v1.3.1-amd-rc.3`. The game was
not started.

| Question | Result |
|---|---|
| Does `ttdb_weapons.ttpf` hold gun stats? | No. It is a texture page store. |
| Can that file be read without guessing? | Its container can. The header and the `ETPF` block follow the public RDS5 layout. It holds textures, not numbers. |
| Where are the stats then? | Not in any `ttdb` file. The `.rpf` archives are the likely place, but this is not proven. No entry name there is plain text. |
| Can a live weapon's stat block be read? | No. No mod interface, no symbol, no table. |

Evidence, all from file headers and string scans:

- `ttdb_weapons.ttpf` header: `RDS5`, 8497 chunk entries, virtual size
  `0xa1fc3000`, tag `0x16000000`, and `ETPF` at `0x10a00`. This is exactly the
  documented RDS5/ETPF texture store, not a record table.
- `weapon_liveries.ttpf`: same shape, 5448 chunks, `ETPF` at `0xab00`.
- Every other `ttdb` file is also a `.ttpf` store: peds, props, ui, vfx, maps,
  terrain. No stats file exists by name anywhere on disk.
- No stat word appears in 1.4 GB of the weapons file: no `damage`, `recoil`,
  `ammo` or plain weapon name. The index is keyed by a 64-bit texture hash.
- All four archives start with the RPF9 magic. A scan of `common.rpf` finds 0
  readable entry names, so a resource cannot be picked by name.
- `larp.exe` has no `ttdb`, `ttpf` or `RDS5` string. The layer does not read
  these files; the game does.

This check proves one thing only: the gun stats are not in the `ttdb` files. It
does not prove where they are. The archives are the likely place, because they
hold the rest of the game data and the `.ttpf` files hold only textures. Nothing
in this check confirms it.

Conclusion: phase B stays blocked. A live stat block would need a pointer that
nobody publishes. An offline data read would need the archive schema and key,
if the stats are in an archive resource at all. Both are research projects, not
a small step. Do not guess offsets or field layouts.

## Still unknown

1. Where the weapon definitions live. They are not in the `ttdb` files. The
   `.rpf` archives are the likely place, but no entry is readable by name, so
   this is unproven. Phase A uses a family the player picks.
2. Whether the game keeps weapon stats in that resource or in the save. This
   decides where phase B writes.
3. Whether the game has a UI a mod can draw into. Without one, the planner is
   driven by config and chat commands, not a workbench screen.
