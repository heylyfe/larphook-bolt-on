# Stream override: how our mesh replaces a stock attachment model

Checked on 16 December 2026 from public source only. No game was started and
no game file was read, changed or moved. Claims are marked **[proven]** or
**[likely]**.

This is option 1 from `docs/CUSTOM-MESH-OPTIONS.md`, now built into
Bolt-On's own plugin. It does not touch BBC-mods, `xinput1_4.dll` or any game
file. It is off by default.

## What VISE does (source reading)

Source: `letilav0/VISE` (MIT), `plugins/vise-vfs/src/stream_hook.cpp`,
`stream_index.hpp`, `docs/vfs-modding-guide.md` and
`docs/re-deep/rage9-fidevice-vfs-1.0.2.1.md`. The VISE plugin is MIT; the
RVAs below are for stock build 1.0.2.1 (`game_scarlett_master.exe`), the same
build BBC-mods and Bolt-On already target.

### The two engine pieces

| Item | RVA / offset | What it does | Status |
| --- | --- | --- | --- |
| `strPackfileManager::RegisterStreamingFile` | `+0x0258_E220` | `uint32_t* (uint32_t* outStrIndex, uint32_t handle)`. Called when a packfile asset is registered. Exact 16-byte prologue `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 48` (no RIP-relative byte). | **[proven, VISE source]** |
| `RawStreamer::sm_Instance` | `+0x07BC_7FC0` | Global pointer to the `RawStreamer` singleton (collection 0). Its vtable is checked against `base + 0x0631_CDD0`. | **[proven, VISE source]** |
| `fiCollection::GetCollection` | `+0x04EF_C9F0` | `void* (void* registry, uint32_t handle)`. Registry global at `+0x098D_4B30`. Resolves the collection for a packfile handle. | **[proven, VISE source]** |
| `RawStreamer`/`fiCollection` vtable `+0x2A8` | `GetEntryIndex(this, const char* path) -> uint16_t` | Registers a loose local UTF-8 disk path and returns an entry index; `0xFFFF` on failure. | **[proven, VISE source]** |
| vtable `+0x2B0` / `+0x2B8` | `GetHash32` / `GetHash64` | JOAAT32 and MurmurHash3-64 of the lowercase filename stem. | **[proven, VISE source]** |
| vtable `+0x2C0` | `GetFileTypeId` | Streaming file type id `0..254`; `0xFF` means unknown extension. | **[proven, VISE source]** |
| vtable `+0x308` | `IsResource` | Non-zero when the file starts with `RSC8`. Not needed for the stock-only path here. | **[proven, VISE source]** |

### How a stock asset is replaced

1. VISE scans its stream folder and keeps each file's local UTF-8 path,
   lowercase stem and extension. It ignores symlinks, `..`, control
   characters, paths over 250 bytes, and `.txt`/`.md`/`.ini`/`README` files.
   **[proven, `stream_index.hpp`]**
2. At the first packfile registration it calls `GetEntryIndex` for each file,
   then reads `(file type id, hash32, hash64)` from `RawStreamer` and stores
   them. **[proven, `bind_pending_entries_live`]**
3. In the `RegisterStreamingFile` detour: for a packfile handle
   (`handle >> 16 != 0`) it asks `fiCollection::GetCollection` for the
   asset's `(type id, hash32, hash64)`; on a match with one of its files it
   calls the original with the `RawStreamer` entry index (collection 0)
   instead of the packfile handle. Other handles pass through unchanged.
   **[proven, `register_streaming_file_detour`]**
4. VISE also has a later "late replacement" pass through the streaming
   modules (`GetStreamingModuleByTypeId` `+0x055A_EC90`, `MakeStrIndex`
   `+0x04D9_EDB0`, `IsLoaded` `+0x04E5_1F40`, `SetObjectHandle`
   `+0x0556_1790`, `SetResourceFlag` `+0x055A_EC40`) for files the mount
   interception missed, and for brand-new add-on names. Bolt-On does not use
   this pass. **[proven, VISE source; our narrower choice]**
