# Launcher ABI for the native Bolt-On mod

This is the full contract between the mod-friendly launcher for the game and
`BoltOn.dll`. The header is
[`native/bolt-on-mod/include/larphook_mod_api.h`](../native/bolt-on-mod/include/larphook_mod_api.h).
Both sides use this exact version 1 layout. No offsets of the game are defined
here: the launcher keeps its own verified game-build table and maps the
semantic fields below to that table. The mod never reads game memory itself.

## Call sequence

1. The launcher loads top-level `.dll` files from `<Larp>\mods\` with
   `LoadLibraryW` and **keeps each `HMODULE`**. `BoltOn.dll` is one of them.
2. Before the title main thread starts, the launcher maps the title and
   installs its hooks as it does today.
3. After the title is mapped and the weapon hooks are ready, the launcher calls
   `larphook_mod_entry(&host)` **once** with a pointer to `LarphookHostApi`.
4. The launcher keeps the `HMODULE` and the host table alive until the process
   exits. The mod starts one worker thread and returns at once.
5. When the game exits (or before the launcher unloads the DLL), the launcher
   restores every weapon snapshot it still holds. The mod also calls
   `weapon_restore` when the player toggles it off or changes weapon.

If the title is not mapped yet or a hook is not ready, leave that function
pointer null. The mod logs which hook is missing, disables only that feature
and keeps running.

## Export

```c
uint32_t LARPHOOK_CALL larphook_mod_entry(const LarphookHostApi* host);
```

- Calling convention: `__cdecl` on Windows (`extern "C"` in Rust).
- Return value: `LARPHOOK_MOD_ABI_VERSION` (1) when the host table is accepted.
- Return value: `0` for a null pointer, `abi_version != 1`, or
  `struct_size < 88`. The mod does nothing else in that case.
- If `abi_version == 1` and `struct_size >= 88` but the game version string is
  not `1.3.1` (or `1.3.1-...` / `1.3.1....`), the mod logs one warning, returns
  `1`, disables all game hooks and keeps running. The launcher can choose to
  skip the call when its game build is not verified.
- Calling it a second time in the same process returns `1` and logs a warning;
  no second worker starts.

## Constant sizes and offsets

All values are for 64-bit Windows. Add `#include <stdint.h>` in C.

### `LarphookWeaponState` (352 bytes)

| Offset | Size | Field | Meaning |
| --- | --- | --- | --- |
| 0 | 4 | `uint32_t struct_size` | Always 352 (`LARPHOOK_WEAPON_STATE_SIZE`) |
| 4 | 4 | `uint32_t weapon_id` | Opaque host weapon id; 0 = none |
| 8 | 4 | `uint32_t flags` | Bit 0 `EQUIPPED`, bit 1 `SLOTS_VALID`, bit 2 `STATS_VALID` |
| 12 | 4 | `uint32_t rounds` | Magazine capacity in rounds |
| 16 | 288 | `char slots[9][32]` | Fitted part id per slot, UTF-8, NUL-padded, `""` = stock |
| 304 | 48 | `float stats[12]` | Normalised weapon fields, order below |

Slot index order (`slots[i]`):

| i | Slot | i | Slot | i | Slot |
| --- | --- | --- | --- | --- | --- |
| 0 | muzzle | 1 | barrel | 2 | optic |
| 3 | underbarrel | 4 | magazine | 5 | stock |
| 6 | ammo | 7 | charm | 8 | paint |

Stat index order (`stats[i]`):

| i | Field | Stock value | Meaning |
| --- | --- | --- | --- |
| 0 | damage | 100.0 | Percent of stock |
| 1 | rate | 100.0 | Percent of stock |
| 2 | recoil | 100.0 | Percent of stock |
| 3 | spread | 100.0 | Percent of stock |
| 4 | range | 100.0 | Percent of stock |
| 5 | ads | 100.0 | Percent of stock (aim-down-sights time) |
| 6 | reload | 100.0 | Percent of stock |
| 7 | noise | 100.0 | Percent of stock |
| 8 | capacity | 100.0 | Percent of stock |
| 9 | move | 100.0 | Percent of stock |
| 10 | zoom | 1.0 | Multiplier |
| 11 | pen | 1.0 | Armour-piercing level |

The launcher's `weapon_read` converts its game fields into these normalised
units (stock = 100 for 0..9, 1.0 for 10 and 11). `weapon_write` converts them
back using the launcher's verified build table.

### `LarphookHostApi` (88 bytes)

| Offset | Size | Field | Meaning |
| --- | --- | --- | --- |
| 0 | 4 | `uint32_t abi_version` | Must be 1 (`LARPHOOK_MOD_ABI_VERSION`) |
| 4 | 4 | `uint32_t struct_size` | Must be `sizeof(LarphookHostApi)` = 88 |
| 8 | 8 | `void* user` | Opaque pointer passed back to every callback |
| 16 | 8 | `const char* game_version` | UTF-8, NUL-terminated, for example `"1.3.1"`; may be null |
| 24 | 8 | `log` | `void (cdecl*)(void* user, uint32_t level, const char* message)` |
| 32 | 8 | `weapon_read` | `int32_t (cdecl*)(void* user, LarphookWeaponState* out)` |
| 40 | 8 | `weapon_write` | `int32_t (cdecl*)(void* user, const LarphookWeaponState* state)` |
| 48 | 8 | `weapon_restore` | `int32_t (cdecl*)(void* user, uint32_t weapon_id)` |
| 56 | 8 | `sound_play` | `int32_t (cdecl*)(void* user, const char* wav_path, uint32_t channel, float volume)` |
| 64 | 8 | `model_swap` | `int32_t (cdecl*)(void* user, uint32_t weapon_id, const char* glb_path)` |
| 72 | 8 | `poll_events` | `uint32_t (cdecl*)(void* user)` |
| 80 | 8 | `key_down` | `int32_t (cdecl*)(void* user, uint32_t vk)` |

