# Bolt-On test plan: clean install to staged attachment

This page is for a first run on Windows. Use a stock LarpCity folder
(`C:\Larp` in this plan: the folder with `bin\larp.exe`). Bolt-On changes no
game file. Close LarpCity before step 2.

## 1. Build and install

1. Install BBC-mods into `C:\Larp` first. Check that
   `C:\Larp\bin\xinput1_4.dll` and `C:\Larp\bin\bbc_mods.dll` exist.
2. In the Bolt-On repo, with Rust installed, run:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
   ```

   Expected: `built ...\dist\BoltOn.dll`, `dist\bolt-on-keys.ini` and
   `dist\config-attachment-models.toml`.
3. Install into LarpCity. Add `-Force` if you are replacing an old copy:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
   ```

   Expected files:
   - `C:\Larp\bin\mods\BoltOn.dll`
   - `C:\Larp\mods\BoltOn\config.toml`
   - `C:\Larp\mods\BoltOn\config-attachment-models.toml`
   - `C:\Larp\mods\BoltOn\bolt-on-keys.ini`
   - `C:\Larp\mods\BoltOn\assets\sounds\base\shot.wav` and `reload.wav`
   - clips in `C:\Larp\mods\BoltOn\assets\` (`*.wav`, `reloads\`, `attachment_sounds\`)

   The plugin DLL may also be dropped at `C:\Larp\mods\BoltOn.dll`; BBC-mods
   scans both `mods\` and `bin\mods\`, and both find `mods\BoltOn\`.

## 2. Start and check the load

Start LarpCity through BBC-mods (`bin\xinput1_4.dll`; do not start `larp.exe`
directly). Open `C:\Larp\logs\bbc-mods.log` and `C:\Larp\logs\bolt-on.log`.
Look for these lines:

- `Bolt-On plugin 1.0.0 starting as a BBC-mods plugin` and
  `Bolt-On: hooks placed ...` (hook counts depend on the game build; a scan
  failure logs a reason and the game keeps running).
- `keys: keybind file (open_editor 0x70, toggle 0x71, reload 0x72, ...)`
- `loadout: family rifle ... items ...` with the shipped rifle build.
- `attachment coverage: 53 of 53 parts have a game model; 0 use code shape fallback`
- `sounds: 1 base shot + 10 generated variants, 5 magazine reload variants, ... clips: 54 shot, 53 reload, 428 attachment variants`
- `guns: 59 of 59 matched` and `sound clips: 48 guns have a clip, 11 have no clip and use recipes, 0 had no match`

If the pause menu has no **Mod Settings > Bolt-On** tab, BBC-mods did not load
the plugin: check both log files and that `BoltOn.dll` is in the right folder.

## 3. Hear a stock gun with no attachment

Pause > **Mod Settings > Bolt-On** > turn on **Stock** (attachment set switch).
Hold a gun with no fitted parts, fire one shot and reload.

- **See:** the gun model is its normal stock shape; no extra part appears.
- **Hear:** the game's normal shot and reload sounds. The mod plays nothing.
- **Log proves it:** `attachment set: Stock (none)` and
  `loadout: family rifle ... items none`; no `shot sound` or `reload sound`
  line and no `attach: spawned` line.

## 4. Stage an attachment and check it

1. Hold a rifle and open the editor: press **F1**, or use **Mod Settings >
   Bolt-On > Open attachment editor**. The dark panel opens over the game.
   Click the **Muzzle** card, then **Suppressor**; close with **Esc**. This
   writes `C:\Larp\mods\BoltOn\config.toml` and switches to the Config file set.
   To change the reload sound too, repeat for **Magazine > Extended**.
   Alternatively edit `config.toml` by hand and press **F3**:

   ```toml
   family = "rifle"
   rounds = 30
   [items]
   muzzle = "muzzle.suppressor"
   magazine = "magazine.extended"
   ```

2. Look at the barrel tip on the held gun.
   - **See:** a suppressor model sits flush on the muzzle; with the extended
     magazine fitted, that model changes too. If no model box is available the
     log says `model: gun bounding box not available from the game; part
     shapes skipped`.
   - **Hear:** the shot is muffled (recorded `attachment_sounds\<gun>_suppressor.wav`
     or `assets\sounds\generated\suppressed.wav`), and the reload uses the
     extended-mag sound (`..._extended-mag.wav` or
     `assets\sounds\generated\reload-extended.wav`). With only a cosmetic,
     optic or stock part fitted, the game's normal sounds stay.
3. **Log proves it:**
   - `loadout: family rifle ... items magazine=magazine.extended, muzzle=muzzle.suppressor`
   - `model swap: weapon <id> fitted 2 game model(s) and 0 code shape fallback(s) to a ... gun box`
   - `attach: spawned muzzle model 0x... (...)` and
     `attach: spawned magazine model 0x... (...)`
   - `shot sound suppressed (clip): ...` and
     `reload sound reload-extended (clip): ...` (the tag is `recipe` when no
     recorded clip exists).
   - `F5` runs the built-in self-check over all 53 parts and writes
     `C:\Larp\logs\bolt-on-selfcheck.log`; it should end with
     `summary: 53 of 53 parts spawned, 94 of 94 recipe models spawned, 0 errors`.

## 5. Auto-fit from the model box dump

Use this when you want the editor to work out model offsets, rotation and scale
instead of dragging the sliders.

1. In game, press **F7** to start the model box dump, then press **F7** again to
   stop it. This writes `C:\Larp\logs\bolt-on-model-boxes.json`.
2. In the Bolt-On repo, run:

   ```powershell
   node tools\import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
   ```

   Expected: imported rows and `rebuilt tools\parts-viewer\out\index.html` with
   a real/proxy box count. Rows with no dump box stay proxy and are called
   guesses.
3. Open `tools\parts-viewer\out\index.html` by double-clicking it. Press the
   **Fit editor** tab, choose the gun preview family, choose a part and press
   **Auto-fit**. Check the side, top and front views, the readout and the
   warnings. The readout says whether the boxes are real or proxy; a proxy box
   is a guess until the dump covers it. Press **Keep it** to fill the sliders,
   then adjust by hand if needed. **Discard** changes nothing.
4. To tune all 53 parts, press **Auto-fit all parts**. The table lists each
   part, slot, real or proxy boxes, any clamp hit and any warning. Press
   **Download tuned config-attachment-models.toml** (or the sidebar download).
5. Put the downloaded `config-attachment-models.toml` in
   `C:\Larp\mods\BoltOn\`, then restart LarpCity or press **F3** in game. If
   the download also gave `config.toml`, put it in the same folder.
6. Hold a rifle and look at the fitted part. The log should show
   `attach: spawned <slot> model 0x...` and, for a recipe,
   `recipe model 1/3: PASS ...`. If a part overlaps or floats, re-run
   **Auto-fit** after importing the dump and check the warning column.

## 6. Keys and switches

| Control | What it does |
|---|---|
| `F1` | Open the attachment editor and log the current plan and keys |
| `F2` | Toggle attachments on/off |
| `F3` | Reload `config.toml`, the keybind file, the model table and the sounds |
| `F5` | Start or stop the 53-part self-check |
| `F7` | Start or stop the model box dump (`logs\bolt-on-model-boxes.json`) |
| Mod Settings > Bolt-On | Open editor, self-check, model box dump, attachments, spawn parts, sounds, keybinds, and the four set switches (Config file, Stock, Quiet rifle, Long-range rifle) |

Key names come from `C:\Larp\mods\BoltOn\bolt-on-keys.ini` (defaults
F1/F2/F3/F5/F7). If a key does nothing, check `bolt_on.keybinds` is on and
`keys: keybind file` or `keys: defaults` in the log.

## 7. If it does not work, send this back

- `C:\Larp\logs\bbc-mods.log` and `C:\Larp\logs\bolt-on.log`
- `C:\Larp\logs\bolt-on-selfcheck.log` if you ran F5
- `C:\Larp\mods\BoltOn\config.toml`, `config-attachment-models.toml` and
  `bolt-on-keys.ini`
- `C:\Larp\mods.ini` (the BBC-mods switches)
- The exact step that failed (build, install, start, stock sound, editor, part
  model, shot sound, reload sound), the gun you held, and whether LarpCity runs
  in windowed/borderless mode
- The `game build:` line from the log and a screenshot of the pause menu if the
  Bolt-On tab is missing

Do not send `larp.exe`.
