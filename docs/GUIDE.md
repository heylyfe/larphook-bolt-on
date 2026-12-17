# Bolt-On guide

For first-run checks, in-game details, stats, optics, laser, sounds and limits.
Settings and the keybind list are in [README.md](../README.md).

## First-run and acceptance checks

Use a stock LarpCity folder (`C:\Larp` here: the folder with `bin\larp.exe`).
Bolt-On changes no game file. Close LarpCity before installing.

1. Install BBC-mods first. Check that `C:\Larp\bin\xinput1_4.dll` and
   `C:\Larp\bin\bbc_mods.dll` exist.
2. In the repo, with Rust and Node installed, run:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1
   ```

   It checks PowerShell 5.1+, Rust and Node, builds the mod, asks for the
   LarpCity folder (press Enter for `C:\Larp`), installs it, checks the files,
   and prints the test steps and log paths. Add `-Force` to replace old files.
   On success the final line is `START-HERE: ok - Bolt-On is installed in C:\Larp`.
3. Expected installed files:
   - `C:\Larp\bin\mods\BoltOn.dll`
   - `C:\Larp\mods\BoltOn\config.toml`
   - `C:\Larp\mods\BoltOn\config-attachment-models.toml`
   - `C:\Larp\mods\BoltOn\settings.ini` (core `[keys]`, `[extras]`, `[part_effects]`)
   - `C:\Larp\mods\BoltOn\bolt-on-keys.ini` (fallback only)
   - `C:\Larp\mods\BoltOn\assets\sounds\base\shot.wav` and `reload.wav`
   - clips in `C:\Larp\mods\BoltOn\assets\` (`*.wav`, `reloads\`, `attachment_sounds\`)
   - 62 model GLBs in `C:\Larp\mods\BoltOn\assets\models\`
4. Check the install at any time:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1 -Root "C:\Larp"
   ```

   It prints `OK`, `WARN` or `FAIL` lines with a `FIX:` hint, and exits 1 when
   any line is `FAIL`.
5. Start LarpCity through BBC-mods (`bin\xinput1_4.dll`), not `larp.exe`.
   Check `C:\Larp\logs\bbc-mods.log` and `C:\Larp\logs\bolt-on.log` for:
   - `Bolt-On plugin 1.3.0 starting as a BBC-mods plugin`, `Bolt-On plugin 1.3.0`
     and `Bolt-On: hooks placed ...` (a scan failure logs its reason).
   - `settings.ini: mod enabled; only_listed=0; 59 of 59 guns allowed`
   - No `settings.ini: extras` line on a fresh install while both extras are `0`.
   - No `settings.ini: part effects tuned` line while `[part_effects]` has no
     active lines.
   - `keys: keybind file (open_editor 0x70, toggle 0x71, reload 0x72, selfcheck 0x74, dump_boxes 0x76, quick_cycle 0x78, stats_readout 0x79, ...)`
   - `loadout: family rifle ... items ...` with the shipped rifle build.
   - `attachment coverage: 54 of 54 parts have a game model; 0 use code shape fallback`
   - `sounds: 1 base shot + 16 generated variants, 5 magazine reload variants, ... clips: 54 shot, 53 reload, 863 attachment variants`
   - `guns: 59 of 59 matched` and `sound clips: 58 guns have a clip, 1 has no clip and use recipes, 0 had no match`
   - After about 60 seconds: `tick timing: <n> ticks in 60.0 s, average <n> us, worst <n> us`.
6. **Stock gun:** in **Mod Settings > Bolt-On**, turn on **Stock**. Hold a gun
   with no fitted parts, fire one shot and reload. The gun is stock, the game
   plays its own shot and reload sounds, and the log shows `attachment set: Stock (none)`
   with no `shot sound`, `reload sound` or `attach: spawned` line.
7. **Editor:** hold a rifle, use windowed or borderless mode, and press **F1**
   (or **Mod Settings > Bolt-On > Open attachment editor**). The dark panel
   opens over the game, about 1200×680 at 1280×720. The left side lists the 10
   slots; the chosen slot shows every part; the centre shows the held gun in
   side view from the real gun box, with Damage, Accuracy, Handling, Range and
   raw damage below, plus a price box. The bottom line lists the keys. A part
   with no model box yet uses a marker and says `No model box yet: marker in
   slot place`. Previews: [editor window](preview/editor-window-1280x720.png)
   and [compare view](preview/editor-compare-1280x720.png) (both have the
   optional extras on).
8. Pick **Muzzle > Suppressor** and press **Enter**; pick **Magazine >
   Extended** and press **Enter**; close with **Esc**. The gun should show the
   fitted models, the shot should sound muffled and the reload should use the
   extended-mag sound. The log shows `loadout: ... items magazine=magazine.extended, muzzle=muzzle.suppressor`,
   `model swap: weapon <id> fitted 2 game model(s) and 0 code shape fallback(s)`,
   `attach: spawned ...` and `shot sound suppressed (clip): ...`. With only an
   optic, stock or cosmetic part, the game's normal sounds stay.
9. If the editor window does not appear, read `logs\bolt-on.log` for
   `editor: window could not be created` or `editor: assets or config missing`
   and `mod keeps running`. Use **Mod Settings > Bolt-On** fallback switches:
   **Editor fallback: next slot**, **next part**, **stage part**, **remove part**.
10. **F5 self-check:** hold the gun and press **F5** (or turn on **Run
    self-check**). It walks all 54 parts in about 12 seconds (200 ms steps, up
    to 120 s) and writes `logs\bolt-on-selfcheck.log`. Each part block lists
    the slot, part id, recipe rows, fit scale, rotation, position, one line per
    recipe model and a final PASS/FAIL. The summary looks like
    `summary: 54 of 54 parts spawned, 91 of 91 recipe models spawned, 0 errors`.
    It restores the loadout exactly and stops safely with **F5** again or
    **Stop self-check**. Send back the whole self-check log if a part fails.
11. **F7 model box dump:** hold a gun, press **F7** (or turn on **Dump model
    boxes**). It looks up 121 model names once each (50 ms delay, 121-name and
    60-second caps; missing names become `found: false`) and writes
    `logs\bolt-on-model-boxes.json` and `.txt`. Press **F7** again or **Stop
    model box dump** to stop safely; rows read so far are kept. A second run is
    refused while one is running.
