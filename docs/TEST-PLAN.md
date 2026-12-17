# Bolt-On test plan: clean install to staged attachment

This page is for a first run on Windows. Use a stock LarpCity folder
(`C:\Larp` in this plan: the folder with `bin\larp.exe`). Bolt-On changes no
game file. Close LarpCity before step 2.

## 1. Build and install with START-HERE.ps1

1. Install BBC-mods into `C:\Larp` first. Check that
   `C:\Larp\bin\xinput1_4.dll` and `C:\Larp\bin\bbc_mods.dll` exist.
2. In the Bolt-On repo, with Rust and Node installed, run one command:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1
   ```

   It checks PowerShell 5.1+, Rust and Node, builds the mod, asks for the
   LarpCity folder (press Enter for `C:\Larp`), installs it, checks the
   installed files, and prints the test steps and log paths. If it stops, read
   the `START-HERE: error:` line and the `FIX:` hint. On success the final line
   is `START-HERE: ok - Bolt-On is installed in C:\Larp`.
3. If Bolt-On is already installed and you want to replace old files, add
   `-Force`:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1 -Force
   ```

   Expected files:
   - `C:\Larp\bin\mods\BoltOn.dll`
   - `C:\Larp\mods\BoltOn\config.toml`
   - `C:\Larp\mods\BoltOn\config-attachment-models.toml`
   - `C:\Larp\mods\BoltOn\settings.ini` (`[keys]` lists the core keybinds, `[extras]` holds optional switches)
   - `C:\Larp\mods\BoltOn\bolt-on-keys.ini` (fallback only for actions missing from `[keys]`)
   - `C:\Larp\mods\BoltOn\assets\sounds\base\shot.wav` and `reload.wav`
   - clips in `C:\Larp\mods\BoltOn\assets\` (`*.wav`, `reloads\`, `attachment_sounds\`)

   The plugin DLL may also be dropped at `C:\Larp\mods\BoltOn.dll`; BBC-mods
   scans both `mods\` and `bin\mods\`, and both find `mods\BoltOn\`.

4. For later checks at any time, run:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1 -Root "C:\Larp"
   ```

   It prints plain `OK`, `WARN` or `FAIL` lines for the game root, mod DLL
   and folders, config and keys (valid or fallen back), model and part counts,
   log size, and the last few `attach:` error lines. Every `WARN` or `FAIL`
   has a `FIX:` hint. It exits with code 1 when any line is `FAIL`.

## 2. Start and check the load

Start LarpCity through BBC-mods (`bin\xinput1_4.dll`; do not start `larp.exe`
directly). Open `C:\Larp\logs\bbc-mods.log` and `C:\Larp\logs\bolt-on.log`.
Look for these lines:

- `Bolt-On plugin 1.3.0 starting as a BBC-mods plugin`, `Bolt-On plugin 1.3.0`
  and `Bolt-On: hooks placed ...` (hook counts depend on the game build; a scan
  failure logs a reason and the game keeps running).
- `settings.ini: mod enabled; only_listed=0; 59 of 59 guns allowed`
- No `settings.ini: extras` or `settings.ini: reticles:` line appears on a
  fresh install while all extras are `0` (the default).
- `keys: keybind file (open_editor 0x70, toggle 0x71, reload 0x72, selfcheck 0x74, dump_boxes 0x76, quick_cycle 0x78, stats_readout 0x79, ...)`
- `loadout: family rifle ... items ...` with the shipped rifle build.
- `attachment coverage: 54 of 54 parts have a game model; 0 use code shape fallback`
- `sounds: 1 base shot + 16 generated variants, 5 magazine reload variants, ... clips: 54 shot, 53 reload, 863 attachment variants`
- `guns: 59 of 59 matched` and `sound clips: 58 guns have a clip, 1 has no clip and use recipes, 0 had no match` (Coil Shocker supports no sound-changing slot)
- After about 60 seconds: `tick timing: <n> ticks in 60.0 s, average <n> us, worst <n> us`. This line shows the worker tick count, average time and worst time in microseconds. It repeats about once a minute and does not change mod behaviour.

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

### Open the editor window

1. Hold a rifle and make sure the game is in windowed or borderless mode. A
   topmost Windows panel can be hidden by exclusive fullscreen; if it is, switch
   mode and press **F1** again.