All callbacks except `log` may be null. `log` should be provided; without it
the mod still runs and stays quiet.

## Callback contract

All callbacks are called from the mod's worker thread (about every 16 ms).
The launcher must make them thread-safe, or marshal them to the game thread
before touching game state. `log` may be called at any time. Messages are
UTF-8, NUL-terminated, one line each. Levels: 0 debug, 1 info, 2 warn,
3 error.

Return codes for `weapon_*`, `sound_play` and `model_swap`:
`0` = OK, `1` = no weapon (`weapon_read` only), `2` = unsupported / disabled,
negative or other positive = error (the mod logs and continues).

### `weapon_read(user, out)`

- Fill `out->struct_size = 352`; set `weapon_id` to a stable nonzero id for the
  equipped weapon; set `flags` to `EQUIPPED | SLOTS_VALID | STATS_VALID` (7)
  when all fields are real. Set `rounds` to the magazine capacity and `stats`
  to the live normalised values.
- Return `0` with a weapon; `1` when no weapon is equipped now (the mod waits
  and tries again next tick); `2` if the hook/build does not support it.
- The mod copies the first reading of a weapon as its baseline and computes
  every write from that baseline, so repeated ticks do not compound changes.

### `weapon_write(user, state)`

- Apply the full state to the equipped weapon: `weapon_id` (equip if needed),
  `rounds`, `slots[0..8]`, and `stats[0..11]`. The mod has already validated
  the loadout and computed the numbers; the launcher only maps them to the
  game build.
- Before the first write for a weapon id, save the launcher's own snapshot of
  every field it is about to change (equipment, slots, stats, rounds, model).
  Keep that snapshot until `weapon_restore` or process exit.
- Return `0` on success.

### `weapon_restore(user, weapon_id)`

- Restore the snapshot saved before the first write for that weapon id,
  including the model swap and slots. `weapon_id == 0` means the currently
  equipped weapon.
- Return `0` on success. Return `2` if unsupported.
- The launcher should also call this for every snapshot it still holds when
  the game exits.

### `sound_play(user, wav_path, channel, volume)`

- `wav_path` is an absolute path to a 16-bit PCM WAV file inside the mod
  folder (the mod checks the header first). `channel` is 0 for a shot and 1 for
  a reload. `volume` is always 1.0; do not raise the master volume.
- Play the file once. Return `0` if played, `2` if audio is not available.
- If the audio system is busy or the same channel is already playing, return a
  nonzero code or drop the new sound; never block or crash the game.

### `model_swap(user, weapon_id, glb_path)`

- Load the GLB file at `glb_path` (an absolute path under
  `assets\models\guns\`) and show it as the equipped weapon's model for
  `weapon_id`. The mod picks `carbine.glb`, `rifle.glb` or `marksman.glb` from
  the loadout family (pistol/smg = carbine, rifle = rifle, sniper/lmg/shotgun =
  marksman).
- Return `0` on success, `2` if the model hook is not available. The launcher
  owns the mesh upload and must restore the original model in
  `weapon_restore`.

### `poll_events(user)`

- Return a bitmask of events since the last call, then clear them:
  - `1` (`LARPHOOK_EVENT_SHOT`): the player fired a shot.
  - `2` (`LARPHOOK_EVENT_RELOAD`): the player started a reload.
  - `4` (`LARPHOOK_EVENT_WEAPON_CHANGED`): the equipped weapon changed or was
    equipped. The mod reads the new weapon and applies the loadout to it.
- Return `0` when nothing happened. Do not queue old events across calls.
- If null, the mod logs that shot and reload sounds are off.

### `key_down(user, vk)`

- Optional. Return 1 while the Win32 virtual-key code `vk` is down, else 0.
- If null, the mod reads `GetAsyncKeyState` itself on Windows. Defaults are
  `F6` (open editor summary in the log), `F7` (toggle mod off/on) and `F8`
  (reload `config.toml` and the keybind file). These do not clash with the
  game's default controls. The keybind file is `bolt-on-keys.ini` beside
  `BoltOn.dll` (override with `BOLT_ON_KEYS`).

## Where the mod finds files

- Package root: `BOLT_ON_ROOT` if set; else
  `<dll-dir>\LarpHook\packages\larp.bolt-on`; else
  `<game-dir>\mods\LarpHook\packages\larp.bolt-on`; else the DLL folder if it
  has `config.toml` or `assets\sounds\`.
- Loadout: `<package-root>\config.toml` (same format the browser editor
  exports).
- Sounds: `<package-root>\assets\sounds\` (the 12 layered shot WAVs). If a
  `SideArmSounds` folder is found under the package root or DLL folder, its
  valid WAVs replace the layered shot files. If a `PistolReloads` folder is
  found, its WAVs play for reloads; otherwise the reload sound is silent.
- Models: `<package-root>\assets\models\guns\{carbine,rifle,marksman}.glb`.

## Launcher implementation checklist

1. Keep `HMODULE` from `LoadLibraryW` in the mod scan.
2. After title mapping and hook setup, for `BoltOn.dll`, resolve the export
   `larphook_mod_entry` with `GetProcAddress` and call it with the host table.
3. Map each `weapon_read/write/restore` request to the verified build table
   for the game version. If a field cannot be mapped, return `2`; do not guess
   an offset.
4. Implement `sound_play` and `model_swap` as optional hooks; leave them null
   until their game path is verified.
5. Implement `poll_events` from the verified shot, reload and weapon-change
   events; leave it null if not ready.
6. Restore all snapshots on exit. Log a failed call once; never let a failed
   mod call stop the game.