12. **Import the real boxes:** copy `bolt-on-model-boxes.json` to the repo root
    or pass its path:

    ```powershell
    node tools/import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
    ```

    It writes found boxes into `tools/parts-viewer/model-catalog.json` as
    `source: "real"`, leaves missing rows as `proxy`, and rebuilds
    `tools/parts-viewer/out/index.html` and the preview PNGs (`--no-build`
    imports only). Open the page, use **Fit editor**, pick a part, press
    **Auto-fit**, check side/top/front views and warnings, then **Keep it**.
    **Auto-fit all parts** lists every part, slot, box source, clamp and
    warning, and can download `config-attachment-models.toml` (and `config.toml`
    if needed). Put the files in `C:\Larp\mods\BoltOn\` and press **F3** or
    restart. A proxy box is a guess until the dump covers it.
13. **Acceptance run for Nate:** install the current files, start through
    BBC-mods in windowed/borderless mode, hold a gun with a recorded clip such
    as **Duke 556**, and check **Attachments**, **Spawn attachment objects**,
    **Shot and reload sounds**, **Keybinds** and **Config file** are on in
    **Mod Settings > Bolt-On**. Do these steps in order:
    1. Open the editor from Mod Settings, then close with **Esc**. Open it
       again with **F1**, then close.
    2. Fit **Muzzle > Suppressor** and **Magazine > Standard** (remove the
       extended magazine). Close with **Esc**.
    3. Fire one shot (left click) and reload with **R**. The shot should be
       muffled; the reload should be the stock reload.
    4. Turn on **Stock**, fire and reload. The game sounds should be stock.
       Turn **Config file** back on.
    5. Press **F9** several times: each press fits the next valid part in the
       next slot, saves `config.toml`, changes stats/model/sound and shows a
       line such as `Muzzle: Suppressor`; it wraps at the end. Press **F3** to
       check the saved choice reloads, and **F8** twice to check off restores
       stock and on applies it again.
    6. Press **F10** once. `Stats: <gun> -> log` appears and
       `logs\bolt-on.log` gets one `stats readout:` block (gun, build, four
       menu stats with stock/fitted/diff, raw and minimum raw damage, optic
       zoom). A gun not in the database logs one plain line; mod off, no gun,
       or not allowed logs nothing.
    7. Press **F5** once and wait for the self-check to finish.
    8. Press **F7** once and wait for the box dump to finish.
    9. Close LarpCity normally so the logs are complete.
    10. Run the report:

        ```powershell
        powershell -NoProfile -ExecutionPolicy Bypass -File tools\acceptance.ps1 -Root "C:\Larp"
        ```

        It reads `logs\bolt-on.log`, `logs\bolt-on-selfcheck.log`,
        `logs\bolt-on-model-boxes.json` and `mods.ini`, prints `PASS`, `FAIL`
        or `UNKNOWN` for 13 features (DLL loaded; hook addresses matched; held
        gun detected; attachment spawned; attachment followed the gun; part
        model swapped; stock shot unchanged; attachment shot differs; reload
        unchanged; editor opened from Mod Settings; F1 window opened;
        self-check ran; box dump ran) with a `NEXT:` hint for each problem,
        and writes `logs\bolt-on-acceptance.txt`.
    11. Send **`C:\Larp\logs\bolt-on-acceptance.txt`** back. If a `NEXT:` line
        asks for another file, send `logs\bolt-on.log`,
        `logs\bolt-on-selfcheck.log`, `logs\bolt-on-model-boxes.json` or
        `mods.ini` too. Do not send `larp.exe` or game files. For a wrong
        editor view, also send a screenshot, resolution, window mode, held gun
        and the exact text that was wrong or missing.

## Real-PC checks

The local suite uses a fake game image and fake host only. No live LarpCity
session was run in the repo. A real Windows PC with LarpCity installed must
still check:

- Real LarpCity loads `BoltOn.dll` through BBC-mods at startup, the real
  `larp.exe` hook bytes at `+0x258E220` match this build, and hooks are placed.
- RawStreamer accepts the donor `.zdr` model for the stream override; the game
  window opens, parts render on the held gun, the editor responds to keys, and
  F5/F7 finish in a live session.
- The editor stat panel shows four bars plus raw damage and +/- preview. A
  fitted non-optic part changes the real accuracy block and raw damage in
  memory and F8/F3 restores them. The four Damage/Accuracy/Handling/Range menu
  bars still need a verified runtime offset.
- Stock shot sound is unchanged, and an attached muzzle/barrel/magazine changes
  the shot or reload sound. Playback uses Windows `winmm` `PlaySoundW`; shot
  uses the placed `InitWpnRef` hook, reload uses the `R` key edge fallback.
- **F8**, **F3** reload and stock restore on the live game.
- **F9** shows a readable on-screen line, changes stats/model/sound on the
  first press, and survives the game overlay (rebind if F9 is consumed).
- **F10** writes the block to `logs\bolt-on.log`, shows `Stats: <gun> -> log`,
  matches real database guns and minimum raw damage, and is not consumed by
  the overlay.
- **Settings `[keys]`**: edit a key in `settings.ini`, press F3, confirm it
  works and that F8 keeps comments; check an old install with only
  `bolt-on-keys.ini` still works.
- **Optional extras**: set `photo_mode` and `loadout_card` to `1` one at a
  time, confirm the matching button and label appear and work in the live F1
  window, then set back to `0`, press F3 and confirm they disappear and keys do
  nothing (including closing an open photo view cleanly).
- **Loadout card**: confirm the button and **L** in the live window, PNG path
  under `screenshots\bolt-on\loadout-<gun-name>_<timestamp>.png`, notice and
  log line, readable card at 1280×720 for a stock and fitted gun, and no
  loadout/settings change. The card uses the offscreen bounds-based renderer.
- **Laser**: see the laser test list below (beam visibility, dot landing,
  cleanup, night/day visibility).
- **Optics**: see the optics test list below (zoom amount, stock return, hip
  and vehicle unchanged, cutscene, LarpCity FOV setting, `camera=true` log).
- **Self-check and box dump**: live `attach_pose` matrix readback, game
  executable version read, 54-part spawn/free walk, and `LookupModelByKey`
  model index/handle results.
- **Side-by-side compare, photo mode and card** in the live window: two-gun
  layout, source buttons, C/Esc keys, Photo button/P key, drag/wheel framing,
  B backgrounds, hint line out of saved PNGs, files under
  `screenshots\bolt-on\`.
- Real file permissions, antivirus or SmartScreen behaviour on that PC.
- `doctor.ps1` and `test-install.ps1` cover a fake folder on Windows CI, but
  only a real install proves the actual game folder.

## Plugin and file paths

Bolt-On is a drop-in plugin for **BBC-mods** (<https://github.com/fxceless/bbc-mods>,
GPL-3.0-or-later). BBC-mods is the universal loader for stock LarpCity v1.2.2
through v1.3.x (NVIDIA and AMD). It installs `bin\xinput1_4.dll` and
`bin\bbc_mods.dll`, never replaces `larp.exe`, and scans drop-in plugin DLLs.

`<Larp>` is the folder that holds `bin\larp.exe` and `mods.ini`.

| File or folder | Exact path | Purpose |
| --- | --- | --- |
| BBC-mods loader | `<Larp>\bin\xinput1_4.dll` | Forwards XInput and catches the title start |
| BBC-mods SDK and Mod Settings | `<Larp>\bin\bbc_mods.dll` | `bbc_sdk_*` exports and pause-menu Mod Settings |
| Bolt-On plugin DLL | `<Larp>\bin\mods\BoltOn.dll` | Exports `bbc_mod_init`; scanned from `bin\mods\*.dll` |
| Bolt-On plugin DLL (user drop) | `<Larp>\mods\BoltOn.dll` | Optional alternate spot; BBC-mods scans `mods\*.dll` first |
| Loadout | `<Larp>\mods\BoltOn\config.toml` | Active loadout for set 0, "Config file" |
| Keybinds | `<Larp>\mods\BoltOn\settings.ini` `[keys]` | Main keybinds plus optional `stand_in_model` |
| Keybinds fallback | `<Larp>\mods\BoltOn\bolt-on-keys.ini` | Read only for actions missing from `[keys]` |
| Base sounds | `<Larp>\mods\BoltOn\assets\sounds\base\` | One `shot.wav` and one `reload.wav`; recipe fallback |
| Recorded clips | `<Larp>\mods\BoltOn\assets\*.wav`, `assets\reloads\`, `assets\attachment_sounds\` | 54 shot, 53 reload, 863 variant clips; indexed lazily |
| Optional extra sounds | `<Larp>\mods\BoltOn\SideArmSounds\` and `PistolReloads\` | Valid WAVs override recipe fallbacks |
| Optional gun models | `<Larp>\mods\BoltOn\assets\models\guns\` | Not installed; optional `carbine.glb`, `rifle.glb`, `marksman.glb`, `index.json` |
| Mod settings | `<Larp>\mods.ini` | BBC-mods saves the Bolt-On switches here |
| Logs | `<Larp>\logs\bbc-mods.log` and `<Larp>\logs\bolt-on.log` | Plugin lines and a copy of the Bolt-On lines |

`BOLT_ON_ROOT` overrides the data folder, `BOLT_ON_KEYS` overrides the fallback
`bolt-on-keys.ini`, and `BOLT_ON_LOG` overrides the Bolt-On log path.

`BoltOn.dll` is a Rust `cdylib` built with PowerShell on Windows. It exports
`pub extern "C" fn bbc_mod_init(base: usize, tls_index: u32)`. `base` is the
mapped title image (`0x140000000` on stock build 1.0.2.1); `tls_index` is the
title TLS index. The entry never unwinds across the C boundary; a second call
does nothing. It resolves `bbc_mods.dll` with `GetModuleHandleA` and
`GetProcAddress`, needs SDK version 1 and these exports: `bbc_sdk_version() -> u32`
(must return 1), `bbc_sdk_log(ptr, len)` and
`bbc_sdk_register_switch(group, key, label, help, get, set)`. If the DLL or SDK
is missing, it writes one line to `logs\bolt-on.log` and stays idle. Detours
use Bolt-On's own checked iced-x86 planner, not `bbc_sdk_detour`.

Credit: BBC-mods by fxceless. The Bolt-On plugin and contract are
GPL-3.0-or-later. Native names and the guarded-call method come from RhaiHook by
itimoreo (<https://github.com/itimoreo/rhaihook>, GPL-3.0-or-later);
[NATIVE-GAPS.md](NATIVE-GAPS.md) records which names exist and which do not.

### Mod Settings tab

The plugin registers a `Bolt-On` tab in the pause-menu Mod Settings screen.
BBC-mods saves state switches in `<Larp>\mods.ini` and applies them live.

| `mods.ini` key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `bolt_on.attachments` | switch | 1 | Apply slots and weapon stats; off restores applied weapons |
| `bolt_on.spawn_parts` | switch | 1 | One `CObject` per fitted part follows the gun; off frees all parts |
| `bolt_on.sounds` | switch | 1 | Play shot and reload WAVs |
| `bolt_on.keybinds` | switch | 1 | Use `settings.ini` `[keys]` (fallback `bolt-on-keys.ini`) |
| `bolt_on.set_config` | switch | 1 | Active set: `config.toml` |
| `bolt_on.set_stock` | switch | 0 | Active set: Stock |
| `bolt_on.set_quiet` | switch | 0 | Active set: Quiet rifle |
| `bolt_on.set_long_range` | switch | 0 | Active set: Long-range rifle |
| `bolt_on.open_editor` | momentary | 0 | Open the editor; reads back off and queues one open |
| `bolt_on.run_selfcheck` | momentary | 0 | Start the 54-part self-check |
| `bolt_on.stop_selfcheck` | momentary | 0 | Stop a self-check safely |
| `bolt_on.dump_model_boxes` | momentary | 0 | Dump all catalog and sound.rs gun model boxes |
| `bolt_on.stop_model_box_dump` | momentary | 0 | Stop a box dump safely |

There are 17 switches in all: five momentary self-check/box-dump/editor controls,
four editor fallback controls (next slot, next part, stage part, remove part),
and eight state switches. The four set switches are mutually exclusive; turning
the active set off keeps it active. The eight state switches survive a restart.

To open the editor: pause, open **Mod Settings > Bolt-On**, turn on **Open
attachment editor** (or press **F1**), choose a slot and part (mouse, Up/Down,
Left/Right, 1–9/0, Enter/Backspace), and close with **Esc**. Each pick writes
`mods\BoltOn\config.toml` at once and switches to Config file. The panel is a
topmost dark Win32/GDI window owned by `BoltOn.dll`; the game renderer has no
draw callback in BBC-mods SDK v1. If the window cannot be created, the plugin
logs the reason and the game keeps running; the four Mod Settings fallback
controls remain. The centre side view comes from the real gun box from
`LookupModelByKey`; the panel header and log say the game renderer is not
reachable from Mod Settings. The panel loads config and the held gun box when
it opens. Photo mode and the loadout card use an offscreen 1280×720 PNG renderer
in the same side-view style; saved pictures have no hint line, buttons or window
frame. The loadout card is read-only and logs
`editor: Saved loadout card: <path>`.

## Hooks and the scan

The verified RVAs and entry bytes come from BBC-mods' build 1.0.2.1 table in
`mods/chainsaw/src/rva.rs` (stock LarpCity v1.2.2–v1.3.x, NVIDIA and AMD).
They turn on in this order, one plain log line each:

| Order | Hook | RVA | Checked bytes | What it does |
| --- | --- | --- | --- | --- |
| 1 | `WeaponStatWriter` (`SetCurrentPedWeapon`) | `+0x04AA_2E50` | `41 57 41 56 56 57 55 53 48 83` | Records equipped weapon and wakes the worker |
| 2 | `WeaponSpecLookup` (`FindWeaponSpec`) | `+0x011F_FE60` | `48 83 EC 28 E8 27 19 E8 FE 48` | Records the last weapon spec pointer |
| 3 | `ShotEvent` (`InitWpnRef`) | `+0x050E_1440` | `56 57 48 83 EC 28 C5 F8 57 C0` | Raises the shot event bit after the original call |
| 4 | `ReloadEvent` | none | none | No verified reload function exists; logs the reason and keeps the R-key fallback |
| 5 | `GunModelSwap` (`LookupModelByKey`) | `+0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | Captures model info and reads real `m_bbMin`/`m_bbMax` |

