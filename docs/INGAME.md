# Bolt-On on stock LarpCity with BBC-mods

Checked on 15 December 2026. No game was started and no game file was
changed. The test suite uses a fake game image and a fake host only.

## What the player gets

Install BBC-mods into the LarpCity folder first (`bin\xinput1_4.dll` and
`bin\bbc_mods.dll`), then install Bolt-On with
`tools\install-mod.ps1 -Root "C:\Larp"`. The plugin DLL lands in
`bin\mods\BoltOn.dll` and its data files land in `mods\BoltOn\`.
`docs\BBC-MODS.md` has every path.

On stock LarpCity v1.2.2 through v1.3.x with BBC-mods:

- **Loads as a BBC-mods plugin.** `BoltOn.dll` exports `bbc_mod_init` and is
  loaded by BBC-mods right before the title starts. If `bbc_mods.dll` is
  missing, it writes one line to `logs\bolt-on.log` and stays idle.
- **Mod Settings tab.** Pause menu > Mod Settings has a `Bolt-On` tab with
  nine switches: Open attachment editor, Attachments, Spawn attachment objects,
  Shot and reload sounds, Keybinds, and one switch per attachment set (Config
  file, Stock, Quiet rifle, Long-range rifle). The set switches are mutually
  exclusive; the eight state switches are saved in `mods.ini`, so the active
  set survives a restart. Changes apply at once. **Spawn attachment objects**
  is the one switch that turns the object path off and frees its objects if it
  faults.
- **Attachment editor in game.** Pause menu > Mod Settings > **Bolt-On**, then
  turn on **Open attachment editor** (or press **F1** with keybinds on). A dark
  panel opens over the game with the held gun large in the centre in side
  view, four slot cards on the left and five on the right: Muzzle, Barrel,
  Optic, Underbarrel, Magazine, Stock, Ammo, Charm and Paint. Click a slot,
  then click a part in the bottom picker; the part appears on the gun at its
  slot point and the stat line and price update at once. The choice is written
  back to `mods\BoltOn\config.toml` and the config set is made active, so it
  survives a restart. The editor uses the same
  `config-attachment-models.toml` / auto-match binding and the same flush fit
  code as the runtime; a part with no game model shows its code shape name.
  The game renderer is not reachable from Mod Settings, so the gun side view
  is drawn from the real gun model box from `LookupModelByKey` (the header and
  log say so; a missing model box says so instead of inventing one), and
  fitted parts are drawn in their real fitted bounds. Close the panel with
  **Esc** or the **Close** button. The panel is a topmost Windows GDI window
  owned by the plugin; if an exclusive-fullscreen mode hides it, use the
  game's borderless/windowed mode and open it again.
- **Loadout planning and fit rules.** The plugin reads `config.toml` (or the
  selected set), checks the same 9 slots, 60 parts, conflicts and gun families
  as the HTML editor, and writes the plan to the log. Every gun family accepts
  the same parts in each slot that the editor allows.
- **Keybinds from a plain file.** `mods\BoltOn\bolt-on-keys.ini` defaults to
  F1 (open the attachment editor and log the current plan and keys), F2
  (toggle attachments on/off) and F3 (reread the config, keybind file,
  attachment model table and sounds).
  `stand_in_model` is one optional 64-bit fallback model key for parts with no
  game model; leave it empty to use the gun's own model key. The part-to-game
  model table is `mods\BoltOn\config-attachment-models.toml`: edit one line and
  press F3, no rebuild. `docs/ATTACHMENTS.md` has the full table. The defaults
  do not clash with the game's controls or BBC-mods First Person (F4) and
  Custom Radio (F6).
- **Checked hooks, in order.** At startup the plugin checks the bytes for the
  weapon-stat writer, weapon spec lookup, shot event and model lookup hooks.
  It decodes complete instructions from each call site, relocates short and
  near branches, and freezes other threads while writing each patch. Each
  placed hook logs one plain line; a byte mismatch or scan failure logs why in
  plain words and leaves the game running.
- **Part fit uses the game's own models.** Each fitted part takes its game
  model from `config-attachment-models.toml` (or closest name match by slot and
  part name when the row is missing/`auto`). It is placed at the slot bone,
  scaled from the model's own box and the real gun box read from the last
  `LookupModelByKey` result, and rotated with the slot bone, so it meets the gun
  with no gap or float. With no `attach:<slot>` node it uses the box edge and
  logs the fallback. An optional GLB can still supply nodes; the old GLBs are
  an override only.
- **Startup model coverage is logged part by part.** Every non-stock part in
  the 60-part list is resolved once at startup and again after an F3 reload.
  A part with a real model logs
  `part model: <slot> <item> -> <model> 0x<key>`; a part with no game model
  logs `part <name>: no game model (code shape <kind>)` once. The summary is
  `attachment coverage: 28 of 53 parts have a game model; 25 use code shape
  fallback`. The model table is `auto` for the 25 parts with no shared mesh
  found, so a real matching model will bind if the game exposes one.
  - **Real game model (28 parts):** all 6 muzzle parts including `muzzle.choke`
    (`w_at_sg_choke_01`); all 9 optic parts; `underbarrel.angled`,
    `underbarrel.vertical` and `underbarrel.flashlight`; all 5 magazine parts;
    and all 5 ammo parts (`ammo.ap`/`ammo.tracer` use `w_ammo_556mm_01`,
    `ammo.hollow`/`ammo.subsonic` use `w_ammo_762mm_01`, `ammo.rubber` uses
    `w_ammo_12g_01`). Choke and flashlight were already covered; no other
    uncovered slot has a shared game model.
  - **Still code-drawn fallback (25 parts):** all 5 barrel parts, all 5 stock
    parts, `underbarrel.bipod`, `underbarrel.laser`, `underbarrel.sling`,
    all 6 charm parts and all 6 paint parts. Searching the game catalog by
    name pattern for `barrel`, `stock`, `mag`, `ammo`, `paint`/`skin`, `bipod`,
    `laser`, `charm` and `sling` found no shared attachment mesh for these
    patterns, so they keep their last-resort shape and are named in the log
    instead of being bound to an invented key.
- **Spawned part objects.** One `CObject` is created per fitted part with the
  checked BBC-mods `CObj*` calls using the part's game model key. Only an
  unmatched fallback part uses the gun's own `LookupModelByKey` key or
  `stand_in_model` in `bolt-on-keys.ini`. Each object is moved with
  `SetEntityMatrixFast` and freed with `QueueDestroyObject` when the part
  changes, the path is switched off or the gun is unequipped. The 16-byte
  `EntityRef16` is resolved by an inverse of `EntityToRef16` derived at runtime
  by disassembling its verified bytes with iced-x86. Logs are `handle: pool
  <addr> stride <n> mask <n>` once, `attach: matrix <ok|odd>` with the matrix
  numbers read, `attach: spawned <part> model <key> (<model name>)` and
  `attach: missing <call>`. A failed handle check logs `handle: path off` once
  and keeps the game running. Startup logs the equipped gun model key, then
  `attachment models: <kept> of <all> named game models`, one `model key:
  <name> 0x<key>` line per kept attachment model, and the per-part model or
  no-model lines above.
- **Shot and reload WAVs.** A gun with no fitted sound-changing part keeps
  the game's own shot and reload sound; the mod plays nothing. When a fitted
  muzzle, barrel, ammo or magazine part changes the sound, the plugin matches
  the held gun from `GetCurWpnEnt` (game name via `[gun_ids]`, exact weapon
  hash, or unique model key; a `gun = "<id>"` line still overrides) and uses
  the recorded variant clip under `assets\attachment_sounds\`. Each gun change
  logs `sound clip: matched <game name> -> <gun id>` once, or
  `sound clip: no gun match for "<game name>", using recipes`; shared models
  are not guessed. If the gun or part has no clip, it falls back to the recipe
  WAVs in `assets\sounds\generated\`, built from `assets\sounds\base\`. Startup
  logs a summary (48 guns with a clip, 11 without and using recipes, and how
  many had no match) and scans clip names only; WAV bytes load lazily and
  cache on first play in `audio.rs`. Playback uses Windows `winmm`
  (`PlaySoundW`). `SideArmSounds` / `PistolReloads` folders still override
  recipe fallbacks when present. Shot uses the placed `InitWpnRef` hook when
  present; reload uses the safe `R` key edge fallback because no verified
  reload function exists yet.
- **Plain logging.** Every step logs to `logs\bbc-mods.log` and
  `logs\bolt-on.log`.
- **The HTML editor is separate.** `tools\bolt-on-gui\bolt-on-3d.html` and
  `tools\bolt-on-gui\bolt-on-editor.html` still open straight from disk and
  need no game. Export `config.toml` from that editor into
  `mods\BoltOn\config.toml`. The in-game editor above writes `config.toml`
  itself and needs no browser.

## What still waits on game offsets

The hooks place, read the equipped weapon id and raise the shot event. Two
pieces still have no verified game data, and Bolt-On does not guess:

- **Attachment slots and weapon stats in memory.** The editor, planner, set
  switches and fake-host read/write/restore path work, and the weapon hook
  places and logs the equipped weapon. But `CWeaponInfo` has no verified
  offsets for the nine attachment slots or the twelve stat fields, so the
  plugin logs `weapon read has no valid slots or stats; weapon write skipped`
  and changes no weapon memory on stock.
- **Live gun entity inverse.** `GetCurWpnEnt` returns a 16-byte `EntityRef16`,
  not a `CEntity*`. The host disassembles the verified `EntityToRef16` code at
  runtime and derives the pool base, stride and index mask, then resolves the
  handle with checked reads. Fake-host and synthetic-code tests prove the
  round-trip, bad-handle refusal, null/odd-pointer path off, once-only logs,
  matrix conversion, following a moving gun, freeing on unequip/part change,
  `stand_in_model`, the switch and missing-call behaviour. The real build's
  exact instruction stream was not available here; if it does not match the
  decoder, the log shows `handle: path off` and the game keeps running.
  `docs/NATIVE-GAPS.md` lists the exact RhaiHook names and BBC-mods functions.

`docs\BBC-MODS.md` lists the exact functions, offsets, byte checks and node
contract.

## What is untested

- No game was booted in this repository, and no game files were read. The
  model names and hashes come from the GTA VI `data.rpf` attachment catalog;
  live `LookupModelByKey` acceptance of the newly added ammo names was not
  checked in game.
- Real in-game behavior of the plugin inside LarpCity is untested: Mod
  Settings registration through a live `bbc_mods.dll`, live detour placement
  and thread freezing in the real process, the Win32 `GetAsyncKeyState`
  keybinds, the `PlaySoundW` audio output and whether the input-edge fallback
  lines up with real shots and reloads.
- The build 1.0.2.1 function patterns are copied from BBC-mods' source table
  and tested against a fake image. They were not checked against a real game
  image here.
- The legacy LarpHook package remains in the repo and its own tests, but the
  new plugin does not use LarpHook.

## Editor and package

The HTML loadout editor works on its own and still builds the same pages
(`tools\bolt-on-gui\build.js`, `build-3d.js`). The `.larpmod` builders now leave
the old `assets/models/guns/` bank out of the package; it is an optional local
override. The Lua `BoltOn.apply` still returns `UNSUPPORTED`; the native plugin
is the separate BBC-mods path.