2. Press **F1** with keybinds on, or open **Pause menu > Mod Settings >
   Bolt-On** and turn on **Open attachment editor**. The dark panel opens over
   the game and stays on screen. At 1280×720 it is about 1200×680 and centred.
   On a smaller screen it shrinks and stays fully on screen.
3. Check the layout and the keys on screen:
   - Down the left side: the 10 slot cards (Muzzle, Barrel, Optic, Underbarrel,
     Laser, Magazine, Stock, Ammo, Charm, Paint). The chosen slot is lit.
   - Beside the slot list: every part for the chosen slot. The fitted part is
     marked, and the keyboard cursor has a bright outline.
   - Large in the centre/right: the held gun in side view, drawn from the real
     gun box from `LookupModelByKey`. Fitted parts are drawn from the same
     fitted stock-model boxes as the offline editor page. Under the gun is the
     stat panel (Damage, Accuracy, Handling and Range bars out of 10 plus raw
     damage per shot, with a +/- preview for the hovered or focused part) and
     the price box. See `docs/STATS.md` for part effects and the verified
     memory fields.
   - Bottom line: `Up/Down: slot · Left/Right: part · Enter: stage ·
     Backspace: remove · C: compare · Esc: close`. With `[extras]`
     switches at `1`, it also lists `R: reticle`, `P: photo` or `L: card`.
     These extras default to `0` (off), so a fresh install shows only core
     controls until you turn one on in `settings.ini` and press F3.
   - If a part has no model box yet, a cross marker is drawn at its slot place
     and the panel says `No model box yet: marker in slot place`. That is a
     placeholder, not a real model box; get the real box with the model box
     dump in section 5.

   The offscreen test screenshot
   [docs\preview\editor-window-1280x720.png](preview/editor-window-1280x720.png)
   shows the expected 1280×720 layout, slot list, part list, keys, stats and a
   fitted suppressor on the gun. That preview has all three optional extras on
   so their buttons and hints are visible; a fresh install hides them. The compare view screenshot
   [docs\preview\editor-compare-1280x720.png](preview/editor-compare-1280x720.png)
   shows Stock beside Current build with both guns, stat bars, changes and
   fitted part names.

4. Use the keyboard:

   | Key | Action |
   |---|---|
   | Up / Down | Move the chosen slot through all 10 slots |
   | Left / Right | Move the part cursor through every part in that slot |
   | Enter | Stage the highlighted part: write `config.toml` and switch to Config file set |
   | Backspace | Remove the fitted part in the chosen slot and write `config.toml` |
   | C | Open or close the side-by-side compare view |
   | Esc | Close compare first, then the panel |

   In compare view, click **Stock**, **Current build** or **Last compared** on
   either side to choose the two builds. The default is Stock vs Current build.
   **Last compared** is the build saved when compare was last closed. Press
   **C**, **Back** or **Esc** to return to the normal editor.

   The mouse still works too: click a slot card, then click a part card.
   For example choose **Muzzle**, press Right to **Suppressor**, then Enter;
   close with **Esc**. This writes `C:\Larp\mods\BoltOn\config.toml` and
   switches to the Config file set. To change the reload sound too, repeat for
   **Magazine > Extended**. Alternatively edit `config.toml` by hand and press
   **F3**:

5. If the window looks wrong or does not appear:
   - Look at `C:\Larp\logs\bolt-on.log`. If the window could not be created
     or assets are missing, the mod writes one clear error line containing
     `editor: window could not be created` or `editor: assets or config
     missing` and `mod keeps running`. The game and the Mod Settings menu still
     work.
   - Without the window, use **Mod Settings > Bolt-On**:
     **Editor fallback: next slot**, **Editor fallback: next part**, **Editor
     fallback: stage part**, **Editor fallback: remove part**. They choose the
     same 10 slots and every part in the chosen slot, use the same fit and
     conflict rules, and write `bolt-on.log` with the chosen slot and part.
   - Send back: `bolt-on.log`, a screenshot of the panel if it opened, your
     screen resolution and windowed/borderless setting, the gun family you
     held, and the exact text that was wrong or missing. If it did not appear,
     say whether `Mod Settings > Bolt-On` opened and whether the fallback
     switches worked.

