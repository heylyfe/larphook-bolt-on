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
  seventeen switches: Open attachment editor, Run self-check, Stop self-check,
  Dump model boxes, Stop model box dump, Editor fallback: next slot, next part,
  stage part, remove part (momentary), Attachments, Spawn attachment objects,
  Shot and reload sounds, Keybinds, and one switch per attachment set (Config
  file, Stock, Quiet rifle, Long-range rifle). The set switches are mutually
  exclusive; the eight state switches are saved in `mods.ini`, so the active
  set survives a restart. Changes apply at once. **Spawn attachment objects**
  is the one switch that turns the object path off and frees its objects if it
  faults. Open attachment editor, Run self-check, Stop self-check, Dump model
  boxes, Stop model box dump and the four editor fallback switches are
  momentary switches.
- **Attachment editor in game.** Pause menu > Mod Settings > **Bolt-On**, then
  turn on **Open attachment editor** (or press **F1** with keybinds on). A dark
  topmost Windows GDI panel opens over the game, clamped to the screen and
  usable at 1280×720. The slot list runs down the left, the part list for the
  chosen slot sits beside it, and the held gun is large in side view on the
  right, drawn from the real gun box from `LookupModelByKey`. Fitted parts use
  the same fitted stock-model boxes as the offline editor page. If a part has
  no model box yet, a marker is drawn at its slot place and the panel says so.
  Keys: **Up/Down** moves the slot, **Left/Right** moves the part, **Enter**
  stages the highlighted part, **Backspace** removes the part in the chosen
  slot, **C** opens or closes the compare view, and **Esc** closes compare
  first and then the panel. Three optional extras default off in
  `settings.ini` `[extras]` and can be turned on with `1` plus F3:
  `photo_mode` adds **P** and the **Photo** button, `reticle_choice` adds
  **R** and the **Reticle** button, and `loadout_card` adds **L** and the
  **Loadout Card** button. When an extra is off its button and label are
  hidden, its keys do nothing and its drawing code does not run. Mouse clicks
  still work.
  Every stage or remove writes
  `mods\BoltOn\config.toml` and makes the config set active, so it survives a
  restart. With `reticle_choice = 1`, the reticle choice is written to
  `mods\BoltOn\settings.ini` under `[reticles]` and is drawn in the editor
  preview, side-by-side compare, photo mode, loadout card and optic slot card;
  it is not drawn over the live aimed view (editor views only; the game has no
  verified draw or reticle hook, see `docs/ROADMAP.md`). The
  key line is shown at the bottom of the panel; the expected layout is in
  `docs\preview\editor-window-1280x720.png` (that preview has the optional
  extras on so their buttons and hints are visible).
- **Side-by-side compare.** Press **C** or click **Compare** in the editor
  header. The panel switches to two guns side by side: **Stock** on the left
  and **Current build** on the right by default. Each side has three source
  buttons: **Stock**, **Current build** and **Last compared**, so any two can
  be compared. **Last compared** is the build saved when compare was last
  closed; the first open uses the current build. Both sides draw the same
  fitted attachment models on the rail with the editor preview code, at one
  shared scale, and list the fitted part name for every slot. Each side shows
  the real Damage, Accuracy, Handling and Range bars out of 10 plus raw damage
  per shot, with the change per stat in the middle column. **C**, **Back** or
  **Esc** returns to the normal editor without changing the loadout. The
  expected layout is in `docs\preview\editor-compare-1280x720.png`. If the window cannot
  be created or assets are missing, the mod logs one clear error line and keeps
  running; Mod Settings still works with the four editor fallback switches.
  The panel is a topmost Windows GDI window; if an exclusive-fullscreen mode
  hides it, use the game's borderless/windowed mode and open it again.
