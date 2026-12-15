# Asset gaps: what works in game and what is still missing

Checked on 2026-12-15 against the public LarpHook source and docs (main,
version 0.5.0) and the public LarpCity source and docs (stable v1.3.1). No game
was started.

**Short status:** LarpHook 0.5.0 loads the Bolt-On package, reads its 59 models,
plans `config.toml` and logs the result. LarpCity gives the loader no draw hook,
no audio hook and no verified weapon read/write path, so no player sees a
prompt or model, hears a shot, or gets changed gun stats yet. The mod does not
pretend otherwise: `BoltOn.apply` returns `UNSUPPORTED`. On the LarpCity side,
the only mod input is a native `.dll` or `.asi` loaded with `LoadLibraryW`;
LarpCity reads no Bolt-On data, config, asset or Lua files and exposes no mod
callback, export or global. `docs/INGAME.md` lists the source checks and the
smallest game change needed for attachments.

## What works today

- **LarpCity loads LarpHook.** LarpCity loads top-level `.dll` and `.asi`
  files from `Larp\mods\` at startup with `LoadLibraryW` (it also checks
  `Larp\bin\mods` and `%LOCALAPPDATA%\larp\mods`). Set `LARP_NO_MODS=1` to
  turn mods off. Mods load only on the `run --execute` path, which the normal
  launcher uses. The loader reads no config, data, asset or script files from a
  mod folder, does not recurse into subfolders, and calls no mod export.
- **LarpHook installs the package.** Packages live in
  `Larp\mods\LarpHook\packages\<mod-id>`; Bolt-On's id is `larp.bolt-on`.
  The archive must hold `mod.toml` at its root with safe Windows entry names,
  with limits of 4096 files, 256 MiB total and 64 MiB per file. Bolt-On's
  package has 82 files, root-level entries, fixed timestamps and forward-slash
  names. `larphook-cli install <file> --root <Larp> --yes`,
  `larphook-cli mods validate <path>` and `tools\install.ps1` all use this
  layout.
- **The mod reads its files.** `Larp.Assets` with `read` and `size` is merged
  behind `assets = true`. Bolt-On reads `assets/models/index.json` and all 59
  `.glb` files at start, then logs one summary line with the count, total bytes
  and failures.
- **The prompt and audio calls exist.** `Larp.UI.prompt` is behind
  `"ui.prompts" = true` and `Larp.Audio` is behind `audio = true`. Bolt-On
  registers one `Customize` prompt at 2.5 m and asks `Larp.Audio.play` for its
  shot sound. Both backends only record the call: the prompt is never drawn and
  no sound is played.
- **The loadout editor works from disk.** `tools/bolt-on-gui/bolt-on-3d.html`
  and `bolt-on-editor.html` are one-file pages that open from `file://` in a
  browser. They export `config.toml`; they are not an in-game menu.

## What is missing (not yet)

1. **No draw or render hook.** `ui.overlay` and `world.entities` are game
   capabilities that stay off until a game build is verified in
   `compatibility.toml`. `docs/API_REFERENCE.md` has no model or mesh API.
   Nothing in LarpHook can draw. So the `Customize` prompt, the models and the
   cosmetic parts are not visible in LarpCity.
2. **No audio hook.** `Larp.Audio` has only a null backend that records each
   request. No shot sound is heard yet.
3. **No verified weapon read/write path.** LarpHook has no weapon stat API.
   The game's `ttdb_weapons.ttpf` and `weapon_liveries.ttpf` are RDS5/ETPF
   texture stores, not stat tables. The `.rpf` archives are the likely place
   for weapon data, but no entry name or schema is verified. LarpCity v1.3.1
   itself has no mod data or asset override and no weapon hook (`docs/INGAME.md`).
   Phase B stays blocked, and `BoltOn.apply` returns `UNSUPPORTED` rather than
   guess offsets or write game files.
4. **No in-game input or overlay.** A player cannot open the attachment screen
   inside LarpCity. Use the browser page and copy its exported `config.toml`
   into `Larp\mods\LarpHook\packages\larp.bolt-on\config.toml`.
5. **Cosmetic parts have no effect.** `charm.brass-olive`, `charm.spent-case`,
   `paint.olive` and `paint.worn` change no stat, and nothing draws them.

## What would unblock each gap

- **Prompt and models:** a verified draw hook and a model/mesh API in LarpHook
  that LarpCity exposes; then turn on `ui.overlay` for a verified game build.
- **Shot sound:** an audio hook in the game that LarpHook can call.
- **Gun stats:** a verified weapon stat read/write path in LarpHook, tested
  against the screen and with a restore journal (Phase B stages B0-B5 in
  `docs/ATTACHMENTS_MOD.md`). Until then, the mod only plans and logs loadouts.