Before a detour: bytes are checked against the pattern (mismatch logs one line
and places no patch); iced-x86 decodes complete instructions until at least the
pattern length and 5 bytes are covered; short and near branches are relocated
by the block encoder, and a branch into the middle of a moved instruction
aborts the scan; a slot within ±2 GB is allocated, other threads are frozen
with `CreateToolhelp32Snapshot`/`SuspendThread`, any thread stopped in the
replaced bytes is moved to the matching relocated instruction, the page is made
writable, the jump is written, protection is restored, the instruction cache is
flushed and threads resume. Example lines:
`Bolt-On: weapon-stat writer hook placed at WeaponStatWriter (+0x4AA2E50): 12 bytes moved, 0 branch(es) relocated`
and `... scan failed: instruction at +0x8 is incomplete ...; no patch placed, game keeps running`.
No patch is placed on a mismatch or scan failure.

## In game

Checked on 15 December 2026. No game was started and no game file was changed;
the test suite uses a fake game image and fake host.

- **Editor and compare:** the editor opens from Mod Settings or F1, shows the
  held gun from the real gun box and fits parts from shared stock-model boxes.
  Keys: Up/Down slot, Left/Right part, Enter stage, Backspace remove, C compare,
  Esc close. Each stage or remove writes `config.toml` and makes the config set
  active. Compare shows Stock on the left and Current build on the right by
  default; each side has Stock, Current build and Last compared buttons. Both
  sides draw fitted models at one shared scale, list fitted part names and show
  Damage, Accuracy, Handling, Range out of 10 plus raw damage per shot and the
  change in the middle column. **C**, **Back** or **Esc** returns unchanged.
  Preview: [compare](preview/editor-compare-1280x720.png). `preview/editor-window-1280x720.png`
  is the offscreen test screenshot of the editor layout.
- **Photo mode** (`photo_mode = 1`, off by default): **P** or **Photo** hides
  panels and shows the gun on a clean background. Drag or arrows move it;
  mouse wheel or +/- zoom; **B** cycles plain dark, plain light and editor
  backdrop. **Enter**/**S** saves a 1280×720 PNG to
  `<Larp>\screenshots\bolt-on\<gun-name>_<UTC timestamp>.png` (second save in
  the same second gets `-2`). The PNG is rendered offscreen with no hint line,
  buttons or window frame. **Esc**/**P** returns unchanged. It has no touch
  input; use drag/wheel or keys.
- **Loadout card** (`loadout_card = 1`, off by default): **L** or **Loadout
  Card** writes `<Larp>\screenshots\bolt-on\loadout-<gun-name>_<UTC timestamp>.png`
  (same-second `-2` suffix). A notice and `editor: Saved loadout card: <path>`
  show the path. The card has a header (gun name, family, stock/part count), a
  gun side-view panel, a fitted parts list and a stats panel with the four bars,
  raw damage, change from stock and plan changes (damage, recoil, spread,
  range, ADS, noise, move, zoom and so on), plus a small `BOLT-ON` mark and no
  URLs, buttons or frames. A stock gun says `STOCK BUILD`. It changes no
  loadout, config or settings. Preview: [loadout card](preview/loadout-card-1280x720.png).
- **Loadout planning and fit rules:** the plugin reads `config.toml` (or the
  selected set), checks the same 10 slots, 62 items, conflicts and gun families
  as the HTML editor, and logs the plan. Every gun family accepts the same parts
  in each slot that the editor allows.
- **Part fit uses game models as recipes:** each fitted part takes one or more
  game models from `config-attachment-models.toml` (a single name is a one-row
  recipe; recipes use `offset`, `rotation`, `scale` and `tint` per model, up to
  6 models). The recipe is placed relative to the slot bone, fitted from the
  combined model boxes and the real gun box from `LookupModelByKey`, and rotated
  with the bone. Each slot clamps uniform scale to a safe per-slot range. Tint
  is stored/drawn in the editor preview; runtime tint is a safe no-op. With no
  verified `attach:<slot>` node the part uses the box edge and logs the fallback.
  The engine has no path-based mesh loader; the high-detail GLBs are offline
  viewer/icon assets and are never used as in-game fit bounds. See
  [PART-MODELS.md](PART-MODELS.md) for every recipe model and fit limit.
