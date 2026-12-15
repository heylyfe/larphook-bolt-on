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
  three switches and one choice: Attachments, Shot and reload sounds, Keybinds,
  and Attachment set (Config file / Stock / Quiet rifle / Long-range rifle).
  BBC-mods saves the switches in `mods.ini`; the set choice starts on Config
  file each launch. Changes apply at once.
- **Loadout planning and fit rules.** The plugin reads `config.toml` (or the
  selected starter set), checks the same 9 slots, 59 parts, conflicts and gun
  families as the HTML editor, and writes the plan to the log. Every gun
  family accepts the same parts in each slot that the editor allows.
- **Keybinds from a plain file.** `mods\BoltOn\bolt-on-keys.ini` defaults to
  F1 (log the current plan and keys), F2 (toggle attachments on/off) and F3
  (reread the config, keybind file and sounds). The defaults do not clash with
  the game's controls or BBC-mods First Person (F4) and Custom Radio (F6).
- **Shot and reload WAVs.** The plugin loads and checks the twelve layered
  shot WAVs and any `SideArmSounds` / `PistolReloads` folders, then plays a
  matching file through Windows audio (`winmm`). It picks the shot case from
  the fitted muzzle and barrel. The trigger is the Windows left-mouse / R key
  edge fallback until a verified game shot/reload hook exists.
- **Plain logging.** Every step logs to `logs\bbc-mods.log` and
  `logs\bolt-on.log`. A missing or mismatched game function logs one line and
  places no patch.
- **The HTML editor is separate.** `tools\bolt-on-gui\bolt-on-3d.html` and
  `tools\bolt-on-gui\bolt-on-editor.html` still open straight from disk and
  need no game. Export `config.toml` from the editor into
  `mods\BoltOn\config.toml`.

## What stays off on stock LarpCity

These features need game functions or offsets that BBC-mods does not verify
yet. The plugin checks byte patterns first and will not guess an offset. When
a function is unverified it logs a plain warning, places no patch and leaves
the game running:

- **Attachment slots and weapon stats in memory.** The editor, planner and
  set choice work, and a fake-host test proves the read/write/restore path, but
  the game's attachment-slot table and twelve stat fields have no verified
  offsets. The Mod Settings attachment switches still log and plan; no weapon
  memory changes on stock.
- **GLB gun model swap.** The three Bolt-On `.glb` models are checked and
  selected by gun family, but stock LarpCity/BBC-mods only streams the game's
  own model keys. There is no verified hook that loads an external GLB, so the
  model swap logs as off and does nothing.
- **Game shot/reload event hooks.** The WAV playback uses the Windows
  input-edge fallback on stock. A true shot/reload event needs a verified game
  hook.

`docs\BBC-MODS.md` lists the exact functions, offsets and byte checks for each
of these.

## What is untested

- No game was booted in this repository, and no game files were read.
- Real in-game behavior of the plugin inside LarpCity is untested: Mod
  Settings registration through a live `bbc_mods.dll`, the Win32
  `GetAsyncKeyState` keybinds, the `PlaySoundW` audio output and whether the
  input-edge fallback lines up with real shots and reloads.
- The seven BBC-mods build 1.0.2.1 function patterns are copied from BBC-mods'
  source table and tested against a fake image. They were not checked against
  a real game image here.
- The legacy LarpHook package remains in the repo and its own tests, but the
  new plugin does not use LarpHook.

## Editor and package

The HTML loadout editor works on its own and still builds the same pages
(`tools\bolt-on-gui\build.js`, `build-3d.js`). The existing `.larpmod` package
and `tools\pack.ps1` are unchanged. The Lua `BoltOn.apply` still returns
`UNSUPPORTED`; the native plugin is the separate BBC-mods path.
