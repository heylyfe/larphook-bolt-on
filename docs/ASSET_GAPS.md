# Asset gaps: what works on stock LarpCity with BBC-mods

Checked on 15 December 2026. No game was started and no game file was changed.

**Short status:** BBC-mods loads `BoltOn.dll` as a drop-in plugin on stock
LarpCity v1.2.2 through v1.3.x. The plugin registers a "Bolt-On" tab in the
pause-menu Mod Settings screen with seventeen switches: Open attachment editor,
Run self-check, Stop self-check, Dump model boxes, Stop model box dump, and
four editor fallback switches (next slot, next part, stage, remove) (momentary)
plus eight state switches saved in `mods.ini` (including one per attachment set
and the spawned-object fault switch). The in-game editor opens from that tab,
shows the held gun large in side view from the real gun box, fits parts with
the runtime's own model binding and writes `config.toml` on each stage or
remove. It is keyboard-first and falls back to the Mod Settings controls when
the window fails. It reads the plain keybind file, plans
loadouts with the same 62 items, 10 slots, fit rules and conflicts as the
editor, loads one base shot and one base reload and builds the attachment
variants with Rust filters, checks game function bytes and places the verified
detours with branch relocation and other threads frozen. In game it resolves
every add-on part to the game model keys in `config-attachment-models.toml`
and fits those game model boxes flush to the real gun box read from the last
`LookupModelByKey` result. The 47 Sketchfab GLBs and six paint code shapes in
`assets/models/<id>.glb` are offline-only assets for the viewer, icons and
`docs/MODEL-AUDIT.md`; they are not spawned or drawn in game. Code shapes are
only the fallback for a missing or invalid game model recipe. The
weapon hook places and reads the equipped id; the `CWeaponInfo` slot/stat
offsets are still unverified, so those writes stay off with a plain log line.
The `EntityRef16 -> CEntity*` inverse is derived at runtime from the verified
`EntityToRef16` code with iced-x86, checked before every read, and logs
`handle: pool <addr> stride <n> mask <n>` then
`attach: matrix <ok|odd>` with the values read; a failed check logs
`handle: path off` once. Startup also logs the equipped gun model key and real
attachment model keys containing suppressor, muzzle or scope. The fake-host
path proves the spawn/follow/free pipeline. The HTML loadout editor still
works on its own without the game.

## What works today

- **BBC-mods loads the plugin.** BBC-mods installs `bin\xinput1_4.dll` and
  `bin\bbc_mods.dll`, keeps `bin\larp.exe` unchanged and scans
  `<Larp>\mods\*.dll` and `<Larp>\bin\mods\*.dll` for plugins exporting
  `bbc_mod_init(base, tls_index)`. Bolt-On installs to
  `<Larp>\bin\mods\BoltOn.dll`.
- **Mod Settings.** Through `bbc_sdk_register_switch`, Bolt-On registers one
  `Bolt-On` tab with Open attachment editor, Run self-check, Stop self-check,
  Dump model boxes, Stop model box dump and four editor fallback switches
  (next slot, next part, stage part, remove part) (momentary), Attachments,
  Spawn attachment objects, Shot and reload sounds, Keybinds, and four mutually
  exclusive attachment-set switches (Config file, Stock, Quiet rifle,
  Long-range rifle). BBC-mods saves the eight state switches in `mods.ini` and
  applies changes live, so the active set survives a restart.
- **Attachment editor.** Turn on **Open attachment editor** in the `Bolt-On`
  tab (or press F1) to open a topmost dark panel owned by the plugin. It clamps
  to the screen, stays usable at 1280×720, handles resize and focus changes, and
  draws the held gun large in side view from the real box from `LookupModelByKey`.
  The slot list is down the left and the part list for the chosen slot is beside
  it. Keys: Up/Down slot, Left/Right part, Enter stage, Backspace remove, Esc
  close. Fitted parts use the same fitted stock-model boxes as the offline page;
  a missing part box is a marker in the slot place with a plain note. Each stage
  or remove updates the stats and price and writes `config.toml` at once. If the
  window fails, one error line is logged and the four Mod Settings fallback
  switches choose the same slots and parts. `docs\preview\editor-window-1280x720.png`
  is the offscreen test screenshot of the expected layout.
- **Loadout planner and fit rules.** `config.toml` and the Stock, Quiet rifle
  and Long-range rifle sets use the same catalogue and numbers as legacy
  `main.lua`, the native plugin and the browser editor. Every compatible gun family accepts the same parts
  per slot in the tests.
- **Keybinds.** `mods\BoltOn\settings.ini` `[keys]` is the main keybind list.
  The shipped file lists only the core keys: F1 (open editor and log plan), F3
  (reread), fixed F8 (`mod_toggle`), F9 (quick-test part cycle without the
  editor) and F10 (stats readout to the log), plus the core editor keys
  (arrows, stage Enter, remove Backspace, compare C, save S, escape Esc).
  Optional keys F2 (toggle), F5 (self-check start/stop), F7 (model box dump),
  reticle R, photo P, card L, background B and zoom +/- keep their built-in
  defaults and can be added under `[keys]` by name. `stand_in_model` is also
  accepted in `[keys]` (or the fallback file). `bolt-on-keys.ini` is only a
  fallback for actions missing from `[keys]`. Win32 `GetAsyncKeyState` reads
  the keys.