- **Startup model coverage:** every non-stock part is resolved once at startup
  and after F3. Each logs
  `part model: <slot> <item> -> <first model> 0x<key> (<table|closest game geometry>)`;
  the summary is `attachment coverage: 54 of 54 parts have a game model; 0 use code shape fallback`.
  All 88 shipped recipe models come from the 76-name catalog (61 distinct game
  models), in 20 composite recipes plus 33 single-model rows, with no same-slot
  collisions. Composite recipes (20 parts, 55 models): barrels `long`, `short`,
  `heavy`, `light`, `match` compose a tube, muzzle collar and rail piece; stocks
  `heavy`, `light`, `folding`, `riser`, `skeleton` compose grip and skin/rail
  pieces; `underbarrel.bipod` is two mirrored vertical posts and
  `underbarrel.laser` is a light body plus lens plate; `magazine.drum` is four
  stacked `w_at_ar_mag_02a` pieces and `magazine.belt` is a wide box plus two
  fanned `w_at_ar_mag_03b` blocks; all six charms are two-piece hanging chains.
  Single-model rows (33 parts): all 6 muzzle parts, all 9 optics,
  `underbarrel.angled`, `underbarrel.vertical`, `underbarrel.flashlight`,
  `underbarrel.sling` (strap-like `w_at_ar_magpull_01`),
  `magazine.extended/quickdraw/taped`, all 5 ammo parts and the 6 paint rows.
  `docs/PART-MODELS.md` lists every model, key, offset, rotation, scale, tint
  and appearance. Edit any row in `config-attachment-models.toml` and press F3.
  An empty row logs `part <name>: no game model (code shape <kind>)`.
- **Spawned part objects:** one `CObject` per recipe model (one for a
  single-model part, up to 6 for a recipe) is created with the checked BBC-mods
  `CObj*` calls using each row's game model key and tracked under its part. Only
  a part with a missing catalog/key uses the gun's own `LookupModelByKey` key or
  `stand_in_model` in `settings.ini` `[keys]` (or fallback). Each object is
  moved with `SetEntityMatrixFast` and freed with `QueueDestroyObject` on part
  change, path off, shutdown or unequip; a failed recipe spawn frees earlier
  models at once. The 16-byte `EntityRef16` is resolved by an inverse of
  `EntityToRef16` derived at runtime with iced-x86. Logs include
  `handle: pool <addr> stride <n> mask <n>` once, `attach: matrix <ok|odd>`,
  `attach: spawned <part> model <key> (<model name>)`, `attach: missing <call>`;
  a failed check logs `handle: path off` once and keeps running.
- **Self-check and box dump:** see the first-run section. F5 restores the
  loadout exactly, checks the no-attachment gun spawns no extra objects, the
  held gun model is untouched, part coordinates follow a gun move and stay put
  after one shot, and the attached-gun sound call works without changing the
  stock sound path. It has a 54-part cap, 120-second cap and second-run guard.
  F7 writes JSON and a readable `.txt` copy.
- **Stream override (optional, off by default):** put a cooked `.zdr` in
  `<Larp>\mods\BoltOn\stream\`, named after the stock model it replaces (for
  example `w_at_pi_suppressor_01.zdr`), and set in `config.toml`:

  ```toml
  [stream_overrides]
  enabled = true
  models = ["w_at_pi_suppressor_01"]
  ```

  Restart and look for `stream override: hook placed at +0x258E220` and
  `stream override: bound 1 replacement file(s) to RawStreamer`. On mismatch:
  `stream override hook scan failed ... override disabled only, mod keeps running`.
  F5 adds `stream override: installed=... file=... will_use=...` lines. A
  replaced stock model changes every object using it, on every gun; no game file
  is written. See [STREAM-OVERRIDE.md](STREAM-OVERRIDE.md) and
  `tools/make-donor-part.ps1`.
- **HTML editor:** `tools/bolt-on-gui/bolt-on-3d.html` and
  `tools/bolt-on-gui/bolt-on-editor.html` open from disk with no game and export
  `config.toml` for `mods\BoltOn\config.toml`. The in-game editor writes
  `config.toml` itself and needs no browser.
- **Model loading findings (game 1.0.2.1):** no game executable/RPF9 archives
  were present here; addresses and byte patterns are the verified BBC-mods
  1.0.2.1 tables (`mods/chainsaw/src/rva.rs`, `mods/intimacy/src/rva.rs`) and
  earlier read-only notes. No game file was edited.

  | Routine | RVA | Entry bytes (first 10) | What it does |
  | --- | --- | --- | --- |
  | `LookupModelByKey` | `0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | 64-bit key to model index and `CBaseModelInfo*` |
  | `CModelRequest::Request` | `0x016F_74F0` | `56 57 53 48 83 EC 60 48 89 D3` | Stage 1: mounts `.ityp` by key |
  | `CModelRequest::HasLoaded` | `0x0207_8B00` | `0F B6 41 14 83 F8 01 75 09 48` | Stage 1 readiness |
  | `strModelRequest::Request` | `0x007A_0F90` | `41 57 41 56 41 55 41 54 56 57` | Stage 2: streams cooked `.zft` by model index |
  | `strModelRequest::IsRequested` | `0x0530_80E0` | `0F B7 01 A9 FF 3F 00 00 0F 85` | Stage 2 request state |
  | `CModelInfo::HasLoaded` | `0x04F1_6110` | `41 57 41 56 41 55 41 54` | Resident check |
  | `CObjDataInit` | `0x0068_DE80` | `56 57 53 48 83 EC 20 C5 FA 10` | Initializes a `CObject` |
  | `CObjCreateSync` | `0x00BE_1DF0` | `41 57 41 56 56 57 55 53 48 81` | Creates the object |
  | `GameWorldAdd` | `0x0509_C0B0` | `48 83 EC 58 31 C0 44 88` | Adds the object to the world |
  | `SetEntityMatrixFast` | `0x0011_D0A0` | `C5 FC 10 02 C5 FC 10 4A 20 C5` | Moves an object |

  `CBaseModelInfo` bounds are at `+0x30` (bbMin) and `+0x40` (bbMax); the key is
  at `+0x60`. The BBC-mods loader only forwards XInput, patches the launcher IAT
  and jumps to title entry `0x056A_1EC8`; `bbc_mods.dll` loads DLLs and
  settings. Neither has a model, mesh, texture, archive or path-based asset
  routine. All model use goes through existing 64-bit keys into the cooked model
  table. RPF9 has no verified reader/writer. An external GLB cannot be rendered
  without editing a game file, which this mod does not do.

## Stats and part effects

Verified against public GTA VI 1.0.2.1 research (Kerosene,
`research/weapons/NOTES.md`, checked in game with assault rifle `298D4E30`):

- weapon definition lookup: RVA `0x0081790`, entry bytes
  `41 57 41 56 41 54 56 57 53 48 83 EC 28 85 C9 0F`
  (`CWeaponInfoManager`, weapon hash in `ecx`);
- `CWeaponInfo = [definition + 0x28]`;
- accuracy stats block = `[CWeaponInfo + 0x68]`;
- verified `f32` fields: `+0x24` `AccuracySpread` (spread; lower is tighter),
  `+0x50` `RecoilAccuracyMax` (bloom cap), `+0x54` `RecoilErrorTime` and
  `+0x58` `RecoilRecoveryRate` (kept at baseline), `+0x5C` bloom per shot.
  Writing `+0x24` and `+0x50` changes real spread and bloom; restoring puts
  the old values back.
- Raw damage chain from public Cheat Engine table `GTA6_VIctory_v2.0.CT`
  (FearLess Revolution thread 41660, post by `neoru_droid`, 2026-12-07):
  `CWeaponInfo = [definition + 0x28]`, weapon data block
  `[CWeaponInfo + 0x10]`, `+0x0B0` raw damage (`f32`), `+0x0B8` minimum raw
  damage (`f32`, written only when stock > 0). Bolt-On uses the same chain
  through the verified lookup, writes both fields scaled by the Damage bar
  factor, saves stock values per weapon id and restores them exactly.
- **Fields not found:** the four menu rows (Damage, Accuracy, Handling, Range
  out of 10) have no verified runtime address; they come from item-catalog stat
  rows. Checks of public tables `gta6_v6.10.CT` and `GTA6_VIctory_v2.0.CT`,
  Kerosene notes/`src/weaponmods.cpp`, VISE/letilav `docs/re-deep`
  (`CItemInfoManager` `.data:0x0A922F88`, `g_ItemDatabaseBase` `0x0AB83EC0`,
  meta pointer at `+0x10`), PSO schema `0x756e62e7`/`0x5b4e9b84`/`0x78a842ad`
  and web/GitHub searches found no public runtime offset. Bolt-On does not guess
  these offsets. Non-optic parts change the real accuracy block and raw damage
  in memory, so the gun behaves differently and deals scaled damage. The menu
  bars are modelled in the editor; the game's menu bars are not written until a
  verified offset or hook is found. Weapon range (`WeaponRanges`) is not
  written.
