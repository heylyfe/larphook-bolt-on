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
  seven switches: Attachments, Shot and reload sounds, Keybinds, and one switch
  per attachment set (Config file, Stock, Quiet rifle, Long-range rifle). The
  set switches are mutually exclusive; all seven are saved in `mods.ini`, so
  the active set survives a restart. Changes apply at once.
- **Loadout planning and fit rules.** The plugin reads `config.toml` (or the
  selected set), checks the same 9 slots, 59 parts, conflicts and gun families
  as the HTML editor, and writes the plan to the log. Every gun family accepts
  the same parts in each slot that the editor allows.
- **Keybinds from a plain file.** `mods\BoltOn\bolt-on-keys.ini` defaults to
  F1 (log the current plan and keys), F2 (toggle attachments on/off) and F3
  (reread the config, keybind file and sounds). The defaults do not clash with
  the game's controls or BBC-mods First Person (F4) and Custom Radio (F6).
- **Checked hooks, in order.** At startup the plugin checks the bytes for the
  weapon-stat writer, weapon spec lookup, shot event and model lookup hooks.
  It decodes complete instructions from each call site, relocates short and
  near branches, and freezes other threads while writing each patch. Each
  placed hook logs one plain line; a byte mismatch or scan failure logs why in
  plain words and leaves the game running.
- **Part fit from the gun's real box.** Each fitted part is a small code shape
  (tube, box, ring, stick or block) sized from the real gun box read from the
  last `LookupModelByKey` result. On the real host there are no verified
  `attach:<slot>` nodes, so every part uses the box edge and logs the fallback.
  An optional GLB can still supply nodes. The old GLBs are an override only.
- **Shot and reload WAVs.** The plugin loads one base shot and one base reload,
  builds each attachment variant with the Rust filter table, and plays through
  Windows audio (`winmm`). `SideArmSounds` / `PistolReloads` folders override
  when present. Shot uses the placed `InitWpnRef` hook when present; reload
  uses the safe `R` key edge fallback because no verified reload function
  exists yet.
- **Plain logging.** Every step logs to `logs\bbc-mods.log` and
  `logs\bolt-on.log`.
- **The HTML editor is separate.** `tools\bolt-on-gui\bolt-on-3d.html` and
  `tools\bolt-on-gui\bolt-on-editor.html` still open straight from disk and
  need no game. Export `config.toml` from the editor into
  `mods\BoltOn\config.toml`.

## What still waits on game offsets

The hooks place, read the equipped weapon id and raise the shot event. Two
pieces still have no verified game data, and Bolt-On does not guess:

- **Attachment slots and weapon stats in memory.** The editor, planner, set
  switches and fake-host read/write/restore path work, and the weapon hook
  places and logs the equipped weapon. But `CWeaponInfo` has no verified
  offsets for the nine attachment slots or the twelve stat fields, so the
  plugin logs `weapon read has no valid slots or stats; weapon write skipped`
  and changes no weapon memory on stock.
- **Shape rendering.** The model lookup hook places and the plugin reads the
  real gun box, but the game has no verified native draw/attach call for the
  fitted shapes. The host logs `native missing: ATTACH_ENTITY_TO_ENTITY` once
  and keeps running. An old GLB can still be supplied as an optional override.
  `docs/NATIVE-GAPS.md` lists the exact RhaiHook names and BBC-mods functions.

`docs\BBC-MODS.md` lists the exact functions, offsets, byte checks and node
contract.

## What is untested

- No game was booted in this repository, and no game files were read.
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