6. Look at the barrel tip on the held gun.
   - **See:** a suppressor model sits flush on the muzzle; with the extended
     magazine fitted, that model changes too. If no model box is available the
     log says `model: gun bounding box not available from the game; part
     shapes skipped`.
   - **Hear:** the shot is muffled (recorded `attachment_sounds\<gun>_suppressor.wav`
     or `assets\sounds\generated\suppressed.wav`), and the reload uses the
     extended-mag sound (`..._extended-mag.wav` or
     `assets\sounds\generated\reload-extended.wav`). With only a cosmetic,
     optic or stock part fitted, the game's normal sounds stay.
7. **Log proves it:**
   - `loadout: family rifle ... items magazine=magazine.extended, muzzle=muzzle.suppressor`
   - `model swap: weapon <id> fitted 2 game model(s) and 0 code shape fallback(s) to a ... gun box`
   - `attach: spawned muzzle model 0x... (...)` and
     `attach: spawned magazine model 0x... (...)`
   - `shot sound suppressed (clip): ...` and
     `reload sound reload-extended (clip): ...` (the tag is `recipe` when no
     recorded clip exists).
   - `F5` runs the built-in self-check over all 54 parts and writes
     `C:\Larp\logs\bolt-on-selfcheck.log`; it should end with
     `summary: 54 of 54 parts spawned, 91 of 91 recipe models spawned, 0 errors`.

   ```toml
   family = "rifle"
   rounds = 30
   [items]
   muzzle = "muzzle.suppressor"
   magazine = "magazine.extended"
   ```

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
4. To tune all 54 parts, press **Auto-fit all parts**. The table lists each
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
| `F3` | Reload `settings.ini`, `config.toml`, keys, the model table and the sounds |
| `F5` | Start or stop the 54-part self-check |
| `F7` | Start or stop the model box dump (`logs\bolt-on-model-boxes.json`) |
| `F9` | Quick-test parts on the held gun without the editor: each press fits the next valid part in the next slot, saves `config.toml`, and shows a short on-screen line |
| `F10` | Write one stats block for the held gun to `logs\bolt-on.log` and show `Stats: <gun> -> log` |
| `P` | Editor (`photo_mode = 1`): open or close photo mode |
| `R` | Editor Optic slot (`reticle_choice = 1`): cycle the fitted optic's reticle |
| `L` | Editor (`loadout_card = 1`): save the loadout card PNG |
| `B` | Photo mode: cycle background (only when `photo_mode = 1`) |
| `Enter` / `S` | Photo mode: save the photo PNG (only when `photo_mode = 1`) |
| `+` / `-`, wheel | Photo mode: zoom in or out |
| `1` to `9`, `0` | Editor: pick slots 0 to 8, or slot 9 (Paint) |
| Mod Settings > Bolt-On | Open editor, editor fallback (next slot, next part, stage, remove), self-check, model box dump, attachments, spawn parts, sounds, keybinds, and the four set switches (Config file, Stock, Quiet rifle, Long-range rifle) |

The editor extra keys (`P`, `R`, `L`, `B`, `Enter`/`S` photo save) only do
anything when their `[extras]` switch is `1`; all three extras default to `0`.

Key names come from `C:\Larp\mods\BoltOn\settings.ini` `[keys]`. The shipped
file lists only the core keys: F1/F3/fixed F8/F9/F10 and the core editor keys
(arrows, stage Enter, remove Backspace, compare C, save S, escape Esc).
Optional keys F2 (toggle), F5 (self-check), F7 (model box dump), reticle R,
photo P, card L, background B and zoom +/- keep their built-in defaults and
can be added under `[keys]` by name. `C:\Larp\mods\BoltOn\bolt-on-keys.ini` is
only a fallback and is read for actions missing from `[keys]`, so old installs
keep working. If a key does nothing, check `bolt_on.keybinds` is on and
`keys: keybind file` or `keys: defaults` in the log. **F9** is `quick_cycle`
and **F10** is `stats_readout`; if the game overlay uses either key, rebind it.
F9 and F10 do nothing when the mod is off, no gun is held, or the gun is not
allowed by `settings.ini`. F10 logs a plain "not in the weapon database" line
for a gun with no stock stats entry.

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
