# Bolt-On as a BBC-mods plugin

Bolt-On now runs as a drop-in plugin for **BBC-mods**
(<https://github.com/fxceless/bbc-mods>, GPL-3.0-or-later). BBC-mods is the
universal loader for stock LarpCity v1.2.2 through v1.3.x (NVIDIA and AMD).
It installs `bin\xinput1_4.dll` and `bin\bbc_mods.dll`, never replaces
`larp.exe`, and scans drop-in plugin DLLs.

This file lists the exact drop folders, the plugin entry, the Mod Settings
tab, the game byte checks Bolt-On does, and the game functions and offsets
Bolt-On still needs before attachment stat writes and GLB model swaps turn on.

## Where to drop the files

`<Larp>` is the LarpCity folder: the folder that holds `bin\larp.exe` and
`mods.ini`.

| File or folder | Exact path | Purpose |
| --- | --- | --- |
| BBC-mods loader | `<Larp>\bin\xinput1_4.dll` | Forwards XInput and catches the title start |
| BBC-mods SDK and Mod Settings | `<Larp>\bin\bbc_mods.dll` | `bbc_sdk_*` exports and the pause-menu Mod Settings screen |
| Bolt-On plugin DLL | `<Larp>\bin\mods\BoltOn.dll` | Exports `bbc_mod_init`; scanned by BBC-mods from `bin\mods\*.dll` |
| Bolt-On plugin DLL (user drop) | `<Larp>\mods\BoltOn.dll` | Optional alternate spot; BBC-mods scans `<Larp>\mods\*.dll` first, so it wins |
| Loadout | `<Larp>\mods\BoltOn\config.toml` | Active loadout for attachment set 0, "Config file" |
| Keybinds | `<Larp>\mods\BoltOn\bolt-on-keys.ini` | Plain text keybinds; defaults F1, F2, F3 |
| Shot WAVs | `<Larp>\mods\BoltOn\assets\sounds\` | Twelve `shot.*.wav` files and `index.json` |
| Optional extra sounds | `<Larp>\mods\BoltOn\SideArmSounds\` and `<Larp>\mods\BoltOn\PistolReloads\` | If present, valid WAVs replace layered shots / play on reload |
| Gun models | `<Larp>\mods\BoltOn\assets\models\guns\` | `carbine.glb`, `rifle.glb`, `marksman.glb` |
| Mod settings | `<Larp>\mods.ini` | BBC-mods saves the three Bolt-On switches here; the set choice is session-only |
| Logs | `<Larp>\logs\bbc-mods.log` and `<Larp>\logs\bolt-on.log` | Plugin lines and a copy of the Bolt-On lines |

BBC-mods scans `<Larp>\mods\*.dll` and `<Larp>\bin\mods\*.dll`. A folder such
as `<Larp>\mods\BoltOn\` is not scanned for DLLs, so the data files there do
not clash with the plugin scan.

`BOLT_ON_ROOT` overrides the data folder, `BOLT_ON_KEYS` overrides
`bolt-on-keys.ini`, and `BOLT_ON_LOG` overrides the Bolt-On log path.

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
| `bbc_sdk_register_switch(group, key, label, help, get, set)` | Register the three Bolt-On switches |
| `bbc_sdk_register_choice(group, key, label, help, values, get, set)` | Register the attachment-set choice |
| `bbc_sdk_detour(target, entry_ptr, entry_len, rip_rel_ptr, rip_rel_len, hook, original_out) -> i32` | Place a detour only after Bolt-On's own byte check passes |

If `bbc_mods.dll` or its SDK is missing, the plugin writes one line to
`logs\bolt-on.log` and stays idle. It never crashes the loader.

Credit: BBC-mods by fxceless. The Bolt-On plugin and this contract are
GPL-3.0-or-later.

## Mod Settings tab

The plugin registers a `Bolt-On` tab in the pause-menu Mod Settings screen.
BBC-mods saves the three switches in `<Larp>\mods.ini` and applies them live.
BBC-mods does not write choices to `mods.ini`; the active attachment set starts at
0 ("Config file") each launch and changes live while the game is running.

| `mods.ini` key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `bolt_on.attachments` | switch | 1 | Apply attachment slots and weapon stats; off restores applied weapons |
| `bolt_on.sounds` | switch | 1 | Play shot and reload WAVs |
| `bolt_on.keybinds` | switch | 1 | Use `bolt-on-keys.ini` |
| `bolt_on.set` | choice | 0 | Active attachment set: 0 Config file, 1 Stock, 2 Quiet rifle, 3 Long-range rifle |

Keybind file defaults:

```ini
open_editor = F1
toggle = F2
reload = F3
```

These do not clash with the game's controls or the BBC-mods defaults used by
First Person (F4) and Custom Radio (F6, Home, End, PgUp, PgDn, `[`, `]`).
`open_editor` logs the current plan, `toggle` turns attachment application on
or off, and `reload` rereads `config.toml`, the active set, the keybind file
and the sound files.

## Game byte pattern checks

Bolt-On uses BBC-mods' approach: before a game function is called or patched,
the first bytes at its RVA are checked. The verified RVAs and entry bytes
below come from BBC-mods' build 1.0.2.1 table in
`mods/chainsaw/src/rva.rs` (stock LarpCity v1.2.2 - v1.3.x, NVIDIA and AMD):

| Function | RVA from image base | Bytes checked | Use |
| --- | --- | --- | --- |
| `GetCurPedWpn` | `+0x0213_CCD0` | `41 57 41 56 41 54 56 57 55 53` | Current equipped weapon hash helper |
| `SetCurrentPedWeapon` | `+0x04AA_2E50` | `41 57 41 56 56 57 55 53 48 83` | Equip change helper |
| `FindWeaponSpec` | `+0x011F_FE60` | `48 83 EC 28 E8 27 19 E8 FE 48` | Weapon spec lookup helper |
| `LookupModelByKey` | `+0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | Model key lookup helper |
| `ModelReqRequest` | `+0x016F_74F0` | `56 57 53 48 83 EC 60 48 89 D3` | Stage 1 model stream request helper |
| `ModelReqHasLoaded` | `+0x0207_8B00` | `0F B6 41 14 83 F8 01 75 09 48` | Model loaded check helper |
| `StrReqModel` | `+0x007A_0F90` | `41 57 41 56 41 55 41 54 56 57` | Stage 2 model stream request helper |

Additional offsets used by the BBC-mods table for those helpers:
`CPedWeaponManager` at `ped + 0x10B8`, selected weapon hash at
`weapon_manager + 0x368`, player ped global at image base `+0x0AB5_6E38`.
Bolt-On does not write game memory using these offsets yet; it only verifies
the bytes before using a helper.

Bolt-On checks these bytes but does not place a detour on them yet. Some of the
10-byte checks end in the middle of an instruction or contain a short relative
branch, and a copied prologue with an unadjusted branch could crash the game.
Bolt-On waits for a verified hookable prologue and hook contract before using
`bbc_sdk_detour`.

A byte mismatch logs one plain line per function, for example:

```text
Bolt-On: game bytes do not match for FindWeaponSpec at +0x11FFE60 (wanted 48 83 EC 28 E8 27 19 E8 FE 48); no patch placed, game runs unchanged
```

No patch is placed on a mismatch, and the game keeps running. The hook engine
is also tested against a fake image with good bytes, bad bytes and wildcard
patterns (`??`).

## Functions and offsets the game must still expose

BBC-mods proves the loader and the helpers above. It does not yet have
verified game functions or offsets for attachment slots/stats, shot/reload
events or GLB gun model swaps. Bolt-On will not guess an offset. It logs that
the pattern is missing, leaves that feature off and changes no game memory.
The full contract follows.

### 1. Equipped weapon and attachment slots

Required from the game build:

- The currently equipped weapon id (the selected weapon hash from
  `CPedWeaponManager` at `ped + 0x10B8`, `+0x368`, or `GetCurPedWpn`).
- The weapon's `CWeaponInfo` pointer (`FindWeaponSpec(weapon_hash) + 0x10` per
  BBC-mods' `set_weapon_spec_wheel_tag`).
- Verified attachment-slot ids and weapon-stat offsets in `CWeaponInfo`:
  - nine slots in this order: muzzle, barrel, optic, underbarrel, magazine,
    stock, ammo, charm, paint;
  - each slot holds a UTF-8 item id (max 31 bytes), empty for stock;
  - twelve normalised fields in this order: damage, rate, recoil, spread,
    range, ads, reload, noise, capacity, move, zoom, pen (stock = 100 for
    fields 0-9, 1.0 for zoom and pen);
  - magazine capacity in rounds;
  - a restore snapshot per weapon id, including the original model.

BBC-mods only verifies `CWeaponInfo + 0x358` (weapon flags) and
`CWeaponInfo + 0x370/0x374/0x378` (Weapon Wheel tags). It has no verified
offsets for the slot table or the twelve stats. Those offsets must be added
to BBC-mods' build table (and a byte pattern added to Bolt-On) before Bolt-On
writes them. Until then `WeaponSlotRead`, `WeaponSlotWrite` and
`WeaponStatWrite` stay unverified and nothing is patched.

### 2. Shot and reload events

Required from the game build:

- `ShotEvent`: called by the game when the player fires a shot, or an event
  bit exposed by a verified hook.
- `ReloadEvent`: called by the game when the player starts a reload, or an
  event bit exposed by a verified hook.

When verified, Bolt-On plays the matching WAV from
`<data>\assets\sounds\` (or `SideArmSounds\` / `PistolReloads\` when
present). On stock LarpCity today, without those verified event hooks, the
plugin uses a safe Win32 fallback: a left-mouse-button edge plays a shot sound
and an `R` key edge plays a reload sound, through Windows `winmm`
`PlaySoundW`. This fallback does not read or patch game memory and is
untested in the real game.

### 3. Gun model swap

Required from the game build:

- `GunModelSwap(weapon_id: u32, glb_path: *const u8)` or an equivalent
  verified game hook that can load a Bolt-On `.glb` file
  (`assets\models\guns\carbine.glb`, `rifle.glb` or `marksman.glb`) and show
  it for the equipped weapon, plus a restore call.

BBC-mods' model helpers (`LookupModelByKey`, `ModelReqRequest`,
`ModelReqHasLoaded`, `StrReqModel`) stream the game's own model keys, not
external GLB files. Bolt-On therefore keeps the GLB swap hook off on stock
LarpCity, logs `GunModelSwap` as unverified and places no patch. The model
files are still checked with a GLB header check (`glTF` version 2, JSON
chunk, declared length) before any hook would receive them.

### 4. Key input and sound playback

No game function is needed:

- Key input uses Win32 `GetAsyncKeyState`, the same way BBC-mods First Person
  reads its key. `bolt-on-keys.ini` names the three actions.
- WAV playback uses Win32 `winmm` `PlaySoundW` with `SND_FILENAME |
  SND_ASYNC | SND_NODEFAULT | SND_NOSTOP`. It returns at once and drops a
  sound when another is busy, so it never blocks the game.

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
(plugin entry, Mod Settings register, byte patterns against a fake image,
keybind parsing, sound loading, attachment logic, fake host), builds the DLL,
checks the real `bbc_mod_init` export with a small C# loader, and tests the
PowerShell installer in a temporary fake LarpCity folder. No game is started.

`tools\install-mod.ps1` copies the DLL to `<Larp>\bin\mods\BoltOn.dll` and
the data files to `<Larp>\mods\BoltOn\`. Add `-Force` to replace existing
files.