- **Part effects:** add to stock bars and clamp to 0-10. Raw damage scales by
  4% per Damage point and stays at least 1; `+0x0B0` and `+0x0B8` are written
  with that value. Optics, charm and paint have zero menu-bar effect. Optics
  drive camera zoom through `[optic_zoom]` below. Full field descriptions,
  override rules and the full 42-part built-in values are in
  [README.md](../README.md#settings). Stock parts (`.none`, `.standard`,
  `.irons`), optics, charm and paint have no menu-bar effect.
- **Laser stat mapping:** `laser.dbla` (dedicated `laser` slot, price 300,
  spread -5, move -1) maps to Accuracy +0.6 and Handling -0.1 bars; the real
  beam and dot are described under Laser. `laser.none` is stock and changes no
  stat.
- **Accuracy block scaling** for Accuracy-bar delta `d` clamped to -3..+3:
  `AccuracySpread × (1 - 0.08 * d)`, `RecoilAccuracyMax × (1 - 0.06 * d)`,
  bloom per shot × `(1 - 0.07 * d)`. Values stay finite and positive.
  `RecoilErrorTime` and `RecoilRecoveryRate` are written back at read baseline.
- **Restore and no double-apply:** the runtime keeps one stock baseline per
  weapon id (`baselines`) and the host keeps saved accuracy/raw-damage values
  (`saved_weapon`). Every apply builds from the stock baseline. Stock values are
  restored exactly when a part comes off (loadout/F3), F8 or
  `mod_enabled = 0`, the gun is not allowed, the held gun changes, or F3 reloads.
- **F10 stats readout:** with mod on and an allowed gun held, F10 writes one
  block to `logs\bolt-on.log` and shows `Stats: <gun> -> log`. The four menu
  stats use the same `apply_effect` calculation as the editor panel; stock
  values come from the weapon database (Hillinger Heathen, Kozlov KZ-59, Duke
  556). The build line lists every slot in editor order with fitted part name
  or `empty`; parts that do not fit the family are left out. `Min raw damage`
  uses the game baseline and same scaling; `0.00` means no separate minimum;
  `optic zoom` shows the fitted optic's zoom or `none`. Example for Hillinger
  Heathen with suppressor, long barrel, scope 4x and hollow point ammo:

  ```text
  stats readout: Hillinger Heathen
  build: Muzzle=Suppressor | Barrel=Long barrel | Optic=Scope 4x | Underbarrel=empty | Laser=empty | Magazine=empty | Stock=empty | Ammo=Hollow point | Charm=empty | Paint=empty
  menu stats (0-10):
    Damage: stock 5.00, fitted 5.70, diff +0.70
    Accuracy: stock 6.20, fitted 7.00, diff +0.80
    Handling: stock 5.80, fitted 4.30, diff -1.50
    Range: stock 6.20, fitted 6.40, diff +0.20
  raw damage per shot:
    Raw damage: stock 30.00, fitted 30.84, diff +0.84
    Min raw damage: stock 15.00, fitted 15.42, diff +0.42
  optic zoom: 4.00
  ```

  Unknown gun: `stats readout: "Unknown Test Gun" is not in the weapon database; no stats logged`.
  Mod off, no gun or not allowed: quiet no-op. F10 does no work unless pressed.
- **Editor panel:** shows Damage, Accuracy, Handling and Range bars out of 10
  plus raw damage per shot (one decimal). The fitted values are current; the
  hovered/focused part previews with a brighter segment and visible `+`/`-`
  beside each stat. Optics preview no menu-bar change; laser shows its Accuracy
  and Handling preview. Compare shows the same five rows on both sides with the
  same calculation; the middle column shows the change (`+`/`-` to one decimal,
  `0.0` when equal).
- **Stock baselines:** Hillinger Heathen `5.0 / 6.2 / 5.8 / 6.2`, raw `30.0`;
  Kozlov KZ-59 `5.4 / 5.2 / 5.2 / 6.5`, raw `20.0`; Duke 556
  `5.0 / 6.0 / 5.8 / 6.2`, raw `25.0`. Other guns use a family placeholder
  (5/5/5/5, raw 25) for display until their catalog entry is added; the runtime
  accuracy write still uses the real block from memory.

## Optics

Bolt-On reads and writes the verified `CWeaponInfo` accuracy block
(`[CWeaponInfo + 0x68]`) and weapon data block (`[CWeaponInfo + 0x10]`) above.
No verified GTA VI 1.0.2.1 `CWeaponInfo` zoom, aimed-FOV, sight-picture or
reticle field was found in Kerosene notes/`src/weaponmods.cpp`, VISE
`inventory-weapons-combat-1.0.2.1.md`/`cam-hud-streaming-1.0.2.1.md`, the
public `GTA6_VIctory_v2.0.CT` table or web/GitHub searches. GTA V offsets
(`CameraFov 0x2FC`, `FirstPersonAimFovMin 0x300`, `FirstPersonAimFovMax 0x304`,
`FirstPersonScopeFov 0x308`, `FirstPersonScopeAttachmentFov 0x30C`,
`ZoomFactorForAccurateMode 0x410`) are a different layout and are not used. The
menu `zoom` stat (`stats[10]`) is not written to `CWeaponInfo`; no verified
runtime field exists. It is used as the optic's zoom for the camera hook.

BBC-mods exposes model, entity and detour calls, not a camera, FOV, render,
Present or DXGI hook. Bolt-On places a checked detour through the BBC-mods
detour call. Public research has a verified camera frame hook: LarpCity
`crates/larp-hle/src/fov.rs` viewport call site `0x04A2_4896`
(`call 0x140874E80`), camera frame vertical FOV at `+0x50` (normal ~50° third
person, ~54° first person, ~35° aiming, ~20° scope); ReVIctory
`crates/victory-loader/src/camera_hook.rs` camera viewport builder RVA
`0x04A2_47E0`, prologue `41 56 56 57 53`, called with
`(cam_frame, cam_mgr, viewport)`, frame FOV at `+0x50`. Bolt-On checks those
bytes and hooks the prologue, narrowing the local camera frame's FOV before the
original viewport builder runs. The title's camera frame is not written, so the
change does not compound and stock returns when the optic is removed or mod is
off.

All 9 add-on optics are single-model rows in `config-attachment-models.toml`:
`optic.reddot` `w_at_optic_dot_01`; `optic.holo` `w_at_optic_holo_01`;
`optic.prism2x` `w_at_optic_scope_01`; `optic.scope4x`
`w_at_optic_scopeinner_01`; `optic.scope8x` `w_at_optic_scope_02`;
`optic.thermal` `w_at_optic_scope_03`; `optic.nightvision`
`w_at_optic_scope_04`; `optic.canted` `w_at_optic_dot_02`; `optic.micro`
`w_at_optic_dot_03`. No separate lens, sight-window or reticle model name
exists in the catalog; the game's reticle and sight picture are not replaced.
The optic housing is the real game model on the top rail.

When the mod is on, an optic is fitted and the game is aiming, the camera FOV
is narrowed by the optic's zoom. The game's own aimed FOV is the trigger:
hip/cutscene FOV above 42° vertical is left alone; aimed range is 5–42°. Zoomed
FOV never goes below 6° and is never widened. Values in `config.toml`:

```toml
[optic_zoom]
"optic.irons" = 1.0
"optic.reddot" = 1.2
"optic.holo" = 1.4
"optic.prism2x" = 2.0
"optic.scope4x" = 4.0
"optic.scope8x" = 8.0
"optic.thermal" = 3.0
"optic.nightvision" = 1.6
"optic.canted" = 1.0
"optic.micro" = 1.1
```

Values clamp to 1.0–8.0; 1.0 leaves FOV unchanged. Edit and press F3 or
restart. The same values are in `tools/bolt-on-gui/catalogue.json` and the
generated `catalogue.rs`; `[optic_zoom]` overrides the catalogue for the
selected optic. Example aimed FOV from native 35°: irons/canted 35.0°; micro
(1.1) 31.8°; reddot (1.2) 29.2°; holo (1.4) 25.0°; nightvision (1.6) 21.9°;
prism2x (2.0) 17.5°; thermal (3.0) 11.7°; scope4x (4.0) 8.8°; scope8x (8.0)
6.0° floor. Real native aimed FOV varies by weapon/sight; the hook reads the
current FOV each frame. If the game's own aimed FOV is already low (for example
a native scope around 20°), the 6° floor limits effective zoom.