- **Photo mode** (`photo_mode = 1`, off by default). Press **P** or click **Photo** in the editor header. Every
  panel, button and label disappears and only the gun with its fitted parts
  stays, centred and large on a clean background. Drag with the mouse or use
  the arrow keys to move the gun left/right/up/down; use the mouse wheel or
  **+/-** to zoom in/out. Press **B** to cycle the plain dark, plain light and
  editor backdrop backgrounds. A small hint line at the bottom lists the
  controls and is never part of the saved picture. Press **Enter** or **S** to
  save a 1280×720 PNG to `<Larp>\screenshots\bolt-on\` with the gun name and
  UTC timestamp in the file name, for example
  `duke-556_20261217-024755.png`; a second save in the same second gets a
  `-2` suffix. The live GDI panel cannot capture only the gun area cleanly, so
  the PNG is rendered offscreen in the same side-view style with no hint line,
  buttons or window frame. The chosen reticle is drawn in the optic area in
  photo mode and in the saved PNG. **Esc** or **P** returns to the normal
  editor unchanged. The editor window has no touch input, so framing uses
  mouse drag and wheel (or the keys).
- **Loadout card** (`loadout_card = 1`, off by default). Press **L** or click **Loadout Card** in the editor
  header. The editor renders one 1280×720 PNG for the current gun and writes
  it to `<Larp>\screenshots\bolt-on\loadout-<gun-name>_<UTC timestamp>.png`,
  for example `loadout-duke-556_20261217-024755.png`; a second save in the
  same second gets a `-2` suffix. A short notice in the editor and one
  `editor: Saved loadout card: <path>` line in `logs\bolt-on.log` show the
  saved path. The card has a dark background and three panels: the gun side
  view with its fitted parts and chosen reticle; a fitted parts list with each
  part's slot and display name; and a stats panel with the Damage, Accuracy,
  Handling and Range bars out of 10 plus raw damage, with the change from
  stock, and the plan changes where a part changed them (damage, recoil,
  spread, range, ADS, noise, move, zoom and so on). The gun name and family
  sit at the top, with a small `BOLT-ON` mark in the corner and no URLs. A gun
  with no add-on parts exports a card that says `STOCK BUILD` and shows no
  fitted parts. The card has no buttons, hint lines or window frame. It is
  read-only: it does not change the loadout, `config.toml`, `settings.ini` or
  the game. The picture uses the same bounds-based side view as photo mode,
  not the live game renderer; if no gun model box is available, the editor
  shows an error and writes no file. The expected layout is in
  `docs\preview\loadout-card-1280x720.png`.
- **Loadout planning and fit rules.** The plugin reads `config.toml` (or the
  selected set), checks the same 10 slots, 62 items, conflicts and gun families
  as the HTML editor, and writes the plan to the log. Every gun family accepts
  the same parts in each slot that the editor allows.
- **Quick-test part cycle without the editor.** With the mod on and an
  allowed gun held, **F9** steps the held gun through its parts one at a time:
  it moves to the next slot with choices for that gun, fits the next valid
  option in that slot, saves it to `config.toml` the same way the editor does,
  and applies stats, model and sound at once. A short topmost on-screen line
  says what was fitted, for example `Muzzle: Suppressor` or `Laser: DBLA laser`.
  It then moves on through the slots and wraps back to the first. F9 uses the
  normal family and conflict rules and never changes optic zoom by itself. If
  the mod is off, no gun is held, or the gun is not allowed, F9 does nothing.
  F3 reload picks up the saved choice and F8 off still restores stock.
- **Stats readout to the log.** With the mod on and an allowed gun held,
  **F10** writes one compact block for that gun's current build to
  `logs\bolt-on.log`: gun name, each slot and fitted part, Damage, Accuracy,
  Handling and Range out of 10 with stock, fitted and difference, raw and
  minimum raw damage per shot with stock, fitted and difference, fitted optic
  zoom and, only while `[extras] reticle_choice = 1`, the chosen reticle
  (`reticle: dot`, or `reticle: none` when no add-on optic is fitted); with the
  extra off no reticle line is written. A short line `Stats: <gun name> -> log` appears on
  screen. If the
  gun is not in the weapon database, it logs that plainly instead of guessing.
  F10 does nothing when the mod is off, no gun is held, or the gun is not
  allowed. See `docs/STATS.md` for an example block.
- **Keybinds in `settings.ini`.** `mods\BoltOn\settings.ini` `[keys]` is the
  main keybind list. The shipped file lists only the core keys: F1
  (`open_editor`, open the attachment editor and log the current plan and
  keys), F3 (`reload`, reread the config, keys, attachment model table and
  sounds), fixed F8 (`mod_toggle`), F9 (`quick_cycle`, quick-test part cycle on
  the held gun) and F10 (`stats_readout`, write the held gun's stats block to
  the log). It also lists the core editor keys (`editor_up`, `editor_down`,
  `editor_left`, `editor_right`, `editor_stage`, `editor_remove`,
  `editor_compare`, `editor_save`, `editor_escape`); editor keys apply only
  while the F1 panel has focus. Optional keys `toggle` (F2), `selfcheck` (F5),
  `dump_boxes` (F7), `editor_photo` (P), `editor_reticle` (R), `editor_card`
  (L), `editor_background` (B), `editor_zoom_in` (+) and `editor_zoom_out` (-)
  still work at their built-in defaults; add a line under `[keys]` by name to
  change one. The optional editor keys only act while their `[extras]` switch
  is on. `mods\BoltOn\bolt-on-keys.ini` stays as a fallback and is read only
  for actions missing from `[keys]`, so old installs keep working.
  `stand_in_model` is one optional 64-bit fallback model key for parts with no
  game model; add it under `[keys]` (or the fallback file) and leave it empty
  to use the gun's own model key. The part-to-game model table is
  `mods\BoltOn\config-attachment-models.toml`: edit one line and press F3, no
  rebuild. `docs/ATTACHMENTS.md` has the full table. The built-in global
  defaults avoid the BBC-mods First Person (F4) and Custom Radio (F6, Home,
  End, PgUp, PgDn, `[`, `]`) keys. If the game overlay uses F9 or F10, rebind
  `quick_cycle` or `stats_readout` in `settings.ini` `[keys]`.
- **Checked hooks, in order.** At startup the plugin checks the bytes for the
  weapon-stat writer, weapon spec lookup, shot event and model lookup hooks.
  It decodes complete instructions from each call site, relocates short and
  near branches, and freezes other threads while writing each patch. Each
  placed hook logs one plain line; a byte mismatch or scan failure logs why in
  plain words and leaves the game running.
- **Part fit uses the game's own models as recipes.** Each fitted part takes
  one or more game models from `config-attachment-models.toml` (a single name
  is a one-row recipe; a recipe uses `offset`, `rotation`, `scale` and `tint`
  per model, up to 6 models). The whole recipe is placed relative to the slot
  bone, fitted from the combined model boxes and the real gun box read from
  the last `LookupModelByKey` result, and rotated with the slot bone, so the
  combined mount face meets the gun with no gap or float. Each slot clamps the
  uniform recipe scale to a safe per-slot range so a part cannot come out tiny
  or huge; `docs/PART-MODELS.md` has every recipe model and fit limit. Tint is
  stored and drawn in the editor preview, while runtime tint is a safe no-op
  hook because the game has no verified tint call. With no `attach:<slot>`
  node it uses the box edge and logs the fallback. The game engine has no
  path-based mesh loader; the high-detail GLBs are only for the offline
  browser viewer/icons and are never used as in-game fit bounds.
- **Startup model coverage is logged part by part.** Every non-stock part in
  the 54-part list is resolved once at startup and again after an F3 reload.
  Every part logs one line
  `part model: <slot> <item> -> <first model> 0x<key> (<table|closest game geometry>)`;
  the summary is `attachment coverage: 54 of 54 parts have a game model; 0 use
  code shape fallback`. All 88 shipped recipe models come from the 76-name
  catalog (61 distinct game models), in 20 composite recipes plus 33 single-model
  rows. Every part in a slot has its own model key set; there are no same-slot
  collisions:
  - **Composite recipes (20 parts, 55 models):**
    - barrels `long`, `short`, `heavy`, `light`, `match` compose a tube, a
      muzzle collar and a top rail piece (`w_at_sr_suppressor_02/01`,
      `w_at_suppressor_01/02`, `w_at_sg_suppressor_01`, `w_at_sr_muzzle_01`,
      `w_at_pi_muzzle_02/03`, `w_at_ar_muzzle_03/04`, and distinct rail
      plates/covers/rails);
    - stocks `heavy`, `light`, `folding`, `riser`, `skeleton` compose grip and
      skin/rail pieces, not magazines (`w_at_sg_shellsaddle_01`,
      `w_at_frontgrip_00`, `w_at_sg_opticmount_01`, `w_at_optic_riser_01/02`,
      `w_at_pi_railplate_01`, `w_at_railcover_01`, `w_at_rail_side_01/02`,
      `w_at_rail_bottom_01/02`, `w_at_sg_rail_01`, `w_at_sg_choke_01_d01`,
      `w_at_angledgrip_02`, `w_at_optic_rail_01`, light mounts);
    - `underbarrel.bipod` is two mirrored vertical posts (`w_at_vertgrip_02`),
      and `underbarrel.laser` is a light body plus a red-tinted lens plate
      (`w_at_pi_flashlight_01`, `w_at_pi_railplate_01`);
    - `magazine.drum` is four stacked `w_at_ar_mag_02a` pieces and
      `magazine.belt` is a wide box plus two fanned `w_at_ar_mag_03b` blocks;
    - all six charms are two-piece hanging chains with their own key pairs
      (followers, pull loop, cartridge, 12g shell, rails, riser bar, muzzle cap
      and choke ring).
  - **Single-model rows (33 parts):** all 6 muzzle parts, all 9 optic parts,
    `underbarrel.angled`, `underbarrel.vertical`, `underbarrel.flashlight`,
    `underbarrel.sling` (still the strap-like `w_at_ar_magpull_01`),
    `magazine.extended/quickdraw/taped`, all 5 ammo parts (each its own
    cartridge/shell model), and the 6 paint rows (each its own single SkinRail
    panel with no tint change).
    `docs/PART-MODELS.md` lists every recipe model, its key, local offset,
    rotation, scale, tint and what the recipe tries to look like. Edit any row
    in `config-attachment-models.toml` to override it. A part with an empty row
    still logs `part <name>: no game model (code shape <kind>)`.
- **Self-check.** Hold the gun you want to test, open pause menu > Mod Settings
  > **Bolt-On**, and turn on **Run self-check** (or press **F5** with keybinds
  on). The check walks all 54 non-stock parts one at a time on the held gun
  with a 200 ms delay between steps (about 12 seconds), writes one clear block
  per step to `<Larp>\logs\bolt-on-selfcheck.log`, and ends with
  `summary: 54 of 54 parts spawned, 91 of 91 recipe models spawned, 0 errors` or
  the failures. The header lists the game build, mod version and held gun.
  Each part block records the slot, part id, resolved recipe rows, the box from
  `LookupModelByKey`, fit scale, rotation and position, and one line per recipe
  model: `recipe model <i>/<n>: PASS|FAIL name <model> key 0x<key> local offset
  [...] final world position [...]`, then one
  `part <n>/54 <slot> <part>: PASS` or `FAIL: <reason>` line that includes the
  model name and the final scale after the per-slot clamp (for example
  `PASS model w_at_pi_suppressor_01 final scale [0.2500, 0.2500, 0.2500]`).
  The summary counts both parts and recipe models. It also checks a
  gun with no attachments spawns no extra objects, the held gun model is
  untouched, part coordinates follow a gun move and stay put after one shot,
  and the attached-gun sound call works without changing the stock sound path.
  It has a 54-part cap, a 120-second cap and a second-run guard. Turn on **Stop
  self-check** or press **F5** again to stop it safely. The loadout is restored
  exactly at the end. **To report a problem, send back the whole
  `logs\bolt-on-selfcheck.log` file** (header, per-part lines and final
  summary).
- **Model box dump.** Hold any gun, open pause menu > Mod Settings >
  **Bolt-On**, and turn on **Dump model boxes** (or press **F7** with keybinds
  on). The mod looks up every catalog model name and every gun root model from
  `sound.rs` once through `LookupModelByKey`: 121 names, with a 50 ms delay
  between lookups, a 121-name cap and a 60-second cap. A name that is missing,
  fails or panics becomes a `found: false` row and the dump continues; it never
  crashes. Each row records the model name, hex key, found or not found, box
  min and max, model index, handle and UTC timestamp. The result goes to
  `<Larp>\logs\bolt-on-model-boxes.json` and a readable copy to
  `<Larp>\logs\bolt-on-model-boxes.txt`. Turn on **Stop model box dump** or
  press **F7** again to stop safely; the rows already read are kept. A second
  run is refused while a dump is running. The dump writes one summary line to
  `logs\bolt-on.log` at the end, so a normal session stays quiet. Nothing runs
  and no model is looked up while the dump is off.
- **Import the real boxes.** Copy `bolt-on-model-boxes.json` to the repo root
  (or pass its path) and run one command:

  ```powershell
  node tools/import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
  ```

  The script writes every found, valid box into
  `tools/parts-viewer/model-catalog.json` as `source: "real"` with `min` and
  `max`; rows not imported stay `source: "proxy"`. It never invents a box. It
  then rebuilds `tools/parts-viewer/out/index.html` and the preview PNGs. The
  viewer shows a coverage line such as `34 of 38 models have real boxes` and
  marks each model row real or proxy. Use `--no-build` to import only.
- **Spawned part objects.** One `CObject` is created per recipe model (one for
  a single-model part, up to 6 for a recipe) with the checked BBC-mods `CObj*`
  calls using each row's game model key; every spawned object is tracked under
  its part. Only a part whose catalog/key is missing uses the gun's own
  `LookupModelByKey` key or `stand_in_model` in `settings.ini` `[keys]` (or
  the fallback `bolt-on-keys.ini`). Each object
  is moved with `SetEntityMatrixFast` and freed with `QueueDestroyObject` when
  the part changes, the path is switched off, the mod shuts down or the gun is
  unequipped; a failed recipe spawn frees its earlier models immediately. The 16-byte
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
  muzzle, barrel or magazine part that has a sound recipe changes the sound,
  the plugin matches the held gun from `GetCurWpnEnt` (game name via `[gun_ids]`, exact weapon
  hash, or unique model key; a `gun = "<id>"` line still overrides) and uses
  the recorded variant clip under `assets\attachment_sounds\`. Each gun change
  logs `sound clip: matched <game name> -> <gun id>` once, or
  `sound clip: no gun match for "<game name>", using recipes`; shared models
  are not guessed. If the gun or part has no clip, it falls back to the recipe
  WAVs in `assets\sounds\generated\`, built from `assets\sounds\base\`. Every
  gun that supports a sound-changing slot (58 guns) has a clip for every part
  in that slot, so the recipe fallback is only a safety net for an unmatched
  gun or a missing file. Startup logs a summary (58 guns with a clip, 1 without
  and using recipes, and how many had no match) and scans clip names only; WAV
  bytes load lazily and cache on first play in `audio.rs`. Playback uses Windows `winmm`
  (`PlaySoundW`). `SideArmSounds` / `PistolReloads` folders still override
  recipe fallbacks when present. Shot uses the placed `InitWpnRef` hook when
  present; reload uses the safe `R` key edge fallback because no verified
  reload function exists yet.
- **Plain logging.** Every step logs to `logs\bbc-mods.log` and
  `logs\bolt-on.log`.
- **Tune a fit offline.** Open `tools\parts-viewer\out\index.html` in a
  browser with no server or network. On the **Fit editor** tab, pick a part,
  move its recipe models with the offset, rotation and scale controls, and
  check the side, top and front previews and box warnings. Export
  `config-attachment-models.toml` and, when the tuned part is not yet selected,
  `config.toml`; drop them into `<Larp>\mods\BoltOn\` and restart. The game
  then spawns the fitted game model with those values. In game, hold the gun
  and check the part against the barrel, stock or rail in first person; F3
  reloads the files without a restart. `docs\PART-MODELS.md` has the details.
- **The HTML editor is separate.** `tools\bolt-on-gui\bolt-on-3d.html` and
  `tools\bolt-on-gui\bolt-on-editor.html` still open straight from disk and
  need no game. Export `config.toml` from that editor into
  `mods\BoltOn\config.toml`. The in-game editor above writes `config.toml`
  itself and needs no browser.

## Stock model stream override (optional, off by default)

Bolt-On can show our own cooked mesh instead of a stock attachment model on the
game's own render path. It is off by default and does nothing unless enabled.

1. Put the cooked `.zdr` mesh in `<Larp>\mods\BoltOn\stream\`, named after the
   stock model it replaces, for example `w_at_pi_suppressor_01.zdr`.
2. In `<Larp>\mods\BoltOn\config.toml` set:

   ```toml
   [stream_overrides]
   enabled = true
   models = ["w_at_pi_suppressor_01"]
   ```

3. Restart the game. In `logs\bolt-on.log` look for
   `stream override: hook placed at +0x258E220` and
   `stream override: bound 1 replacement file(s) to RawStreamer`. If the
   running game does not match the hook bytes, one line says
   `stream override hook scan failed ... override disabled only, mod keeps
   running`; the rest of Bolt-On still works.

The **F5 self-check** adds one line per fitted part model:

```text
stream override: installed=yes file=present will_use=our mesh
stream override: installed=no file=absent will_use=stock model (override off in config.toml)
```

`installed` says whether the stream hook is in, `file` says whether a valid
replacement file is present, and `will_use` says whether the game will draw our
mesh or fall back to the stock model. The reason in brackets says why it falls
back (override off, model not listed, no file, or hook not installed).

A replaced stock model changes every object that uses that model, on every
gun. No game file is written, renamed or moved. `docs\STREAM-OVERRIDE.md` has
the engine details, and `tools\make-donor-part.ps1` makes a donor `.zdr` from
a throwaway copy of the game to test the hook.

## Model loading findings (game 1.0.2.1)

The installed game executable and RPF9 archives were not present on this
machine during this change, so these addresses and byte patterns are the
verified BBC-mods 1.0.2.1 tables (`mods/chainsaw/src/rva.rs`,
`mods/intimacy/src/rva.rs`) and the earlier read-only notes in this repository.
No game file was edited.

| Routine | RVA | Entry bytes (first 10) | What it does |
|---|---|---|---|
| `LookupModelByKey` | `0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | 64-bit model key to model table index and `CBaseModelInfo*` (`allow_non_resident` boolean). |
| `CModelRequest::Request` | `0x016F_74F0` | `56 57 53 48 83 EC 60 48 89 D3` | Stage 1: mounts the model's `.ityp` package by 64-bit key. |
| `CModelRequest::HasLoaded` | `0x0207_8B00` | `0F B6 41 14 83 F8 01 75 09 48` | Stage 1 readiness. |
| `strModelRequest::Request` | `0x007A_0F90` | `41 57 41 56 41 55 41 54 56 57` | Stage 2: streams a `model_idx`'s cooked `.zft` drawable and textures. It takes a model index, not a path. |
| `strModelRequest::IsRequested` | `0x0530_80E0` | `0F B7 01 A9 FF 3F 00 00 0F 85` | Stage 2 request state. |
| `CModelInfo::HasLoaded` | `0x04F1_6110` | `41 57 41 56 41 55 41 54` | Resident check for a model index. |
| `CObjDataInit` | `0x0068_DE80` | `56 57 53 48 83 EC 20 C5 FA 10` | Initializes a `CObject` for a model index. |
| `CObjCreateSync` | `0x00BE_1DF0` | `41 57 41 56 56 57 55 53 48 81` | Creates the object from a resident model index. |
| `GameWorldAdd` | `0x0509_C0B0` | `48 83 EC 58 31 C0 44 88` | Adds the object to the world. |
| `SetEntityMatrixFast` | `0x0011_D0A0` | `C5 FC 10 02 C5 FC 10 4A 20 C5` | Moves an object. |

