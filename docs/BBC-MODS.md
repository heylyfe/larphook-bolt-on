# Bolt-On as a BBC-mods plugin

Bolt-On runs as a drop-in plugin for **BBC-mods**
(<https://github.com/fxceless/bbc-mods>, GPL-3.0-or-later). BBC-mods is the
universal loader for stock LarpCity v1.2.2 through v1.3.x (NVIDIA and AMD).
It installs `bin\xinput1_4.dll` and `bin\bbc_mods.dll`, never replaces
`larp.exe`, and scans drop-in plugin DLLs.

This file lists the drop folders, plugin entry, Mod Settings switches, game
byte checks, detour rules, attachment nodes and the offsets that are still
missing.

## Where to drop the files

`<Larp>` is the LarpCity folder: the folder that holds `bin\larp.exe` and
`mods.ini`.

| File or folder | Exact path | Purpose |
| --- | --- | --- |
| BBC-mods loader | `<Larp>\bin\xinput1_4.dll` | Forwards XInput and catches the title start |
| BBC-mods SDK and Mod Settings | `<Larp>\bin\bbc_mods.dll` | `bbc_sdk_*` exports and the pause-menu Mod Settings screen |
| Bolt-On plugin DLL | `<Larp>\bin\mods\BoltOn.dll` | Exports `bbc_mod_init`; scanned by BBC-mods from `bin\mods\*.dll` |
| Bolt-On plugin DLL (user drop) | `<Larp>\mods\BoltOn.dll` | Optional alternate spot; BBC-mods scans `<Larp>\mods\*.dll` first |
| Loadout | `<Larp>\mods\BoltOn\config.toml` | Active loadout for attachment set 0, "Config file" |
| Keybinds | `<Larp>\mods\BoltOn\settings.ini` `[keys]` | Main keybinds; shipped file lists core global keys F1, F3, fixed F8, F9, F10 and core editor keys; optional keys keep built-in defaults and can be added by name; plus optional `stand_in_model` |
| Keybinds fallback | `<Larp>\mods\BoltOn\bolt-on-keys.ini` | Read only for actions missing from `settings.ini` `[keys]`, so old installs keep working |
| Base sounds | `<Larp>\mods\BoltOn\assets\sounds\base\` | One `shot.wav` and one `reload.wav`; recipe fallback and variants |
| Recorded clips | `<Larp>\mods\BoltOn\assets\*.wav`, `assets\reloads\`, `assets\attachment_sounds\` | 54 shot clips, 53 reload clips, 863 attachment variants (mono 16-bit PCM, content-optimized 22.05/32/44.1 kHz); indexed lazily by filename |
| Optional extra sounds | `<Larp>\mods\BoltOn\SideArmSounds\` and `<Larp>\mods\BoltOn\PistolReloads\` | Valid WAVs replace generated shot / reload recipe fallbacks |
| Optional gun models | `<Larp>\mods\BoltOn\assets\models\guns\` | Not installed by default; a user may drop in `carbine.glb`, `rifle.glb`, `marksman.glb` and `index.json` as an override |
| Mod settings | `<Larp>\mods.ini` | BBC-mods saves the Bolt-On switches here, including one switch per attachment set; the editor open switch is momentary |
| Logs | `<Larp>\logs\bbc-mods.log` and `<Larp>\logs\bolt-on.log` | Plugin lines and a copy of the Bolt-On lines |

`BOLT_ON_ROOT` overrides the data folder, `BOLT_ON_KEYS` overrides the
fallback `bolt-on-keys.ini`, and `BOLT_ON_LOG` overrides the Bolt-On log path.

## Plugin entry

`BoltOn.dll` is a Rust `cdylib` built with PowerShell on Windows. It exports
one entry, called by `bin\xinput1_4.dll` on the title's main thread right
before the title entry point executes:

```rust
#[no_mangle]
pub extern "C" fn bbc_mod_init(base: usize, tls_index: u32)
```

- `base` is the mapped title image (`0x140000000` on stock build 1.0.2.1).
- `tls_index` is the title's TLS index.
- The entry never unwinds across the C boundary. Calling it twice is safe; the
  second call does nothing.
- The plugin resolves `bbc_mods.dll` with `GetModuleHandleA` and
  `GetProcAddress`. It needs SDK version 1 and these exports:

| BBC-mods export | Use in Bolt-On |
| --- | --- |
| `bbc_sdk_version() -> u32` | Must return 1 |
| `bbc_sdk_log(ptr: *const u8, len: usize)` | Write a line to `logs\bbc-mods.log` |
| `bbc_sdk_register_switch(group, key, label, help, get, set)` | Register the Bolt-On switches |

If `bbc_mods.dll` or its SDK is missing, the plugin writes one line to
`logs\bolt-on.log` and stays idle. It never crashes the loader. Bolt-On places
its detours with its own checked iced-x86 planner and patch, not with
`bbc_sdk_detour`.

Credit: BBC-mods by fxceless. The Bolt-On plugin and this contract are
GPL-3.0-or-later. Native names and the guarded-call method come from RhaiHook
by itimoreo (<https://github.com/itimoreo/rhaihook>, GPL-3.0-or-later);
`docs/NATIVE-GAPS.md` records which names exist and which do not.

## Mod Settings tab

The plugin registers a `Bolt-On` tab in the pause-menu Mod Settings screen.
BBC-mods saves the state switches in `<Larp>\mods.ini` and applies them live.

| `mods.ini` key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `bolt_on.attachments` | switch | 1 | Apply attachment slots and weapon stats; off restores applied weapons |
| `bolt_on.spawn_parts` | switch | 1 | Create one `CObject` per fitted part and follow the gun; the fault switch, off frees all parts |
| `bolt_on.sounds` | switch | 1 | Play shot and reload WAVs |
| `bolt_on.keybinds` | switch | 1 | Use `settings.ini` `[keys]` (fallback `bolt-on-keys.ini`) |
| `bolt_on.set_config` | switch | 1 | Active set: `config.toml` |
| `bolt_on.set_stock` | switch | 0 | Active set: Stock |
| `bolt_on.set_quiet` | switch | 0 | Active set: Quiet rifle |
| `bolt_on.set_long_range` | switch | 0 | Active set: Long-range rifle |
| `bolt_on.open_editor` | momentary | 0 | Open the in-game attachment editor; reads back off and queues one open |
| `bolt_on.run_selfcheck` | momentary | 0 | Start the 54-part self-check |
| `bolt_on.stop_selfcheck` | momentary | 0 | Stop a running self-check safely |
| `bolt_on.dump_model_boxes` | momentary | 0 | Dump every catalog and sound.rs gun model box to `logs\bolt-on-model-boxes.json` and `.txt` |
| `bolt_on.stop_model_box_dump` | momentary | 0 | Stop a running model box dump safely |

The four set switches are mutually exclusive: switching one on selects that
set and switches the other three off. Switching the active set switch off keeps
that set active, so the active set always survives a restart through
`mods.ini`.

### How to open the attachment editor

1. Pause the game and open **Mod Settings > Bolt-On**.
2. Turn on **Open attachment editor**. The switch reads back off and asks the
   plugin worker to open the panel; **F1** does the same when keybinds are on.
3. The dark panel sits over the game. The held gun is drawn large in the
   centre in side view, with ten slot cards down the left (Muzzle, Barrel,
   Optic, Underbarrel, Laser, Magazine, Stock, Ammo, Charm, Paint). Click a
   slot card, then click a part card in the bottom picker. Clicking a slot
   card can also be done with Up/Down; keys 1 to 9 pick slots 0 to 8 and key 0
   picks slot 9 (Paint).
4. Each pick shows the part on the gun in its fitted bounds, updates the stat
   strip and price, and writes `mods\BoltOn\config.toml` at once. The plugin
   switches the active set to Config file and reloads the loadout, so the
   choice survives a restart. Stock parts are left out of the file, as in the
   browser editor. Core side-by-side compare (**C**) stays on. Three editor
   extras are off by default in `mods\BoltOn\settings.ini` under `[extras]`:
   `photo_mode`, `reticle_choice` and `loadout_card`. Set one to `1` and press
   **F3** to turn it on; when off, its button, label, drawing code and keys do
   nothing. With `reticle_choice = 1`, an add-on optic fitted, the Optic slot
   selected, press **R** or click **Reticle** to cycle crosshair, dot, holo,
   chevron and ring. The choice is saved in `mods\BoltOn\settings.ini` under
   `[reticles]` and is drawn in the editor preview, compare, photo mode,
   loadout card and optic slot card. It is shown in those editor views only;
   it is not drawn over the live aimed view. The game has no verified draw or
   reticle hook, so no live overlay is added (see `docs/ROADMAP.md`).
5. With `photo_mode = 1`, press **P** or click **Photo** for photo mode. Drag or use the arrow keys
   to move the gun, use the mouse wheel or **+/-** to zoom, and press **B** to
   cycle the plain dark, plain light and editor backdrop backgrounds. Press
   **Enter** or **S** to save a 1280×720 PNG to
   `<Larp>\screenshots\bolt-on\<gun-name>_<timestamp>.png`. **Esc** or **P**
   returns to the normal editor unchanged.
6. With `loadout_card = 1`, press **L** or click **Loadout Card** to save a 1280×720 loadout card PNG
   to `<Larp>\screenshots\bolt-on\loadout-<gun-name>_<timestamp>.png`; a
   second save in the same second gets a `-2` suffix. The card shows the gun
   side view with the chosen reticle, the gun name, every fitted part by slot
   and display name, and the changed stats. A stock gun exports a card that
   says it is stock. The card is read-only and does not change the loadout or
   settings.
7. Close the panel with **Esc** or the **Close** button.

Implementation notes:

- The editor edits `config.toml` (set 0), not one of the starter sets.
- It uses the runtime's own `model_key::resolve_attachment_model`,
  `shape::place_parts` and `shape::fit_part_model`, so a part's preview model
  and fit agree with the in-game spawn. A table row or auto-match real model
  shows as `game model <name> 0x<key>`; otherwise the code shape name is shown.
- The game's renderer has no draw callback in the BBC-mods SDK v1, so the
  panel is a topmost dark Win32/GDI window owned by `BoltOn.dll` (no separate
  app or website). The centre side view is drawn from the real gun box from
  `LookupModelByKey` on the held gun; if no box is available the panel says so
  and draws no placeholder gun. The panel header, preview footer and
  `logs\bolt-on.log` state that the game renderer is not reachable from Mod
  Settings and the side view comes from the gun box. An optional user gun GLB
  override is used only when present, matching the runtime.
- The panel loads `config.toml` and the held gun box when it opens; if the
  panel cannot create its window (for example outside Windows or an exclusive
  fullscreen mode) the plugin logs the reason and the game keeps running.
- Photo mode is a pure state and layout layer shared by the panel and an
  offscreen PNG renderer. The live GDI panel cannot capture only the gun area
  cleanly, so **Enter** or **S** renders the current build offscreen at
  1280×720 in the same side-view style and writes it under
  `<Larp>\screenshots\bolt-on\` with the gun name and UTC timestamp in the
  file name. The saved picture has no hint line, buttons or window frame.
  Photo mode does not change the loadout or in-game behaviour. The chosen
  reticle is drawn in the optic area in photo mode and in the saved PNG.
- Reticle choice is stored in `settings.ini` under `[reticles]`, one optic per
  line. Missing optics use their built-in default; bad values warn and use the
  default. The editor writes the choice at once and keeps comments. F3 reloads
  edits; F8 off/on keeps the table and comments. Only while `reticle_choice = 1`,
  the reticle is recorded in the log and F10 readout and drawn only in Bolt-On's
  own editor views; with the extra off, no reticle is drawn, saved, logged or
  added to F10. The live aimed view is unchanged because there is no verified
  reticle, HUD, draw or render hook (see `docs/ROADMAP.md`).
- Loadout card export reuses the photo mode offscreen renderer and writes one
  1280×720 PNG under `<Larp>\screenshots\bolt-on\` with the name
  `loadout-<gun-name>_<UTC timestamp>.png` (a second save in the same second
  gets `-2`). The layout has a header with the gun name, family and stock or
  part count, a gun side-view panel with the chosen reticle, a fitted parts
  panel with slot and display name, and a stats panel with the four menu bars,
  raw damage and changed plan numbers. A small `BOLT-ON` mark sits in the
  corner; there are no URLs, buttons, hint lines or window frames. The card is
  read-only: saving it does not write `config.toml` or `settings.ini` and does
  not reload the loadout. The editor sends the saved path to the runtime as a
  plain log line (`editor: Saved loadout card: <path>`) and shows it in the
  panel notice. The picture uses the same bounds-based side view as photo
  mode, not the live game renderer; if no gun model box is available, the
  editor shows an error and writes no file.

Keybind defaults (`settings.ini` `[keys]`; `bolt-on-keys.ini` is the fallback
for actions missing there):

```ini
open_editor = F1
reload = F3
mod_toggle = F8
quick_cycle = F9
stats_readout = F10
# Attachment editor keys (active while the F1 panel is open)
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

The shipped `[keys]` lists only the core keys. Optional keys `toggle` (F2),
`selfcheck` (F5), `dump_boxes` (F7), `editor_photo` (P), `editor_reticle` (R),
`editor_card` (L), `editor_background` (B), `editor_zoom_in` (+) and
`editor_zoom_out` (-) still work at their built-in defaults; add a line under
`[keys]` by name to change one. The optional editor keys only act while their
`[extras]` switch is on. `stand_in_model` is also accepted in `[keys]` (or the
fallback file); empty or auto uses the gun's own model key.

The global defaults avoid the BBC-mods keys used by First Person (F4) and
Custom Radio (F6, Home, End, PgUp, PgDn, `[`, `]`). F8 (`mod_toggle`) is fixed;
another value warns and keeps F8. Editor keys apply only while the F1 panel has
focus; numbers 1 to 9 pick slots 0 to 8 and 0 picks slot 9 (Paint).
`open_editor` opens the attachment editor and logs the current plan, `toggle`
turns attachment application on or off, `reload` rereads `config.toml`,
the active set, `settings.ini` `[keys]` (with `bolt-on-keys.ini` fallback) and the sound files, `quick_cycle` steps
the held gun through its valid parts one at a time without opening the editor,
saving each choice to `config.toml` and showing a short on-screen line, and
`stats_readout` writes one compact stats block for the held gun to
`logs\bolt-on.log` and shows a short on-screen line. If the game overlay uses
F9 or F10, rebind `quick_cycle` or `stats_readout`.

## Hooks and the scan

The verified RVAs and entry bytes come from BBC-mods' build 1.0.2.1 table in
`mods/chainsaw/src/rva.rs` (stock LarpCity v1.2.2 - v1.3.x, NVIDIA and AMD).
They are turned on in this order, with one plain log line each:

| Order | Hook | RVA | Checked bytes | What it does |
| --- | --- | --- | --- | --- |
| 1 | `WeaponStatWriter` (`SetCurrentPedWeapon`) | `+0x04AA_2E50` | `41 57 41 56 56 57 55 53 48 83` | Records the equipped weapon and wakes the worker after an equip |
| 2 | `WeaponSpecLookup` (`FindWeaponSpec`) | `+0x011F_FE60` | `48 83 EC 28 E8 27 19 E8 FE 48` | Records the last weapon spec pointer |
| 3 | `ShotEvent` (`InitWpnRef`) | `+0x050E_1440` | `56 57 48 83 EC 28 C5 F8 57 C0` | Raises the shot event bit after the original call |
| 4 | `ReloadEvent` | none | none | No verified reload function exists; logs the scan reason, keeps the R-key fallback |
| 5 | `GunModelSwap` (`LookupModelByKey`) | `+0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | Captures the last model info and reads its real `m_bbMin` / `m_bbMax` box |

Before a detour is placed:

1. The bytes at the RVA are checked against the pattern. A mismatch logs one
   plain line and places no patch.
2. iced-x86 decodes complete instructions from the call site until at least
   the pattern length (and at least 5 bytes) are covered. The pattern can end
   in the middle of an instruction; the scanner picks the nearest clean
   instruction boundary after it.
3. Short and near branches in the moved prologue are relocated by iced-x86's
   block encoder. A branch into the middle of a moved instruction or a
   relocation error aborts the scan before any patch.
4. A slot within ±2 GB is allocated first. Other threads are frozen with
   `CreateToolhelp32Snapshot` / `SuspendThread`, any thread stopped in the
   replaced bytes is moved to the matching instruction in the relocated copy,
   the page is made writable, the jump is written, protection is restored,
   the instruction cache is flushed and the threads are resumed.

Example success lines:

```text
Bolt-On: weapon-stat writer hook placed at WeaponStatWriter (+0x4AA2E50): 12 bytes moved, 0 branch(es) relocated
Bolt-On: shot event hook placed at ShotEvent (+0x50E1440): 10 bytes moved, 0 branch(es) relocated
```

Example failure lines:

```text
Bolt-On: weapon-stat writer scan failed: instruction at +0x8 is incomplete: it needs 3 byte(s) but only 2 are left; no patch placed, game keeps running
Bolt-On: reload event scan failed: no verified reload function exists in the BBC-mods 1.0.2.1 table; reload sound keeps the R-key fallback; no patch placed, game keeps running
```

No patch is placed on a mismatch or scan failure, and the game keeps running.

## Attachment shapes on the gun model

The plugin no longer ships a per-gun model bank. Each fitted part is one of
five small code shapes: a tube (suppressor, barrel), a box (brake, optic), a
ring (flash hider, charm), a stick (grip, stock) or a block (magazine). The
shape is sized from the gun's real bounding box, read from the last
`LookupModelByKey` result (`CBaseModelInfo +0x30` / `+0x40`). It is placed at
its `attach:<slot>` node (`muzzle`, `barrel`, `optic`, `underbarrel`,
`magazine`, `stock`, `ammo`, `charm`, `paint`) when an optional GLB supplies
one. On the real host the node map is empty, so every part uses the box edge.
The mounting face touches the node or edge, so the same code shape fits a
small pistol and a long rifle with no gap or float.

If the gun has no `attach:<slot>` node, the plugin computes the place from the
bounding-box edge and logs the fallback:

```text
model: no attach node for magazine=magazine.extended; placed from the rifle bounding box edge
```

A node with a zero or non-finite scale is treated as missing. The old GLBs in
`assets/models/guns/` are not installed or packed; a user may drop one in as an
optional override. The plugin reads its bounding box and nodes with the same
code path.

## Game offsets that are still needed

Bolt-On will not guess an offset. These two pieces have no verified game
layout or loader in the BBC-mods 1.0.2.1 table yet, so they log one plain line
and make no unsafe write:

### 1. `CWeaponInfo` attachment slots and weapon stats

The equipped weapon hash is read through the verified chain
`CPedWeaponManager` at `ped + 0x10B8`, selected hash at `manager + 0x368`,
player ped global at image base `+0x0AB5_6E38`. The `CWeaponInfo` pointer is
`FindWeaponSpec(weapon_hash) + 0x10`.

Still missing: verified offsets in `CWeaponInfo` for:

- ten slots in this order: muzzle, barrel, optic, underbarrel, laser, magazine,
  stock, ammo, charm, paint;
- each slot holds a UTF-8 item id (max 31 bytes), empty for stock;
- twelve normalised fields in this order: damage, rate, recoil, spread,
  range, ads, reload, noise, capacity, move, zoom, pen (stock = 100 for
  fields 0-9, 1.0 for zoom and pen);
- magazine capacity in rounds;
- a restore snapshot per weapon id, including the original model.

BBC-mods only verifies `CWeaponInfo + 0x358` (weapon flags) and
`CWeaponInfo + 0x370/0x374/0x378` (Weapon Wheel tags). Until the slot and stat
offsets are added to BBC-mods' table and checked by Bolt-On, the weapon hook
reads the equipped id but logs `weapon read has no valid slots or stats; weapon
write skipped`. Attachments stay planned only on stock.

### 2. Spawned part objects and live gun nodes

BBC-mods' checked calls create a live `CObject` (`CObjDataInit`,
`CObjCreateSync`, `CObjAddWorldSync`, `GameWorldAdd`) and move it each frame
(`SetEntityMatrixFast`). Bolt-On now uses those calls for one object per
fitted part, with `stand_in_model` or the gun's own `LookupModelByKey` key as
the first stand-in, and frees objects with `QueueDestroyObject` when a part
changes, attachments switch off or the gun is unequipped.

`GetCurWpnEnt` returns a 16-byte `EntityRef16`. Bolt-On checks and disassembles
BBC-mods' verified `EntityToRef16` bytes (`+0x002A_6520`) with iced-x86 at
runtime, follows direct calls, reads the pool base, stride and index mask from
the decoded code, and builds only the inverse with checked reads. It logs
`handle: pool <addr> stride <n> mask <n>` once, then `attach: matrix <ok|odd>`
with the four columns and position read. A bad handle returns nothing; a
null/odd pool or entity pointer, unreadable memory or a pointer that does not
look like an entity logs `handle: path off` once and leaves the game running.
Startup also logs `model key: equipped gun 0x<key>` (or pending, then the key
when the lookup hook sees it) and real GTA VI attachment model keys whose names
contain suppressor, muzzle or scope, read only, for `stand_in_model`. Fake-host
and synthetic-code tests cover handle round-trip, bad-handle refusal,
null/odd-pointer path off, once-only logs, matrix conversion, following a
moving gun, freeing on unequip and part change, `stand_in_model`, the fault
switch and missing calls. `docs/NATIVE-GAPS.md` lists the BBC-mods functions
and the remaining pieces.

### 3. Reload event

The shot event hook is placed on `InitWpnRef`. No verified reload function
exists in the BBC-mods 1.0.2.1 table, so `ReloadEvent` logs its scan reason and
the WAV playback keeps the safe Win32 `R` key edge fallback. Shot playback uses
the placed hook when present.

## Build and test with PowerShell

Run from the repo root on Windows:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-mod.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
```

`tools\build-mod.ps1` runs `cargo build --release` on `native\bolt-on-mod`
and writes `dist\BoltOn.dll` plus `dist\bolt-on-keys.ini`.
`tools\test-mod.ps1` checks the generated catalogue, runs the Rust tests
(plugin entry, Mod Settings switches, fake-image scans with a short/near
branch and an incomplete instruction, code shapes on two gun boxes, a missing
node fallback, the base WAVs and every filter row, keybinds, fake host), builds
the DLL, checks the real `bbc_mod_init` export with a small C# loader, and
tests the PowerShell installer in a temporary fake LarpCity folder. No game is
started.

`tools\install-mod.ps1` copies the DLL to `<Larp>\bin\mods\BoltOn.dll` and
the data files to `<Larp>\mods\BoltOn\`.