5. Hazard from VISE source: calling `RegisterStreamingFile` for an asset that
   is already loaded trips an `int3` at `0x0258_E3B2`. The stock-only
   detour here only swaps the handle passed to the original at mount time,
   so it never calls `RegisterStreamingFile` itself and never mutates a
   loaded slot. **[proven for VISE's finding; likely for our narrower path]**

### What VISE expects on disk

- Folder: `mods/stream/` next to the runner; name and extension matter.
- Replacement: `<stock asset name>.<ext>` (for a drawable, `<name>.zdr`).
  The lowercase stem is hashed by `RawStreamer` itself, so the name must be
  the exact stock model name.
- The `.zdr` is a loose RAGE9 resource: the 16-byte `RSC8` header followed
  by the system and graphics parts. VISE's `scripts/stream-prop/` writes it
  from OpenRAGE's decoded `.#dr` donor plus a new mesh.
  **[proven, VISE `drawable_write.py`]**
- VISE replaces the stock asset before it loads. If an asset is already
  loaded it skips the change rather than mutating a live slot. **[proven]**
- VISE live verification lists LarpCity as verified for the runtime VFS and
  stream layer on 1.0.2.1. **[proven, VISE docs; not re-run here]**

## What Bolt-On now does

Implemented in `native/bolt-on-mod/src/stream.rs`, installed from
`bbc_mod_init`:

- Reads `[stream_overrides]` from `<Larp>\mods\BoltOn\config.toml`
  (`enabled`, `models`). Off by default.
- Scans `<Larp>\mods\BoltOn\stream\`. Only `<model name>.zdr` files whose
  stem is a known stock model name in the catalogue and whose name is listed
  in `models` are active. Empty, oversized, unknown, unlisted and non-`.zdr`
  files are logged and left out.
- Maps each active file to the stock 64-bit model key of that name, the same
  key Bolt-On already spawns (`model_key64(name)`).
- With `enabled = false`, or with no active file, nothing is hooked. With a
  file ready, it checks the exact 16-byte prologue at `+0x0258_E220`, makes
  the iced-x86 detour plan with Bolt-On's own planner, and places the detour
  through Bolt-On's existing thread-safe patch. No hook is placed in
  BBC-mods or in `xinput1_4.dll`.
- If the prologue differs or the patch fails, one clear line is logged and
  only the stream override is disabled. The rest of Bolt-On keeps running.
- At the first packfile registration the detour checks the `RawStreamer`
  singleton (`vtable == base + 0x0631_CDD0`), binds each active file through
  `GetEntryIndex`, reads its `(type id, hash32, hash64)` and swaps matching
  packfile handles to the `RawStreamer` handle. If the singleton is not
  ready it retries on later calls and gives up after 200 attempts with one
  log line.
- The F5 self-check adds one line per fitted part model:
  `stream override: installed=<yes|no> file=<present|absent> will_use=<our mesh|stock model>`.

**Not done here:** the detour code is written from the VISE source but has
not run in the game. Whether the LarpCity 1.3.1 executable bytes and
`RawStreamer` state match the VISE 1.0.2.1 checks is **[likely]** until
Nate's game confirms the log lines.

## How to use it

1. Put one cooked `.zdr` per stock model in
   `<Larp>\mods\BoltOn\stream\`, named after the stock model (for example
   `w_at_pi_suppressor_01.zdr`).
2. In `<Larp>\mods\BoltOn\config.toml`:

   ```toml
   [stream_overrides]
   enabled = true
   models = ["w_at_pi_suppressor_01"]
   ```

3. Restart the game. Check `logs\bolt-on.log` for
   `stream override: ...` lines:
   - `hook placed at +0x258E220; N replacement(s) enabled` means the patch is
     in.
   - `bound N replacement file(s) to RawStreamer` means the game accepted
     our file.
   - `game bytes do not match ...` or `hook not placed` means only the
     override is off.
4. Run the F5 self-check. Each fitted part says whether the override is
   installed, the file is present, and whether the game will use our mesh or
   the stock model.

## Limits

- One model per part, one file per stock model name.
- A replaced stock model changes every object that uses that stock model,
  on every gun, not only Bolt-On parts. State this in the module readme.
- The file must be a cooked RAGE9 `.zdr` built on a stock donor drawable;
  the free Sketchfab GLBs are not `.zdr` files. Build new geometry with
  VISE's `stream-prop.py --replace` or OpenRAGE on the user's own donor.
- The donor's shaders, textures, bounds and LOD distances are kept. Expect
  the donor's look unless the builder changes materials or textures.
- Already loaded assets are not replaced. Restart the game after changing
  files or the config.
- No `.rpf` or other game file is written, renamed or deleted.

## Credits

- VISE by letilav0, MIT licence: <https://github.com/letilav0/VISE>. The
  hook RVAs, vtable offsets and mount-intercept design come from
  `plugins/vise-vfs/src/stream_hook.cpp` and `stream_index.hpp`.
- Bolt-On: GPL-3.0-or-later.