Restore: removing the optic or choosing `optic.irons` sets live zoom to 1.0;
F8 off, attachments off, gun not allowed, gun change, F3 reload and shutdown
set live zoom to 1.0; the hook only changes the per-frame camera frame copy, so
the next frame is stock even before the worker resets it.

**Limits:** no reticle/sight-picture texture overlay (no verified render/HUD/
draw/Present/DXGI hook, no separate reticle/lens model; guns use the game
reticle; a live reticle editor would need a verified render hook or native
texture/material swap — see [ROADMAP.md](ROADMAP.md)). No change to weapon aim
cone, sensitivity or bullet direction (camera hook changes rendered FOV only).
No per-weapon native zoom write (game aimed FOV is read; optic zoom multiplies
that view). Cutscene/non-gameplay FOV: any FOV in 5–42° is treated as aimed;
a cutscene with an optic fitted can zoom; a future hook should read player aim
or camera director state. LarpCity FOV setting: LarpCity's own hook widens the
viewport call inside the same function, so a wider LarpCity FOV can widen part
of Bolt-On's zoom; default LarpCity FOV leaves zoom unchanged.

## Laser

Checked on 16 December 2026; no live session was run here. The BBC-mods host
path can spawn and move game `CObject` entities: `strModelRequest::Request` /
`CModelRequest::Request` and `HasLoaded` stage the model, `CObjDataInit`,
`CObjCreateSync` and `CObjAddWorldSync` create/place it, and
`SetEntityMatrixFast` moves it. Bolt-On already uses this for fitted attachment
parts (`attach_spawn`, `attach_update`, `attach_free`) and checks every call.
Not found in the permitted hooks/BBC-mods table: no render/Present/DXGI/camera
draw hook, no verified material/emissive/tint/decal/light/particle call, no
verified muzzle bone or direct beam primitive. Available: held gun entity pose
(`weapon_pose`, through the current weapon entity) and a synchronous
`WorldProbe` raycast on 1.0.2.1: constructor `0x051A_E520`, get probe
`0x04FE_BB80`, set start/end `0x051A_E4B0`, set results `0x04F6_5500`, submit
`0x0141_ABE0`, flags `0x2084` (map and props), type flags `0x0040_0000`.
These constants come from BBC-mods' checked table; every call is entry-byte
checked and the real-image result still needs a live test.

The `laser` slot fits `smg`, `rifle`, `sniper` and `lmg` guns with
`laser.none` (stock) and `laser.dbla` (price 300, effect spread -5 and move -1,
tag `beam`; Accuracy +0.6, Handling -0.1 bars). It is in `config.toml`,
`config-attachment-models.toml`, the F1 editor, the parts catalogue and the
offline viewer.

When `laser.dbla` is fitted and mod is on:

1. Runtime spawns two real world entities: a thin beam from an elongated
   `w_at_sr_suppressor_01` (fallback box 0.205 × 0.042 × 0.042 m, scaled to
   0.012 m thickness) and a dot from `w_at_pi_muzzle_03` (fallback box
   0.040 × 0.028 × 0.028 m, scaled to 0.05 m diameter).
2. Beam starts at held gun pose plus fitted laser placement anchor plus 0.04 m
   forward. Direction is the gun pose local right axis (the barrel axis used by
   fitted parts).
3. Every tick the entities follow the gun as the player moves and aims. Every
   50 ms, or when start/direction moves, a `WorldProbe` ray runs from start to
   60 m. A finite hit clamps beam length to 0.2–60 m and puts the dot at the hit
   point. Without a hit, or when the probe call is unavailable, the beam is
   25 m long and the dot sits at 25 m. A missing/disabled probe logs one warning
   and stops probing; it never guesses.
4. The laser is freed on laser removal, gun change, F8 off, spawn-parts off,
   editor fallback/fit failure and shutdown. With no laser part, nothing spawns.

`w_at_sr_suppressor_01` and `w_at_pi_muzzle_03` are existing game models the mod
already requests. If a model cannot load, spawning retries every 500 ms and the
failure is logged; no code-shape fallback is drawn.

**Limits:** beam and dot are plain spawned game-model entities. There is no
verified emissive/colour call, so the beam is a very thin dark/grey model, not a
red glowing light; tint fields in model config are stored for the editor and
are a safe no-op in game. No light, decal, particle or lens flare. The dot is a
small model, not a surface decal, and only hits map and props at most 60 m away
(25 m fallback). The start point comes from the gun entity matrix and fitted
laser placement anchor, not a verified muzzle or laser-unit bone. The
`WorldProbe` constants are checked against the fake image and copied from
BBC-mods' table, but a live call was not available here.

**Real PC test needed:** fit `laser.dbla` on an SMG, rifle, sniper or LMG with
**Spawn attachment objects** on; confirm a thin beam and dot appear and follow
movement/aim. Check beam length/dot against a near and far wall; check the log
for `laser: beam ... spawned` and `laser: raycast unavailable` warnings. Remove
the laser, switch guns, press F8 off, turn spawn parts off and close the game;
confirm no beam or dot remains and no extra objects spawn with no laser fitted.
Check whether the plain beam is visible enough at night and in daylight; if not,
the missing piece is a verified tint/emissive call or a custom beam model, not a
different spawn path.

**Model credit:** `assets/models/laser.dbla.glb` is an optimised copy of the
`underbarrel.laser.glb` derivative made from **Steiner DBLA-II Tactical Laser**
by **Igor Pakov**, **CC-BY**,
<https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7>. The beam and
dot are spawned by the mod from game models, not the Sketchfab model. Credits:
[CREDITS.md](../CREDITS.md) and [ASSET-CREDITS.md](ASSET-CREDITS.md).

## Sounds

The plugin has two sound sources. Real recorded clips ship in `sound-clips/` and
install under `assets/` in the same layout: 54 shot clips at root, 53 reload
clips in `reloads/`, and 863 attachment variants in `attachment_sounds/` (618
shot variants across 58 guns, 245 magazine variants across 49 guns). All are
mono 16-bit PCM at a content-optimized sample rate: 22,050 Hz for proven-dull
variants, 32,000 Hz otherwise, or 44,100 Hz where the top end needs full band.
Startup scans filenames only and logs one line per gun with its clip names and
variant count; it does not read clip bytes. When a fitted part is attached or
swapped, the runtime resolves and preloads that part's shot and reload clips
once, logging `sound preload: preloaded <n> clip(s) for fitted parts: ...`.
The process cache in `audio.rs` holds at most **8 MiB (8,388,608 bytes)** of WAV
bytes with least-recently-used eviction; each eviction logs `sound cache: evicted <clip> (<bytes> bytes) ...`.
Steady warm ticks allocate nothing. The fake-host test loading and playing all
970 clips measured a worst clip tick of **345.75 µs** and average **35.94 µs**
(16 ms budget), with 8,369,282 of 8,388,608 bytes held (51 entries, 919
evictions, 970 disk reads). No runtime pitch/gain transform was added (0 tick
cost).

All 970 clips are mono 16-bit PCM. Each clip is trimmed of edge silence at -20 dB
below its peak, keeps 2 ms leading pad, and gets a 5 ms linear tail fade after
the last audible frame. Stock shot/reload clips normalize to peak 16384 (-6.02
dBFS, half scale) and are not changed by the loudness pass. Attachment variants
are gain-matched to the stock clip for the same gun: non-suppressor shot clips
within 1 dB, brakes 1 to 2 dB louder, suppressors/oil cans 8 to 14 dB quieter,
magazine reloads within 1 dB of stock reload; peaks stay at or below -1 dBFS
with no clipping. The trim pass cut the recorded bank from 100,338,114 to
79,620,140 unpacked bytes (79.3%). The content pass lowers rate only where safe:
dull variants (`suppressor`, `oilcan`, `long-barrel`, `heavy-barrel`) with at
most 0.05% energy above 10 kHz drop to 22,050 Hz (215 clips; selected clips
have under 0.04% above 11,025 Hz); any clip with more than 0.50% energy above
15 kHz stays at 44,100 Hz (85 clips); all others use 32,000 Hz (670 clips;
windowed-sinc low-pass at 0.97 of new Nyquist). Only those four dull families
may go below 32,000 Hz. Resampled clips are re-trimmed and re-normalized to
16384, then `python3 tools/sound_audit.py --fix` applies per-part targets. Raw
recorded bytes drop from 79,620,140 to **59,454,748** bytes (saved
**20,165,392 bytes, 25.3%**). `sound-clips/SOUND-AUDIT.md` has the current size
table, rate distribution and largest clips.

