# Asset gaps: what works on stock LarpCity with BBC-mods

Checked on 15 December 2026. No game was started and no game file was changed.

**Short status:** BBC-mods loads `BoltOn.dll` as a drop-in plugin on stock
LarpCity v1.2.2 through v1.3.x. The plugin registers a "Bolt-On" tab in the
pause-menu Mod Settings screen, reads the plain keybind file, plans loadouts
with the same 59 parts, 9 slots, fit rules and conflicts as the editor, loads
the twelve shot WAVs and any `SideArmSounds` / `PistolReloads` files, and
checks game function bytes before any hook. Attachment slot/stat writes and
GLB model swaps stay off with a plain log line until the game functions listed
in `docs/BBC-MODS.md` are verified. The HTML loadout editor still works on its
own without the game.

## What works today

- **BBC-mods loads the plugin.** BBC-mods installs `bin\xinput1_4.dll` and
  `bin\bbc_mods.dll`, keeps `bin\larp.exe` unchanged and scans
  `<Larp>\mods\*.dll` and `<Larp>\bin\mods\*.dll` for plugins exporting
  `bbc_mod_init(base, tls_index)`. Bolt-On installs to
  `<Larp>\bin\mods\BoltOn.dll`.
- **Mod Settings.** Through `bbc_sdk_register_switch` and
  `bbc_sdk_register_choice`, Bolt-On registers one `Bolt-On` tab with
  Attachments, Shot and reload sounds, Keybinds and Attachment set. BBC-mods
  saves the three switches in `mods.ini` and applies changes live; the set
  choice is live for the session.
- **Loadout planner and fit rules.** `config.toml` and the Stock, Quiet rifle
  and Long-range rifle sets use the same catalogue and numbers as `main.lua`
  and the browser editor. Every compatible gun family accepts the same parts
  per slot in the tests.
- **Keybinds.** `mods\BoltOn\bolt-on-keys.ini` defaults to F1 (log plan),
  F2 (toggle) and F3 (reload). Win32 `GetAsyncKeyState` reads the keys.
- **Shot and reload WAVs.** The plugin validates 16-bit PCM WAV headers,
  selects the shot case from the fitted muzzle and barrel, prefers
  `SideArmSounds` and `PistolReloads` when present, and plays with Windows
  `winmm` `PlaySoundW`. On stock, the trigger is a left-mouse / R key edge
  fallback until a verified game event hook exists.
- **Pattern checks.** The seven game functions verified in BBC-mods' build
  1.0.2.1 table are checked against the mapped image before use. A mismatch
  logs `Bolt-On: game bytes do not match ...; no patch placed, game runs
  unchanged` and changes nothing.
- **The HTML editor works from disk.** `tools/bolt-on-gui/bolt-on-3d.html`
  and `tools/bolt-on-gui/bolt-on-editor.html` open from `file://` and export
  `config.toml` for `Larp\mods\BoltOn\config.toml`.

## What is missing (not yet)

1. **Attachment slot and weapon stat offsets.** BBC-mods verifies some
   `CWeaponInfo` fields (flags and Weapon Wheel tags) but not the nine
   attachment slots or the twelve stat fields. Bolt-On does not guess offsets;
   it logs that `WeaponSlotRead`, `WeaponSlotWrite` and `WeaponStatWrite` are
   unverified and leaves the game untouched.
2. **GLB gun model swap hook.** BBC-mods' model helpers stream the game's own
   model keys, not external `.glb` files. Bolt-On checks the three models and
   selects one by gun family, but leaves `GunModelSwap` off and logs why.
3. **Game shot/reload event hooks.** The WAV playback currently uses the
   Windows input-edge fallback; a true shot/reload event needs a verified game
   function.
4. **Real in-game test.** No game was booted in this repository. Live Mod
   Settings, keybinds, audio output and the input-edge fallback are untested in
   the real game.
5. **Cosmetic parts have no effect.** `charm.brass-olive`, `charm.spent-case`,
   `paint.olive` and `paint.worn` change no stat, and no model hook draws them.

## Legacy LarpHook package

The old Lua package and its LarpHook tests remain in the repo. LarpHook has
no verified weapon read/write path, so `BoltOn.apply` returns `UNSUPPORTED`
there. The native BBC-mods plugin is the separate path described above and in
`docs/BBC-MODS.md`.
