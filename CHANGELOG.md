# Changelog

All notable changes to the Bolt-On mod. The mod id is `larp.bolt-on`, and the
version here matches `mod.toml`.

## 1.2.1

- Registered one "Customize" interaction prompt through `Larp.UI.prompt`, at
  2.5 m, with an `on_activate` that opens the mod's loadout editing path
  (`BoltOn.customize`). It is the mod's own prompt, so the game's NPC talk
  prompt still works beside it. A missing `"ui.prompts" = true` permission or
  the `ui.prompts` capability registers nothing and throws nothing.
- Wired the shot sound to `Larp.Audio`. `BoltOn.fire` reads
  `assets/sounds/index.json` and asks for the sound that matches the fitted
  parts: suppressed for a suppressor or an oil can, compensated for a
  compensator or a brake, its own sound for a long barrel, and plain otherwise.
  The mod never changes the master volume, and a refused call falls back
  silently.
- Added `"ui.prompts" = true` and `audio = true` to `mod.toml`.
- Added tests for the prompt and the sound with recording backends: the prompt
  label and distance, the activation, the unload, the suppressed sound, the
  play request, and the missing-permission paths.
- Added the all-parts proof: all 47 items against the mod, the editor's
  catalogue and the model index, the fit rules both ways, both conflicts, and
  every part on the shipped rifle: 1,639 comparisons.
- Neither the prompt nor the sound can be seen or heard until the game gives
  the loader a draw hook and an audio hook. Both loader backends record the
  call and do nothing else.
- Documented the four cosmetic parts that have no in-game effect in the README
  as a known gap.

## 1.2.0

- Lowered the prices: a cheap part costs 25 to 150, and the shipped rifle build
  costs 3,900.
- Added the editor's compare column, which plans the loadout with the part
  fitted and subtracts the plan without it.
- Added the four shot sounds and `assets/sounds/index.json`.
- Read all 47 models through `Larp.Assets` at start and logged one summary line.