Duplicate and pitch/gain checks found no safe merges: all 970 clips have unique
SHA-256 PCM hashes; an equal-rate, equal-frame near-identical scan at 8 int16
LSB tolerance found 0 groups. The five base-less fallback guns use a small pitch
offset, but their variants are not pure pitch/gain copies of the fallback
base's variants (8.7–30% residual error), so no clip was merged and no runtime
pitch/gain transform was added (0 bytes saved, 0 tick cost).

A gun with no attachments, or only optic/cosmetic parts, keeps the game's own
shot and reload sounds; the mod plays nothing. When a fitted muzzle, barrel or
magazine part with a sound recipe changes the sound, the plugin identifies the
held gun at runtime and picks that gun's variant clip for the fitted part. Every
gun that supports a sound-changing slot (58 of 59; Coil Shocker supports none)
has a clip for every part in that slot, so no supported loadout uses a recipe
fallback. If the gun cannot be matched or a clip is missing, the safe fallback
is the recipe WAVs below.

The runtime gets the current weapon entity from `GetCurWpnEnt` and matches the
gun to one of the 59 ids in `assets/guns/guns.json` using the game display name
(including `[gun_ids]` in `config.toml`), the model key, or exact weapon hash.
A model key shared by more than one variant is never guessed; the mod keeps the
recipe fallback. Each gun change logs once
`sound clip: matched <game name> -> <gun id>`, or
`sound clip: no gun match for "<game name>", using recipes`. A hand-written
`gun = "<id>"` line in `config.toml` overrides. Startup logs 58 guns with a
clip, 1 without (Coil Shocker) and any failed matches. `[gun_ids]` maps all 59
list names to ids, so clips work before runtime matching. Five guns with no own
base recording (`Arras Flasher`, `Pistol*`, `Assault Rifle*`, `Shotgun*`,
`Arras Bullhead`) use a class-equivalent base with a small pitch offset;
`sound-clips/SOUND-AUDIT.md` lists them and why their own base clips cannot be
filled.

The recipe fallback ships two base WAVs: `assets/sounds/base/shot.wav` (0.25 s,
22.05 kHz mono 16-bit) and `assets/sounds/base/reload.wav` (0.10 s, 22.05 kHz
mono 16-bit). At load time Rust builds one plain 16-bit PCM WAV per attachment
case into `assets/sounds/generated/`; base files are never changed. No AI, new
recording or extra crate. Every shot recipe is three layers added together:
body (base shot filtered, long barrel pitched), action (base shot's first 35 ms
click band, own level; stays audible when body is filtered down), and signature
(one unique element: gas hiss, narrow peak, echo, slap, snap, tick, thump, or
magazine clunk/tick/drum rattle). Magazine recipes start from `reload.wav`:
reload is the body, then heavy low clunk, small part tick and drum rattle. Every
generated sound normalizes within **2 LU of the base shot** (K-weighted, mono),
stays at or below **-1 dBFS peak** with a soft limiter, gets a **10 ms cosine
fade** and is written without clipping. The table is `SOUND_TABLE` in
`native/bolt-on-mod/src/sound.rs`.

### Recipes and filter chain

The filter chain runs on the body, then action click, then signature. "2 poles"
means two passes of the one-pole filter. High-pass removes lows; low-pass
removes highs; high lift adds a filtered copy of highs at the listed dB.

| Part | Case | Length | Filter chain on the body | Action click | Signature layer | Plain words |
| --- | --- | --- | --- | --- | --- | --- |
| `muzzle.suppressor` | `suppressed` | 0.40 s | low-pass 700 Hz, 2 poles, body -5 dB | -14 dB | gas hiss 2.5–6 kHz, -30 dBFS, 0.11 s decay | Dull low thump, kept action click, very low gas hiss; short 0.4 s tail. |
| `muzzle.oilcan` | `oilcan` | 0.40 s | low-pass 700 Hz, 2 poles, body -5 dB | -14 dB | hiss 2.5–6 kHz at -27 dBFS; narrow 1.2 kHz peak -2 dBFS, 25 ms; echoes 35 ms (0.20), 70 ms (0.12) | Suppressor plus obvious 1.2 kHz ring and two weak echoes; 1.47 LU louder than suppressor. |
| `muzzle.brake` | `brake` | 0.21 s | high-pass 120 Hz, 2 poles, body +5 dB, light 2:1 compression | -14 dB | 20 ms slap echo, 0.30 gain | Loud sharp crack, low body trimmed, short slap and shorter tail. |
| `muzzle.compensator` | `compensated` | 0.17 s | high-pass 200 Hz, 3 poles, body +2 dB | -5 dB | forward crack from base first 30 ms above 1.5 kHz, -1 dBFS, 4 ms | Tighter/brighter than brake, almost no low end, minimal tail. |
| `muzzle.flashhider` | `hider` | 0.25 s | high lift +6 dB above 2.2 kHz, body 0 dB | -10 dB | high air noise 5–8 kHz, -28 dBFS, 0.06 s | Base shot with brighter top, same level/length, mild. |
| `muzzle.choke` | `choke` | 0.24 s | low-pass 6 kHz 1 pole, high-pass 160 Hz 1 pole, body +1 dB, pitch +15% | -9 dB | tight band noise 1.1–2.6 kHz, -8 dBFS, 30 ms | Tighter bore, slightly muffled top, higher pitch, short tight burst, no hiss. |
| `barrel.long` | `long-barrel` | 0.36 s | pitch down 4% (0.96), low-pass 3 kHz 2 poles, body +2 dB | -18 dB | soft echo at 90 ms, 0.22 | Deeper/slower with soft 90 ms echo. |
| `barrel.short` | `short-barrel` | 0.20 s | high-pass 150 Hz 1 pole, body +3 dB | -12 dB | short noise snap 0.7–3.5 kHz, -6 dBFS, 20 ms | Cuts below 150 Hz, louder, snappier, shorter tail. |
| `barrel.match` | `match-barrel` | 0.175 s | high lift +1.5 dB above 4.5 kHz, body 0 dB | -20 dB | short clean ring 1.6 kHz, -6 dBFS, 20 ms | Tail trimmed ~30%, slight high lift, same level, clean match ring. |
| `barrel.heavy` | `heavy-barrel` | 0.25 s | low-pass 1.9 kHz 2 poles, body 0 dB | -11 dB | low thump 80 Hz, -8 dBFS, 35 ms | Duller/heavier with soft low thump. |
| `barrel.light` | `light-barrel` | 0.22 s | high-pass 400 Hz 2 poles, high lift +6 dB above 3.5 kHz, body 0 dB | -9 dB | high air noise 4.5–8 kHz, -26 dBFS, 0.035 s | Thin/bright with short high sizzle. |
| `magazine.extended` | `reload-extended` | 0.30 s | base reload unchanged | — | low clunk 118 Hz at 30 ms, -9 dBFS, 50 ms; tick 3.6 kHz -11 dBFS, 15 ms | Reload plus deep clunk and short high tick. |
| `magazine.drum` | `reload-drum` | 0.38 s | base reload unchanged | — | low clunk 90 Hz at 25 ms, -8 dBFS, 60 ms; tick 3.8 kHz -16 dBFS; rattle 2.1/3.17/4.43/5.62 kHz, -3 dBFS, 55 Hz flutter | Reload plus deep clunk and obvious metallic drum rattle. |
| `magazine.quickdraw` | `reload-quickdraw` | 0.22 s | base reload unchanged | — | low clunk 135 Hz at 12 ms, -11 dBFS, 32 ms; tick 3.6 kHz -12 dBFS, 7 ms | Quick light clunk and very short tick. |
| `magazine.taped` | `reload-taped` | 0.27 s | base reload unchanged | — | low clunk 98 Hz at 28 ms, -10 dBFS, 60 ms; dull tick 850 Hz -28 dBFS, 12 ms | Reload plus full low clunk and muted tick. |
| `magazine.belt` | `reload-belt` | 0.33 s | base reload unchanged | — | low clunk 112 Hz at 38 ms, -9 dBFS, 55 ms; tick 3.5 kHz -9 dBFS, 30 ms | Reload plus clunk and longer light metal tick. |