- **Checked detours, in order.** `WeaponStatWriter` on `SetCurrentPedWeapon`,
  `WeaponSpecLookup` on `FindWeaponSpec`, `ShotEvent` on `InitWpnRef` and
  `GunModelSwap` on `LookupModelByKey` are checked, decoded to a clean
  instruction boundary, branch-relocated with iced-x86 and patched while other
  threads are frozen. Each placed hook logs one plain line; a scan failure
  logs its plain reason and leaves the game running.
- **Part fit from the gun's real box.** Every non-stock part resolves to one
  of the 76 real game model names from `config-attachment-models.toml`:
  33 single-model rows and 20 composite recipes (55 models) for barrel, stock,
  bipod, laser, drum, belt and charm, for 88 recipe models in total across 61
  distinct game models. Each
  recipe is fitted flush as one part to the real gun model box and gun box
  from the last `LookupModelByKey` result: combined model box, uniform scale
  with a per-slot clamp, slot rotation, and the mount face kept flush. The
  reviewed catalogue and every recipe model row are in `docs/PART-MODELS.md`.
  The in-game editor draws every recipe model with the same local offsets and
  fitted bounds. The 54 add-on models (48 Sketchfab GLBs and six paint code shapes) stay for
  the offline browser viewer, icons and `docs/MODEL-AUDIT.md`; they are not
  spawned or drawn in game. On the real host there are no verified `attach:<slot>`
  nodes, so every part uses the box edge and logs it. An empty model-table row
  returns to the code shape. `docs/ASSET-CREDITS.md` lists authors and
  licences, including the CC-BY-SA `underbarrel.angled` model. An optional old
  gun GLB can still supply nodes; the old rifle GLBs are an override and are
  not installed or packed.
- **Shot and reload WAVs.** A gun with no fitted sound-changing part plays no
  mod sound. With a fitted muzzle, barrel or magazine part that has a sound
  recipe, the plugin matches the held gun at runtime from `GetCurWpnEnt` (display name/`[gun_ids]`,
  exact weapon hash or unique model key; `gun = "<id>"` overrides) and picks
  the recorded variant clip under `assets\attachment_sounds\` (all 58 guns
  that support a sound-changing slot have every required variant; clips are
  mono 16-bit PCM at content-optimized 22.05/32/44.1 kHz rates, with the 79 MB
  pack limit leaving about 15 MB headroom), or falls back to the recipe WAVs built from the two base
  files with the Rust filter table when the gun or clip cannot be matched.
  Shared model keys are never guessed. Startup logs the clip summary and scans
  clip names only; fitted-part clips are preloaded when attached and held in
  an 8 MiB LRU cache with eviction log lines (`sound cache: evicted ...`).
  `SideArmSounds` and `PistolReloads` override recipe fallbacks when present.
  Playback uses Windows `winmm` `PlaySoundW`. Shot uses the placed `InitWpnRef`
  hook; reload uses the left-mouse-independent `R` key edge fallback because no
  verified reload function exists yet.
- **The HTML editor works from disk.** `tools/bolt-on-gui/bolt-on-3d.html`
  and `tools/bolt-on-gui/bolt-on-editor.html` open from `file://` and export
  `config.toml` for `Larp\mods\BoltOn\config.toml`.

## What is missing (not yet)

1. **Attachment slot and weapon stat offsets.** BBC-mods verifies some
   `CWeaponInfo` fields (flags and Weapon Wheel tags) but not the ten
   attachment slots or the twelve stat fields. Bolt-On does not guess offsets;
   it logs `weapon read has no valid slots or stats; weapon write skipped` and
   leaves the game untouched.
2. **Live nodes and runtime instruction shape.** The spawn/follow/free calls
   are verified in BBC-mods and the `EntityRef16` inverse is derived from the
   game's `EntityToRef16` code at runtime with checked reads. The real build's
   exact instruction stream was not checked here; if the decoder cannot find a
   safe pool layout it logs `handle: path off` once and keeps running. There
   are still no verified `attach:<slot>` bone tags, so fitted parts use the gun
   box edge fallback. Spawned `CObject`s use the numeric game model key from
   `config-attachment-models.toml` (or `stand_in_model`), because no verified
   BBC-mods call injects an arbitrary GLB mesh. The editor preview and fit use
   that same game model box, so the preview matches the spawned stock shape.
   An old gun GLB can still be supplied as an optional override.
   `docs/NATIVE-GAPS.md` lists the exact gaps.
3. **Reload event hook.** No verified reload function exists in the BBC-mods
   1.0.2.1 table. `ReloadEvent` logs its scan reason and reload sound keeps
   the `R` key edge fallback.
4. **Real in-game test.** No game was booted in this repository. Live Mod
   Settings, live detour placement and thread freezing, keybinds, audio output
   and the input-edge fallback are untested in the real game.
5. **Cosmetic parts have no stat effect.** `charm.brass-olive`,
   `charm.spent-case`, `paint.olive` and `paint.worn` change no stat; they now
   bind a closest game geometry key and are spawned/fitted like other parts.

## Legacy LarpHook package

The old Lua package (`main.lua` and `mod.toml`) and its LarpHook tests remain
in the repo for the old `.larpmod` installer and catalogue checks. Both files
say at the top that they are the legacy LarpHook package and are not used by
the BBC-mods install. LarpHook has no verified weapon read/write path, so
`BoltOn.apply` returns `UNSUPPORTED` there. The primary package is the native
BBC-mods plugin described above and in `docs/BBC-MODS.md`.