`CBaseModelInfo` bounds are at `+0x30` (bbMin) and `+0x40` (bbMax); the key is
at `+0x60`. The BBC-mods `xinput1_4.dll` loader only forwards XInput, patches
the launcher IAT and jumps to the title entry `0x056A_1EC8`; `bbc_mods.dll`
loads mod DLLs and settings. Neither loader has any model, mesh, texture,
archive or path-based asset routine. No BBC-mods mod loads a custom mesh:
all model use goes through existing 64-bit keys into the cooked model table.
The RPF9 archives have no verified reader or writer. Therefore an external
GLB cannot be rendered by the stock engine without editing a game file, which
this mod does not do.

## What still waits on game offsets

The hooks place, read the equipped weapon id and raise the shot event. Two
pieces still have no verified game data, and Bolt-On does not guess:

- **Attachment slots and weapon stats in memory.** The editor, planner, set
  switches and fake-host read/write/restore path work, and the weapon hook
  places and logs the equipped weapon. But `CWeaponInfo` has no verified
  offsets for the ten attachment slots or the twelve stat fields, so the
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
- The self-check's live game calls (`attach_pose` matrix readback, the game
  executable version read and the 54-part spawn/free walk) are proved only
  against the fake host here. Run **Run self-check** once in game and read
  `logs\bolt-on-selfcheck.log` for the live result.