`muzzle` and `barrel` parts set shot sound (shot table order, first match wins).
`magazine` parts set reload sound; without a matching magazine the shipped
reload plays. A loaded shot with no listed part uses the base shot unchanged.

**How to change one:** all numbers are in `SOUND_TABLE` in
`native/bolt-on-mod/src/sound.rs`. Edit the `SoundSpec` row and rebuild with
`powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1`. Body:
`low_pass_hz`, `low_pass_poles`, `high_pass_hz`, `high_pass_poles`,
`high_lift_hz`, `high_lift_db`, `body_gain_db`, `pitch`, `compress`. Action:
`action_db` (dBFS peak; `-14.0` is suppressor level). Signature fields in
`signature`, for example `Signature::Oilcan { peak_hz: 1200.0, peak_db: -2.0, .. }`
or `rattle_db: Some(-3.0)` (`None` removes it). Length: `seconds`. Base shot
0.25 s, base reload 0.10 s; use a longer value only when adding a tail.
`loudness_offset_lu` is target relative to base shot, clamped ±2 LU; `finalize`
keeps peak under -1 dBFS and applies the 10 ms fade. After editing run
`cargo test --manifest-path native/bolt-on-mod/Cargo.toml --test sound_recipes`;
it checks spectrum, centroid, peak, loudness, fade, and the suppressor 1–2.5 kHz
click band. Every pair of 16 parts must differ by at least 60 Hz centroid and
0.08 spectral distance; every shot differs from base and every magazine from
base reload. Missing recorded variants can be filled from base clips with
`cargo run --release --manifest-path native/bolt-on-mod/Cargo.toml --example generate_sound_clips`,
then `... --example optimize_sound_clips`, then `python3 tools/sound_audit.py --fix`.
`python3 tools/sound_audit.py` checks full coverage, 16-bit format, rate policy,
loudness and stock-sound rules, and writes `sound-clips/SOUND-AUDIT.md`. A user
can override sounds without code: put WAVs in `SideArmSounds` (shots) or
`PistolReloads` (reloads); those win over generated cases.

## What is missing and legacy

Checked on 15 December 2026. BBC-mods loads `BoltOn.dll` as a drop-in plugin on
stock LarpCity v1.2.2–v1.3.x. The plugin registers the Bolt-On Mod Settings tab
with 17 switches, opens the editor (from the tab or F1), shows the held gun from
the real gun box, fits parts with the runtime's model binding and writes
`config.toml` on stage/remove, falls back to Mod Settings controls if the window
fails, and reads `settings.ini` `[keys]` with `bolt-on-keys.ini` fallback. It
plans with the same 62 items, 10 slots, fit rules and conflicts as the editor,
loads one base shot/reload and builds variants with Rust filters, checks game
function bytes and places verified detours with branch relocation and frozen
threads. In game it resolves every add-on part to game model keys in
`config-attachment-models.toml` and fits those boxes flush to the real gun box.
The 47 Sketchfab GLBs and six paint code shapes in `assets/models/<id>.glb` are
offline-only for viewer, icons and [MODEL-AUDIT.md](MODEL-AUDIT.md); they are
not spawned/drawn in game. Code shapes are only fallback for a missing/invalid
game model recipe. The weapon hook places and reads the equipped id; the
`CWeaponInfo` slot/stat offsets are unverified, so those writes stay off with a
plain log line. The `EntityRef16 -> CEntity*` inverse is derived at runtime from
verified `EntityToRef16` with iced-x86, checked before every read, and logs
`handle: pool ...` then `attach: matrix ...`; failure logs `handle: path off`
once. Startup logs the equipped gun model key and real attachment model keys
containing suppressor, muzzle or scope. The fake-host path proves
spawn/follow/free. The HTML loadout editor works on its own without the game.

Not yet done:
1. **Attachment slot and weapon stat offsets:** BBC-mods verifies some
   `CWeaponInfo` fields (flags and Weapon Wheel tags) but not the ten slots or
   twelve stat fields. Bolt-On does not guess; it logs
   `weapon read has no valid slots or stats; weapon write skipped` and leaves
   the game untouched. Equipped hash chain: `CPedWeaponManager` at `ped + 0x10B8`,
   selected hash at `manager + 0x368`, player ped global at base `+0x0AB5_6E38`,
   `CWeaponInfo = FindWeaponSpec(hash) + 0x10`. Needed: ten slots in order
   muzzle/barrel/optic/underbarrel/laser/magazine/stock/ammo/charm/paint (UTF-8
   item id, max 31 bytes, empty for stock); twelve normalised fields in order
   damage/rate/recoil/spread/range/ads/reload/noise/capacity/move/zoom/pen
   (stock 100 for 0-9, 1.0 for zoom/pen); magazine capacity in rounds; restore
   snapshot per weapon id including original model. BBC-mods verifies
   `CWeaponInfo + 0x358` (weapon flags) and `+0x370/0x374/0x378` (Weapon Wheel
   tags).
2. **Live nodes and runtime instruction shape:** spawn/follow/free calls are
   verified and `EntityRef16` is derived at runtime. The real build's exact
   instruction stream was not checked here; if the decoder cannot find a safe
   pool layout it logs `handle: path off` once and keeps running. No verified
   `attach:<slot>` bone tags, so parts use the gun box edge fallback. Spawned
   `CObject`s use the numeric game model key from
   `config-attachment-models.toml` (or `stand_in_model`) because no verified
   BBC-mods call injects an arbitrary GLB mesh; preview/fit use the same box.
   An old gun GLB can still be supplied as an optional override.
   [NATIVE-GAPS.md](NATIVE-GAPS.md) lists exact gaps.
3. **Reload event hook:** no verified reload function exists in BBC-mods 1.0.2.1;
   `ReloadEvent` logs its scan reason and reload sound keeps the `R` key edge
   fallback. Shot playback uses the placed hook.
4. **Real in-game test:** no game was booted in the repository. Live Mod
   Settings, detour placement/thread freezing, keybinds, audio output and the
   input-edge fallback are untested in the real game.
5. **Cosmetic parts have no stat effect:** `charm.brass-olive`,
   `charm.spent-case`, `paint.olive` and `paint.worn` change no stat; they bind
   a closest game geometry key and spawn/fit like other parts.

**Legacy LarpHook package:** `main.lua` and `mod.toml` remain for the old
`.larpmod` installer, Lua tests and catalogue/fit checks. Both say at the top
that they are the legacy LarpHook package and are not used by the BBC-mods
install. LarpHook has no verified weapon read/write path, so `BoltOn.apply`
returns `UNSUPPORTED`. The primary package is the native BBC-mods plugin.

**Build and test with PowerShell:** from repo root on Windows:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-mod.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
```

`build-mod.ps1` builds `native\bolt-on-mod` in release and writes
`dist\BoltOn.dll` plus `dist\bolt-on-keys.ini`. `test-mod.ps1` checks the
generated catalogue, Rust tests (plugin entry, Mod Settings switches, fake-image
scans with short/near branch and incomplete instruction, code shapes on two gun
boxes, missing node fallback, base WAVs and filter rows, keybinds, fake host),
builds the DLL, checks the `bbc_mod_init` export with a small C# loader, and
tests the PowerShell installer in a temporary fake LarpCity folder. No game is
started. `install-mod.ps1` copies the DLL to `<Larp>\bin\mods\BoltOn.dll` and
data to `<Larp>\mods\BoltOn\`.

## More docs

- [SETTINGS and keybinds](../README.md#settings)
- [INSTALL-TEST.md](INSTALL-TEST.md) — fake-folder install and uninstall rehearsal
- [GUNS.md](GUNS.md) — 59-gun registry, classes, allowed slots, stand-ins
- [PART-MODELS.md](PART-MODELS.md) — recipes, fit clamps and offline fit editor
- [MODEL-AUDIT.md](MODEL-AUDIT.md) — all 54 add-on models and chosen variants
- [ATTACHMENTS.md](ATTACHMENTS.md) — game model matching and missing keys
- [NATIVE-GAPS.md](NATIVE-GAPS.md) — available hooks and missing names
- [STREAM-OVERRIDE.md](STREAM-OVERRIDE.md) — optional cooked-mesh override
- [ROADMAP.md](ROADMAP.md) — open work and dropped live reticle editor
- [ASSET-CREDITS.md](ASSET-CREDITS.md) and [CREDITS.md](../CREDITS.md)
- [sound-clips/SOUND-AUDIT.md](../sound-clips/SOUND-AUDIT.md) — generated audit
