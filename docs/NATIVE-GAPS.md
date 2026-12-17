# Native gaps: what rhaihook and BBC-mods actually provide

Checked on 15 December 2026 against:

- [itimoreo/rhaihook](https://github.com/itimoreo/rhaihook), GPL-3.0-or-later,
  release `v0.1.0` (build 1.0.2.1).
- [fxceless/bbc-mods](https://github.com/fxceless/bbc-mods), GPL-3.0-or-later,
  commit `7bd9aadd38333dccaf5fc6fa9d39ff86602fc47a`.

No game was started and no game file was read. The checks below are source
checks and fake-image tests only.

## The short answer

RhaiHook does **not** ship the 6,800-name native list. Its README says
`natives.tsv` is optional and is not included; the release notes repeat that.
The source has about 40 checked names in `src/natives.rs` (`BUILT_IN`). None of
them is a weapon-model, bone, draw/attach, reload or fire native.

BBC-mods does **not** call those features by native name either. It uses
checked RVAs and entry bytes from its build 1.0.2.1 table, then calls the game
functions directly. Its chainsaw mod is the only module that creates and moves
extra geometry: it creates a `CObject` synchronously and sets its matrix every
frame. It does not draw arbitrary attachment shapes.

So Bolt-On can read the real gun box from BBC-mods' `LookupModelByKey` hook
and has the BBC-mods calls to spawn one `CObject` per fitted part, move it with
`SetEntityMatrixFast` and free it with `QueueDestroyObject`. `GetCurWpnEnt`
returns a 16-byte `EntityRef16`, not a `CEntity*`, so the host now checks and
disassembles BBC-mods' verified `EntityToRef16` bytes at runtime with iced-x86,
reads the pool base, stride and index mask from that code, and builds only the
inverse with checked reads. It logs `handle: pool <addr> stride <n> mask <n>`
once, then `attach: matrix <ok|odd>` with the numbers read; a failed check
logs `handle: path off` once and keeps running. Startup also logs the equipped
gun model key and real GTA VI attachment model keys whose names contain
suppressor, muzzle or scope. Reload still has no verified native and logs
`native missing: MAKE_PED_RELOAD`.

## RhaiHook names that exist

These are the only names in RhaiHook's `BUILT_IN` table that are close to the
work. They are called as `native(name, [args])` or `native_int`, `native_bool`,
`native_entity`, and so on. RhaiHook resolves the name to the 64-bit id, then
calls the game handler with the argument slots described in its README.

| Name | 64-bit id | RhaiHook call shape | What it does | Source |
| --- | --- | --- | --- | --- |
| `REQUEST_MODEL` | `0x9DB9_03CF_05D7_01C5` | `native("REQUEST_MODEL", [model_hash])` | Requests a model by hash | `src/natives.rs`, `BUILT_IN` |
| `HAS_MODEL_LOADED` | `0x622A_2E49_ED7C_4747` | `native_bool("HAS_MODEL_LOADED", [model_hash])` | Whether a requested model is loaded | `src/natives.rs`, `BUILT_IN` |
| `SET_MODEL_AS_NO_LONGER_NEEDED` | `0xD742_B065_B526_9106` | `native("SET_MODEL_AS_NO_LONGER_NEEDED", [model_hash])` | Releases a model | `src/natives.rs`, `BUILT_IN` |
| `PLAYER_PED_ID` | `0x6471_F11F_F69D_8A77` | `native_entity("PLAYER_PED_ID")` | Local player entity | `src/natives.rs`, `BUILT_IN` |
| `GET_ENTITY_COORDS` | `0x6C66_0BB2_5792_A0F9` | `native_vec3("GET_ENTITY_COORDS", [entity, alive])` | Entity world position | `src/natives.rs`, `BUILT_IN` |
| `SET_ENTITY_COORDS_NO_OFFSET` | `0x53E2_5C7A_DC65_CCAE` | `native("SET_ENTITY_COORDS_NO_OFFSET", [entity, vec3, x, y, z])` | Sets an entity position | `src/natives.rs`, `BUILT_IN` |
| `SET_ENTITY_VISIBLE` | `0x37B2_7ED0_E86B_4B03` | `native("SET_ENTITY_VISIBLE", [entity, visible])` | Shows or hides an entity | `src/natives.rs`, `BUILT_IN` |
| `SET_ENTITY_INVINCIBLE` | `0x3BD9_0347_5A3C_78C9` | `native("SET_ENTITY_INVINCIBLE", [entity, on])` | Makes an entity invincible | `src/natives.rs`, `BUILT_IN` |
| `GET_ENTITY_SPEED` | `0x5ACC_207E_0494_5AEF` | `native_float("GET_ENTITY_SPEED", [entity])` | Entity speed | `src/natives.rs`, `BUILT_IN` |
| `GET_VEHICLE_PED_IS_IN` | `0xE5D1_5782_9F6B_52FE` | `native_entity("GET_VEHICLE_PED_IS_IN", [ped, last])` | Vehicle the ped is in | `src/natives.rs`, `BUILT_IN` |
| `CREATE_PED` | `0x0565_F19B_4871_29C6` | `native_entity("CREATE_PED", [type, model, x, y, z, heading, networked])` | Creates a ped | `src/natives.rs`, `BUILT_IN` |
| `DELETE_PED` | `0x066C_9A3A_33F1_0EBF` | `native("DELETE_PED", [pointer(ped)])` | Deletes a ped | `src/natives.rs`, `BUILT_IN` |
| `DOES_ENTITY_EXIST` | `0xD1F0_E988_2BD4_2914` | `native_bool("DOES_ENTITY_EXIST", [entity])` | Entity existence | `src/natives.rs`, `BUILT_IN` |

RhaiHook's `natives.tsv` format is `hash<TAB>namespace<TAB>name|name`. The
file is not in the repository or the release zip. A user can supply one, but
Bolt-On must not ship or guess one.

## RhaiHook names that do not exist

These are the names Bolt-On looked for. None is in `BUILT_IN`, and no
`natives.tsv` is shipped to resolve them:

| Wanted | Why it is needed | Status |
| --- | --- | --- |
| `GET_ENTITY_MODEL` | Weapon model/drawable hash from the held weapon entity | Not in RhaiHook |
| `GET_MODEL_DIMENSIONS` | Model box for the gun | Not in RhaiHook |
| `GET_ENTITY_BONE_COORDS` | Bone/component position on the gun | Not in RhaiHook |
| `GET_PED_BONE_COORDS` | Ped hand/attachment position | Not in RhaiHook |
| `ATTACH_ENTITY_TO_ENTITY` | Attach an object to a component | Not in RhaiHook |
| `CREATE_OBJECT` | Create an attachment object | Not in RhaiHook |
| `MAKE_PED_RELOAD` | Reload event | Not in RhaiHook |
| `FORCE_WEAPON_FIRE` | Fire event | Not in RhaiHook |

The plugin logs one line per missing name, for example:

```text
native missing: GET_ENTITY_MODEL
native missing: GET_MODEL_DIMENSIONS
native missing: GET_ENTITY_BONE_COORDS
native missing: MAKE_PED_RELOAD
```

It does not call a guessed id or address.

## BBC-mods functions that do exist

BBC-mods uses checked RVAs, not native names. The entry bytes are checked
before every call. These are the functions relevant to geometry and weapons:

| Function | RVA | Entry bytes | Signature used by BBC-mods | Source |
| --- | --- | --- | --- | --- |
| `LookupModelByKey` | `+0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | `(key: u64, out_idx: *mut u32, allow: u8) -> *mut CBaseModelInfo` | `mods/chainsaw/src/rva.rs` |
| `GetEntitySkeleton` | `+0x04E2_58A0` | `56 48 83 EC 20 48 89 CE E8 43 00 00` | `(entity: usize) -> usize` | `mods/chainsaw/src/rva.rs` |
| `GetBoneIdxFromTag` | `+0x0007_46E0` | `41 57 41 56 41 55 41 54 56 57 55 53` | `(skeleton: usize, tag: u32, out: *mut i32) -> u8` | `mods/chainsaw/src/rva.rs` |
| `GetEntityBonePos` | `+0x00AA_A700` | `41 56 56 57 53 48 83 EC 58 4C 89 C6` | `(entity: usize, tag: u32, out: *mut [f32; 4]) -> u8` | `mods/chainsaw/src/rva.rs` |
| `EntityToRef16` | `+0x002A_6520` | `41 56 56 57 53 48 83 EC 38` | `(entity: usize, out: *mut [u64; 2], mode: u32)` | `mods/chainsaw/src/rva.rs` |
| `GetCurWpnEnt` | `+0x0213_CE40` | `56 57 48 83 EC 28 48 85 D2 48` | `(out: *mut [u64; 2], ped: usize, slot: u32)` | `mods/chainsaw/src/rva.rs` |
| `GetCurPedWpn` | `+0x0213_CCD0` | `41 57 41 56 41 54 56 57 55 53` | `(ref16: *const [u64; 2], out_hash: *mut u32, a: u32, b: u8) -> u8` | `mods/chainsaw/src/rva.rs` |
| `SetEntityMatrixFast` | `+0x0011_D0A0` | `C5 FC 10 02 C5 FC 10 4A 20 C5` | `(entity: usize, matrix: *const Mat34V, upd_phys: u8, upd_bounds: u8, warp: u8)` | `mods/chainsaw/src/rva.rs` |
| `SetEntityVisible` | `+0x03C2_59A0` | `56 53 48 83 EC 38 48 8B 01 48` | `(ref16: *const [u64; 2], visible: u8)` | `mods/chainsaw/src/rva.rs` |
| `CObjDataInit` | `+0x0068_DE80` | `56 57 53 48 83 EC 20 C5 FA 10` | `(data: *mut u8, model_idx: u32, flags: u32) -> *mut u8` | `mods/chainsaw/src/rva.rs` |
| `CObjCreateSync` | `+0x00BE_1DF0` | `41 57 41 56 56 57 55 53 48 81` | `(data: *const u8, flag: u8) -> usize` | `mods/chainsaw/src/rva.rs` |
| `CObjAddWorldSync` | `+0x00BA_2920` | `41 56 56 57 55 53 48 83 EC 50` | `(cobj: usize, data: *const u8)` | `mods/chainsaw/src/rva.rs` |
| `GameWorldAdd` | `+0x0509_C0B0` | `48 83 EC 58 31 C0 44 88` | `(cobj: usize, interior: u32, a: u8, b: u8)` | `mods/chainsaw/src/rva.rs` |
| `QueueDestroyObject` | `+0x009E_A7E0` | `56 48 83 EC 20 48 89 CE 8B 89` | `(cobj: usize) -> u8` | `mods/chainsaw/src/rva.rs` |

BBC-mods also verifies the `CBaseModelInfo` layout used here:

- `+0x30`: `m_bbMin` (`Vec4`, three `f32` used)
- `+0x40`: `m_bbMax` (`Vec4`, three `f32` used)
- `+0x60`: `m_key64`

Source: `mods/intimacy/src/rva.rs`, `entity_model_key64_and_aabb`.

## What Bolt-On now does

`GameHost::gun_model` reads the last `LookupModelByKey` result captured by the
placed `GunModelSwap` hook. It reads `m_bbMin` and `m_bbMax` from the model
info, checks that the box is finite, positive and gun-sized, and returns a
`GunModel` with that real box and an empty node map. The runtime then places
each fitted part from the box edge and logs the fallback.

The model swap runs even when the `CWeaponInfo` slot/stat offsets are not
verified. Before this change it was behind a successful stat write, so the
real host never reached it.

The attachment object path is now wired end to end:

- The `Bolt-On` tab has a single fault switch,
  `bolt_on.spawn_parts` / **Spawn attachment objects**, which frees every
  spawned part when switched off.
- `settings.ini` `[keys]` (and fallback `bolt-on-keys.ini`) has `stand_in_model`, an optional 64-bit model key.
  Empty or `auto` uses the gun's own model key captured by
  `LookupModelByKey`. A real part key can be typed there without rebuilding.
- `GameHost` checks each BBC-mods entry before using it: `GetCurWpnEnt`,
  `GetEntitySkeleton`, `GetBoneIdxFromTag`, `GetEntityBonePos`,
  `SetEntityMatrixFast`, `LookupModelByKey`, `CObjDataInit`, `CObjCreateSync`,
  `CObjAddWorldSync`, `GameWorldAdd`, `QueueDestroyObject` and the BBC-mods
  model-stream calls for a non-resident stand-in.
- The runtime creates one `CObject` per fitted part, moves it to the gun's
  `attach:<slot>` bone every tick, and calls `QueueDestroyObject` when the part
  changes, the attachments are switched off, or the gun is unequipped.
- Matrix sanity reads four columns at the verified `CEntity` matrix offsets.
  The three basis `w` lanes must read `0, 0, 0`; the fourth lane is the RAGE 9
  packed sector word, so the position is unpacked and checked as a finite
  point. The first check logs `attach: matrix ok` or `attach: matrix odd` once.
- Spawn log: `attach: spawned <slot> model 0x<key>` once per slot and key.
  Missing call log: `attach: missing <call>` once per call.
- Runtime handle inverse: `EntityToRef16` (`+0x002A_6520`, entry
  `41 56 56 57 53 48 83 EC 38`) is checked before use and decoded with
  iced-x86. The analysis follows direct calls, finds the RIP-relative pool
  descriptor global, reads the pool base field and stride, reads the index
  mask from the handle expression or pool field, and records where the handle
  sits in the 16-byte reference. It logs
  `handle: pool <addr> stride <n> mask <n>` once, then
  `attach: matrix <ok|odd>` with the four columns and position read. The
  inverse masks the index bits, multiplies by the stride and adds the pool
  base. A null/odd pool or entity pointer, unreadable memory or a pointer
  whose first bytes/type do not look like an entity turns the path off and
  logs `handle: path off` once. A bad or zero handle returns nothing without
  crashing.
- Startup model keys: `model key: equipped gun 0x<key>` when the
  `LookupModelByKey` hook has supplied it (otherwise logged on the first
  lookup), and one `model key: <name> 0x<key>` line for each real GTA VI
  attachment model name containing suppressor, muzzle or scope, hashed with
  the game's MurmurHash3_x64_128 low-64 model-key function. Read only.

The fake-host and synthetic-code tests prove handle round-trip through the
game's packing, bad-handle refusal, null/odd-pointer path off, field log order
and once-only logging, plus spawn, follow, free, stand-in model, switch and
missing-call behaviour. The real build's exact `EntityToRef16` instruction
stream is not available outside the game; if its shape differs the path logs
`handle: path off` instead of guessing.

## What is still missing

### 1. Live gun bones on the real build

The inverse of `EntityToRef16` is now derived at runtime, so the host can turn
the `GetCurWpnEnt` reference into a checked entity pointer and read its matrix
and `attach:<slot>` bone. The synthetic instruction test proves the decoder;
the real build's exact instruction stream was not available here. If the
runtime decoder does not find a pool base, stride and index mask in the real
function, it logs `handle: path off` once and leaves the game running. There are
still no verified `attach:<slot>` bone tags in BBC-mods' table, so parts use the
gun box edge fallback until those exist.

### 2. Per-shape attachment model keys

The startup log now lists real GTA VI attachment model keys containing
suppressor, muzzle or scope (plus the equipped gun key when the game supplies
it). Nate can copy one into `stand_in_model`. There is still no automatic
per-shape mapping for magazine, stock, grip and the other shapes.

Needed: a verified model key per shape (or accept one `stand_in_model` prop for
all parts). The plugin already requests unknown keys through BBC-mods' checked
model-stream calls before creating the `CObject`.

### 3. Reload event

No reload function is in RhaiHook's `BUILT_IN` list or BBC-mods' checked table.
The plugin keeps the safe Win32 `R` key edge and logs
`native missing: MAKE_PED_RELOAD`.

Needed: a verified reload function with entry bytes, or a native name table
with `MAKE_PED_RELOAD`.

### 4. Fire event

The shot event is already covered by BBC-mods' checked `InitWpnRef` hook
(`+0x050E_1440`, entry `56 57 48 83 EC 28 C5 F8 57 C0`). No separate fire
native is needed for the current sound path. `FORCE_WEAPON_FIRE` is not in
RhaiHook and is not used.

### 5. Laser beam look and rest

The dedicated `laser` slot spawns real entities for a thin beam and dot
(`docs/GUIDE.md#laser`). The spawn/follow/free path uses checked BBC-mods calls and
the checked `WorldProbe` raycast. Still missing: a verified emissive/tint call
or custom beam primitive, so the beam is a very thin plain game-model entity,
not a red glowing line, and there is no light or decal. The `WorldProbe`
constants and live rebuild on a weapon swap need a real-PC test.

## Credits

- RhaiHook by itimoreo, GPL-3.0-or-later:
  <https://github.com/itimoreo/rhaihook>. Its native binding method (read the
  64-bit id from the handler's cold block, call through a guarded handler) and
  its `BUILT_IN` names are the source for the names above.
- BBC-mods by fxceless, GPL-3.0-or-later:
  <https://github.com/fxceless/bbc-mods>. Its checked RVAs, entry bytes,
  `CBaseModelInfo` layout and `CObject` method are the source for the geometry
  work above.

Bolt-On is GPL-3.0-or-later.