- The model box dump is proved only against a fake host here. Run **Dump model
  boxes** once in game and read `logs\bolt-on-model-boxes.json`; the live
  `LookupModelByKey` result, model index and handle were not checked against a
  real game image.
- The loadout card is proved only with the offscreen renderer here. A real PC
  should confirm the **Loadout Card** button and **L** key in the live F1
  window, the saved PNG path and log line, and that the card is readable on
  screen for a stock gun and a fully fitted gun.
- The build 1.0.2.1 function patterns are copied from BBC-mods' source table
  and tested against a fake image. They were not checked against a real game
  image here.
- The legacy LarpHook package remains in the repo for its installer, tests
  and catalogue tools. Its `main.lua` and `mod.toml` are labelled legacy at the
  top; the BBC-mods plugin does not use LarpHook, `main.lua` or `mod.toml`.
- Reticle choice is drawn in the editor views only, not over the live aimed
  view. See `docs/ROADMAP.md` for what a safe live reticle needs.

## Editor and package

The HTML loadout editor works on its own and still builds the same pages
(`tools\bolt-on-gui\build.js`, `build-3d.js`). The `.larpmod` builders are the
legacy LarpHook package path and leave the old `assets/models/guns/` bank out;
it is an optional local override. The legacy Lua `BoltOn.apply` still returns
`UNSUPPORTED`; the primary package is the BBC-mods native plugin.
