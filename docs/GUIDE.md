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

## Install rehearsal and uninstall

`tools/test-install.ps1` proves that a fresh install works on a machine that
has never had the mod. It does not need LarpCity. It makes a fake game folder in
the system temp path with a dummy `LarpCity.exe` and an empty `bin` folder. No
real game file is read or written. CI runs it on Windows on every push;
`tools/windows-smoke.ps1` also calls it, and the Windows CI job has its own step
for it.

The rehearsal checks:

1. `tools/install-mod.ps1 -GamePath <fake>` with the real DLL and repo assets
   produces a non-empty `bin\mods\BoltOn.dll`, a parsing
   `mods\BoltOn\config.toml`, `mods\BoltOn\config-attachment-models.toml`,
   62 model GLBs in `mods\BoltOn\assets\models\`, the sound clips (54 shot,
   53 reload, 863 attachment variants, and 2 base clips: 970 clips plus 2 base
   clips), and `mods\BoltOn\stream\`.
2. `tools/doctor.ps1` gives OK for the installed files and no FAIL line.
   `tools/doctor.ps1 -Root <repo>` reports a clear FAIL for a folder with no
   `bin`, without crashing.
3. Deleting `bin\mods\BoltOn.dll` makes doctor report FAIL and name the missing
   DLL. Deleting `mods\BoltOn\` makes doctor report FAIL and name the missing
   folder. The test restores the install after each check.
4. `tools/uninstall-mod.ps1` without `-Force` refuses and changes nothing.
   With `-Force`, it removes the printed files, restores the fake folder to its
   starting files, and leaves a file outside the fake folder untouched.
5. On a second fake folder with an older `BoltOn.dll` and a `mods.ini` with
   `bolt_on.*` keys and another key, install makes a backup, uninstall removes
   the old DLL and the `bolt_on.*` keys only, and restores the backup `mods.ini`.
6. `tools/acceptance.ps1` on a fake folder with no logs exits cleanly with
   UNKNOWN or FAIL lines and writes `logs\bolt-on-acceptance.txt` with one line
   for each of the 13 features.

The fake folder has no game engine. It cannot prove the live items in
[Real-PC checks](#real-pc-checks): real BBC-mods load, real hook bytes and hook
placement, RawStreamer accepting a `.zdr`, the live editor window and F5/F7, the
four menu stat bars, live sound playback, or real file permissions, antivirus
and SmartScreen behaviour.

Commands on a real Windows PC (install BBC-mods first; replace `C:\Larp` with
the folder that holds `bin\larp.exe`):

```powershell
# 1. Install the mod (or run tools\START-HERE.ps1 for build + install + checks)
powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"

# 2. Check the installed files
powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1 -Root "C:\Larp"

# 3. Start LarpCity through BBC-mods, play, fire a shot, press F5, close it
# 4. Read the acceptance report (writes C:\Larp\logs\bolt-on-acceptance.txt)
powershell -NoProfile -ExecutionPolicy Bypass -File tools\acceptance.ps1 -Root "C:\Larp"

# 5. Remove the mod later (requires -Force)
powershell -NoProfile -ExecutionPolicy Bypass -File tools\uninstall-mod.ps1 -Root "C:\Larp" -Force
```

To run the fresh-install rehearsal yourself on Windows:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-install.ps1 -Dll dist\BoltOn.dll
```

`uninstall-mod.ps1` removes `bin\mods\BoltOn.dll`, any older
`mods\BoltOn.dll`, the `mods\BoltOn\` folder and the `bolt_on.*` keys in
`mods.ini`, and restores any `*.bolt-on.bak` files made by the install (for
example `mods.ini.bolt-on.bak`). It leaves `logs\` in place, refuses to run
without `-Force`, and touches only paths inside the folder passed to `-Root` or
`-GamePath`.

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
[Native function reference](#native-function-reference) records which names exist and which do not.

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

## Native function reference

Checked on 15 December 2026 against
[itimoreo/rhaihook](https://github.com/itimoreo/rhaihook) release `v0.1.0`
(build 1.0.2.1) and
[fxceless/bbc-mods](https://github.com/fxceless/bbc-mods) commit
`7bd9aadd38333dccaf5fc6fa9d39ff86602fc47a`, both GPL-3.0-or-later. No game was
started and no game file was read; these are source checks and fake-image tests.

RhaiHook does **not** ship the 6,800-name native list. Its README says
`natives.tsv` is optional and is not included. Its `src/natives.rs` `BUILT_IN`
table has about 40 checked names, and none is a weapon-model, bone, draw or
attach, reload or fire native. BBC-mods does not call those features by native
name either: it uses checked RVAs and entry bytes from its build 1.0.2.1 table.
Its chainsaw mod is the only module that creates and moves extra geometry: it
creates a `CObject` synchronously and sets its matrix every frame.

RhaiHook names that exist (called as `native(name, [args])`, `native_int`,
`native_bool`, `native_entity`, and so on; source `src/natives.rs` `BUILT_IN`):

| Name | 64-bit id | RhaiHook call shape | What it does |
| --- | --- | --- | --- |
| `REQUEST_MODEL` | `0x9DB9_03CF_05D7_01C5` | `native("REQUEST_MODEL", [model_hash])` | Requests a model by hash |
| `HAS_MODEL_LOADED` | `0x622A_2E49_ED7C_4747` | `native_bool("HAS_MODEL_LOADED", [model_hash])` | Whether a requested model is loaded |
| `SET_MODEL_AS_NO_LONGER_NEEDED` | `0xD742_B065_B526_9106` | `native("SET_MODEL_AS_NO_LONGER_NEEDED", [model_hash])` | Releases a model |
| `PLAYER_PED_ID` | `0x6471_F11F_F69D_8A77` | `native_entity("PLAYER_PED_ID")` | Local player entity |
| `GET_ENTITY_COORDS` | `0x6C66_0BB2_5792_A0F9` | `native_vec3("GET_ENTITY_COORDS", [entity, alive])` | Entity world position |
| `SET_ENTITY_COORDS_NO_OFFSET` | `0x53E2_5C7A_DC65_CCAE` | `native("SET_ENTITY_COORDS_NO_OFFSET", [entity, vec3, x, y, z])` | Sets an entity position |
| `SET_ENTITY_VISIBLE` | `0x37B2_7ED0_E86B_4B03` | `native("SET_ENTITY_VISIBLE", [entity, visible])` | Shows or hides an entity |
| `SET_ENTITY_INVINCIBLE` | `0x3BD9_0347_5A3C_78C9` | `native("SET_ENTITY_INVINCIBLE", [entity, on])` | Makes an entity invincible |
| `GET_ENTITY_SPEED` | `0x5ACC_207E_0494_5AEF` | `native_float("GET_ENTITY_SPEED", [entity])` | Entity speed |
| `GET_VEHICLE_PED_IS_IN` | `0xE5D1_5782_9F6B_52FE` | `native_entity("GET_VEHICLE_PED_IS_IN", [ped, last])` | Vehicle the ped is in |
| `CREATE_PED` | `0x0565_F19B_4871_29C6` | `native_entity("CREATE_PED", [type, model, x, y, z, heading, networked])` | Creates a ped |
| `DELETE_PED` | `0x066C_9A3A_33F1_0EBF` | `native("DELETE_PED", [pointer(ped)])` | Deletes a ped |
| `DOES_ENTITY_EXIST` | `0xD1F0_E988_2BD4_2914` | `native_bool("DOES_ENTITY_EXIST", [entity])` | Entity existence |

RhaiHook's `natives.tsv` format is `hash<TAB>namespace<TAB>name|name`. The
file is not in the repository or release zip. A user can supply one, but Bolt-On
must not ship or guess one.

Names Bolt-On looked for that are **not** in `BUILT_IN`: `GET_ENTITY_MODEL`
(weapon model/drawable hash), `GET_MODEL_DIMENSIONS` (gun model box),
`GET_ENTITY_BONE_COORDS` and `GET_PED_BONE_COORDS` (bone positions),
`ATTACH_ENTITY_TO_ENTITY` (attach an object), `CREATE_OBJECT` (create an
attachment object), `MAKE_PED_RELOAD` (reload event) and `FORCE_WEAPON_FIRE`
(fire event). The plugin logs one `native missing: <name>` line per missing name
and never calls a guessed id or address.

BBC-mods geometry and weapon functions used by Bolt-On (checked RVAs; entry
bytes are checked before every call; source `mods/chainsaw/src/rva.rs`):

| Function | RVA | Entry bytes | Signature used |
| --- | --- | --- | --- |
| `LookupModelByKey` | `+0x000B_F810` | `56 57 55 53 48 85 C9 74 4B 44` | `(key: u64, out_idx: *mut u32, allow: u8) -> *mut CBaseModelInfo` |
| `GetEntitySkeleton` | `+0x04E2_58A0` | `56 48 83 EC 20 48 89 CE E8 43 00 00` | `(entity: usize) -> usize` |
| `GetBoneIdxFromTag` | `+0x0007_46E0` | `41 57 41 56 41 55 41 54 56 57 55 53` | `(skeleton: usize, tag: u32, out: *mut i32) -> u8` |
| `GetEntityBonePos` | `+0x00AA_A700` | `41 56 56 57 53 48 83 EC 58 4C 89 C6` | `(entity: usize, tag: u32, out: *mut [f32; 4]) -> u8` |
| `EntityToRef16` | `+0x002A_6520` | `41 56 56 57 53 48 83 EC 38` | `(entity: usize, out: *mut [u64; 2], mode: u32)` |
| `GetCurWpnEnt` | `+0x0213_CE40` | `56 57 48 83 EC 28 48 85 D2 48` | `(out: *mut [u64; 2], ped: usize, slot: u32)` |
| `GetCurPedWpn` | `+0x0213_CCD0` | `41 57 41 56 41 54 56 57 55 53` | `(ref16: *const [u64; 2], out_hash: *mut u32, a: u32, b: u8) -> u8` |
| `SetEntityMatrixFast` | `+0x0011_D0A0` | `C5 FC 10 02 C5 FC 10 4A 20 C5` | `(entity: usize, matrix: *const Mat34V, upd_phys: u8, upd_bounds: u8, warp: u8)` |
| `SetEntityVisible` | `+0x03C2_59A0` | `56 53 48 83 EC 38 48 8B 01 48` | `(ref16: *const [u64; 2], visible: u8)` |
| `CObjDataInit` | `+0x0068_DE80` | `56 57 53 48 83 EC 20 C5 FA 10` | `(data: *mut u8, model_idx: u32, flags: u32) -> *mut u8` |
| `CObjCreateSync` | `+0x00BE_1DF0` | `41 57 41 56 56 57 55 53 48 81` | `(data: *const u8, flag: u8) -> usize` |
| `CObjAddWorldSync` | `+0x00BA_2920` | `41 56 56 57 55 53 48 83 EC 50` | `(cobj: usize, data: *const u8)` |
| `GameWorldAdd` | `+0x0509_C0B0` | `48 83 EC 58 31 C0 44 88` | `(cobj: usize, interior: u32, a: u8, b: u8)` |
| `QueueDestroyObject` | `+0x009E_A7E0` | `56 48 83 EC 20 48 89 CE 8B 89` | `(cobj: usize) -> u8` |

`CBaseModelInfo` layout (source `mods/intimacy/src/rva.rs`): `+0x30` `m_bbMin`
and `+0x40` `m_bbMax` (`Vec4`, three `f32` used), `+0x60` `m_key64`.

`GameHost::gun_model` reads the last `LookupModelByKey` result captured by the
`GunModelSwap` hook, reads `m_bbMin` and `m_bbMax`, checks that the box is finite,
positive and gun-sized, and returns a `GunModel` with that real box and an empty
node map. The model swap runs even when the `CWeaponInfo` slot/stat offsets are
not verified. The attachment object path is wired end to end: the
`bolt_on.spawn_parts` switch frees every spawned part when off; `stand_in_model`
in `settings.ini` `[keys]` (or fallback `bolt-on-keys.ini`) is an optional
64-bit key (empty or `auto` uses the gun's own key); `GameHost` checks each
BBC-mods entry before use; the runtime creates one `CObject` per fitted part,
moves it to the gun's `attach:<slot>` bone every tick, and calls
`QueueDestroyObject` on part change, attachments off, or unequip.

Matrix sanity reads four columns at the verified `CEntity` matrix offsets. The
three basis `w` lanes must read `0, 0, 0`; the fourth lane is the RAGE 9 packed
sector word, so position is unpacked and checked as a finite point. The first
check logs `attach: matrix ok` or `attach: matrix odd` once. Spawn logs
`attach: spawned <slot> model 0x<key>` once per slot and key; a missing call logs
`attach: missing <call>` once.

The runtime handle inverse checks `EntityToRef16` (`+0x002A_6520`, entry
`41 56 56 57 53 48 83 EC 38`) and decodes it with iced-x86. The analysis follows
direct calls, finds the RIP-relative pool descriptor global, reads pool base and
stride, reads the index mask from the handle expression or pool field, and
records where the handle sits in the 16-byte reference. It logs
`handle: pool <addr> stride <n> mask <n>` once, then `attach: matrix <ok|odd>`
with the four columns and position read. The inverse masks the index bits,
multiplies by the stride and adds the pool base. A null/odd pool or entity
pointer, unreadable memory, or a pointer whose first bytes/type do not look like
an entity turns the path off and logs `handle: path off` once. A bad or zero
handle returns nothing without crashing.

Startup logs `model key: equipped gun 0x<key>` when the `LookupModelByKey` hook
has supplied it (otherwise on the first lookup), and one
`model key: <name> 0x<key>` line for each real GTA VI attachment model name
containing suppressor, muzzle or scope, hashed with the game's
MurmurHash3_x64_128 low-64 model-key function. Read only. Fake-host and
synthetic-code tests prove handle round-trip through the game's packing,
bad-handle refusal, null/odd-pointer path off, field log order, once-only
logging, spawn, follow, free, stand-in model, switch and missing-call behaviour.

Remaining native gaps are listed under
[What is missing and legacy](#what-is-missing-and-legacy): live gun bones on the
real build, per-shape attachment model keys, the reload event, live test of
laser beam look and WorldProbe, and the live game test itself. The fire event is
covered by BBC-mods' checked `InitWpnRef` hook (`+0x050E_1440`, entry
`56 57 48 83 EC 28 C5 F8 57 C0`); `FORCE_WEAPON_FIRE` is not used.

Credits: RhaiHook by itimoreo and BBC-mods by fxceless, GPL-3.0-or-later.
RhaiHook's `BUILT_IN` names and guarded handler are the source for the native
names above; BBC-mods' checked RVAs, entry bytes, `CBaseModelInfo` layout and
`CObject` method are the source for the geometry work. Bolt-On is
GPL-3.0-or-later.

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
  [Attachment models and recipes](#attachment-models-and-recipes) for every
  model, key, offset, rotation, scale, tint, appearance and fit limit.
- **Startup model coverage:** every non-stock part is resolved once at startup
  and after F3. Each logs
  `part model: <slot> <item> -> <first model> 0x<key> (<table|closest game geometry>)`;
  the summary is `attachment coverage: 54 of 54 parts have a game model; 0 use code shape fallback`.
  All 91 shipped recipe models come from the 76-name catalog (63 distinct game
  models), in 21 composite recipes (58 models) plus 33 single-model rows, with no
  same-slot collisions. Composite recipes: all five barrels (tube + muzzle collar
  + rail piece), all five stocks (grip and skin/rail pieces),
  `underbarrel.bipod` (two mirrored vertical posts), `underbarrel.laser` and
  `laser.dbla` (light/flashlight body + mount + red rail-plate lens),
  `magazine.drum` (four stacked `w_at_ar_mag_02a` pieces), `magazine.belt` (wide
  box + two fanned `w_at_ar_mag_03b` blocks) and all six charms (two-piece
  hanging chains). Single-model rows: all 6 muzzle parts, all 9 optics,
  `underbarrel.angled`, `underbarrel.vertical`, `underbarrel.flashlight`,
  `underbarrel.sling` (strap-like `w_at_ar_magpull_01`),
  `magazine.extended/quickdraw/taped`, all 5 ammo parts and all 6 paint rows.
  `config-attachment-models.toml` holds the editable rows; press F3 after an
  edit. An empty row logs `part <name>: no game model (code shape <kind>)`.
  [Attachment models and recipes](#attachment-models-and-recipes) lists every
  model, key, offset, rotation, scale and tint.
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
- **Stream override (optional, off by default):** can replace a stock
  attachment model with a cooked `.zdr` from `<Larp>\mods\BoltOn\stream\`.
  Config, logs, limits and the custom mesh research are in
  [Stream override and custom mesh options](#stream-override-and-custom-mesh-options).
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

### Sound clips folder and legacy shot files

The `sound-clips/` folder holds the WAV clips and their evidence: `*.wav` (54
shot clips, one per real gun), `reloads\` (53 clips plus report),
`attachment_sounds\` (863 variants plus reports/scripts), `REPORT-round1.md`
(first Astra round: 25 guns measured from `SideArmSounds.mp4`,
`WeaponSounds.mp4`, `PistolReloads.mp4`), `REPORT-round2.md` (29 more from the
all-weapons video, plus shop stat cards from the stats video),
`reloads-REPORT.md` (53 of 54 guns; Coil Shocker has no distinct reload; 15
takes flagged partial/noisy), `attachment-sounds-REPORT.md` (earliest layered
variant set: 44 guns x 8 shot variants, 10 skipped for poor bases; current set
fills gaps and adds `muzzle.choke`, `barrel.heavy`, `barrel.light`,
`magazine.quickdraw`, `magazine.taped` and `magazine.belt`),
`extended-mag-REPORT.md` (earliest 38 extended + 38 drum files, 15 poor reload
takes skipped; current set adds quickdraw, taped and belt), the original
per-part recipes (`attachment-sounds-README.md`) and regeneration scripts
(`make-all-variants.ps1`, `render.py`, `magazines.py`) which read a clips
folder with this layout. Missing or changed variants can be rebuilt at
44.1 kHz/16-bit from their base clips with
`native/bolt-on-mod/examples/generate_sound_clips.rs`.

The legacy LarpHook package uses `tools/make_sounds.py`, a standard-library,
deterministic generator: the same bytes on every run. Each shot is three layers
added together: a short mechanical click, a body of filtered noise with a fast
attack and a low thump, and a quiet room tail. Each file is 44.1 kHz, mono,
16-bit PCM and under 200 KB, ending on a fade. Each of the four cases has three
variants that share length and shape and differ in noise seeds and body pitch,
so a burst does not sound identical; `index.json` is written too.

| Files | Bytes each | Seconds | Use |
| --- | ---: | ---: | --- |
| `shot.plain.1-3.wav` | 54,728 | 0.62 | no muzzle or barrel part |
| `shot.suppressed.1-3.wav` | 83,834 | 0.95 | `muzzle.suppressor` or `muzzle.oilcan` |
| `shot.compensated.1-3.wav` | 44,144 | 0.50 | `muzzle.compensator` or `muzzle.brake` |
| `shot.long-barrel.1-3.wav` | 70,604 | 0.80 | `barrel.long` |

The suppressed shot is duller than plain with a longer tail; the compensated
shot is sharper with a shorter tail; the long-barrel shot is deeper.
`BoltOn.fire` reads `assets/sounds/index.json` and asks `Larp.Audio.play` for
the next variant of the case at default volume; it never changes the master
volume. A refused permission or capability is not an error: the mod stays
quiet. The case rule is one table, `sound_rules` in `assets/guns/guns.json`,
which `embed.js` writes into both `main.lua` and the editor.
`BoltOn.shot_target` gives the shot that gun should have, its measured numbers
changed by the case rule; the legacy mod plays the twelve shared files for
every gun, while the per-gun shot is made only in the editor. The legacy loader
has no audio hook, so the backend records the request and nothing is heard.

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

## Gun registry

`assets/guns/guns.json` lists every gun on Nate's list, puts each one in a
class, and says which parts that class takes. The legacy Lua mod (`main.lua`),
the native BBC-mods plugin and the editor (`tools/bolt-on-gui`) read the same
rules, so a part that fits a gun in one fits it in the other. `test-fit.js` and
the Rust test `the_mod_and_the_editor_agree_on_every_gun` check that.

There are **59 guns** in **9 classes** (pistol, revolver, SMG, assault rifle,
shotgun, sniper, machine gun, launcher, stun). Each gun has an id, its name as
written on the list (plain ASCII), a class, an optional per-gun `deny` list on
top of its class, and its measured sound, or `null` when neither recording had
it (5 guns: `arras-flasher`, `arras-bullhead`, `generic-pistol`,
`generic-assault-rifle`, `generic-shotgun`). `generic-pistol`,
`generic-assault-rifle` and `generic-shotgun` are the list's own entries
"Pistol", "Assault Rifle" and "Shotgun"; they get `generic-` ids so no gun id
equals a family name (`pistol`, `rifle`, `shotgun`) and family calls keep their
old meaning.

| Class | Guns | Measured | Class | Guns | Measured |
| --- | ---: | ---: | --- | ---: | ---: |
| pistol | 10 | 8 | shotgun | 12 | 11 |
| revolver | 5 | 5 | sniper | 5 | 5 |
| smg | 8 | 8 | machine-gun | 2 | 2 |
| assault-rifle | 12 | 11 | launcher | 4 | 3 |
| stun | 1 | 1 | | | |

The class fit table is a judgement about what makes sense on each kind of gun,
not a fact read from the game. The launcher rule was given: a launcher takes
no suppressor and no muzzle part. The rest follows the existing family rules
where a class has a family; no class has a `deny` entry and no gun has a
per-gun `deny` entry today.

| Class | Family | Slots | Stand-in model | Why |
| --- | --- | --- | --- | --- |
| pistol | pistol | all ten | carbine | All ten slots and all parts; no class-specific refusals. |
| revolver | pistol | muzzle, barrel, optic, underbarrel, laser, stock, ammo, charm, paint | carbine | No magazine: there is no speed-loader part. Every other slot and part. |
| smg | smg | all ten | carbine | All ten slots and all parts; no class-specific refusals. |
| assault-rifle | rifle | all ten | rifle | All ten slots and all parts. |
| shotgun | shotgun | all ten | marksman | All ten slots and all parts, including the shotgun choke and suppressor. |
| sniper | sniper | all ten | marksman | All ten slots and all parts. |
| machine-gun | lmg | all ten | rifle | All ten slots and all parts. |
| launcher | none | muzzle, underbarrel, ammo, charm, paint | marksman | No optic (scope), barrel, magazine or stock parts on a launcher. |
| stun | none | charm, paint | carbine | Charm or paint only on the stun gun. |

"All ten" is muzzle, barrel, optic, underbarrel, laser, magazine, stock, ammo,
charm and paint. A class with a family can never take more than that family
allows: the family's own fit lists and conflicts still apply on top, and
`guns.js` refuses a registry where a class lists a slot its family does not
have.

A part that does not fit a gun is refused with the reason, in the same words in
Lua and JS:

- `muzzle.suppressor does not fit the Hauners H-AT (launcher): no muzzle slot`
- `optic.scope8x does not fit the Girardi ES9 (pistol): refused on this gun`
  (when the class or gun `deny` list refuses it)
- or the family's own reason, `<id> does not fit a <family>`, when the family
  rule is the one that refuses.

A call with a family name (`BoltOn.fits(id, "rifle")`, `mod.fits(id, "rifle")`)
answers exactly as before, with the same words. `test-fit.js` checks that for
every part on every family.

No new gun models were made. The 3D editor shows the closest existing model
for the class (carbine, rifle or marksman, see the table) and says under the
gun list that it is a stand-in, not a model of that gun.

Where the classes came from: the list gives names, not classes. Round two of the
sound measurements recorded each gun with its class; round one gave only
per-class summary numbers for 25 guns, so their class was inferred as the
grouping that gives back round one's per-class medians exactly. The five guns
with no own recording (`arras-flasher`, `arras-bullhead` and the three generic
entries) use their class average. Any of these can be moved by editing
`guns.json`.

An older draft of this table listed 63 guns, a `thrown` class, and extra class
refusals (`magazine.belt` and `optic.scope8x` on pistol/SMG/shotgun, suppressor
and oilcan on shotguns, drum and belt on snipers, no muzzle on revolvers, and
optic/charm/paint only on launchers). The shipped registry is the 59-gun,
9-class table above; those extra refusals are not in `assets/guns/guns.json`.

Not done: a share code does not carry the gun yet (a pasted build fits its parts
to the gun family; a saved build keeps its gun). The legacy Lua mod plays the
same twelve shot files for every gun; the per-gun shot is made only in the
editor. The BBC-mods plugin ships recorded attachment variants for every
supported gun and part, with Rust-filtered recipes only as fallback. There is
no shot event in the legacy loader, so `BoltOn.fire` still records the request
and nothing is heard. The plugin matches the held gun at runtime to one of the
59 ids using the current weapon entity from `GetCurWpnEnt`, the gun's model
key, exact game weapon hash or display name; a hand-written `gun = "<id>"` line
still overrides. Shared model keys are never guessed; when no match exists the
mod falls back to recipe WAVs. All 58 guns that support a sound-changing slot
have recorded variants for every part in that slot.

To change the registry, edit `assets/guns/guns.json`, then run
`node tools/bolt-on-gui/embed.js`; it checks the file, writes class sound
fallbacks back into it, and writes the `GUNS` block in legacy `main.lua` and the
`#gun-registry` block in `tools/bolt-on-gui/index.html`. Then run
`node tools/bolt-on-gui/test-fit.js --write` and rebuild the pages.

## Attachment models and recipes

Bolt-On does not ship part models in game. Each fitted part spawns the game's
own attachment model, picked by model name and the part id in `config.toml`.
The table is one plain file next to `config.toml`:

```text
<Larp>\mods\BoltOn\config-attachment-models.toml
```

Edit one line and press **F3** in game (or restart). No rebuild is needed.
`stand_in_model` in `settings.ini` `[keys]` (or fallback `bolt-on-keys.ini`) is
only the fallback model key for unmatched parts; it no longer chooses modeled
parts. The 54 add-on parts each have a model in `assets/models/<part id>.glb`:
48 third-party Sketchfab derivatives and 6 paint code shapes. These GLBs are
used by the offline 3D viewer, icon sheet and model audit; they are **not**
spawned or drawn in game. The runtime, editor preview and self-check use the
game model keys and fitted game model boxes.

### Startup log and matching

At startup the plugin lists every named model key the host exposes, keeps names
that look like attachments and logs the count and each kept name once:

```text
attachment models: 66 of 76 named game models
model key: w_at_pi_suppressor_01 0x70E99EEAABEE0EC2
model key: w_at_pi_muzzle_01 0x199B965D4F4AFC9F
...
```

The filter keeps names containing `suppressor`, `muzzle`, `brake`, `comp`,
`hider`, `choke`, `scope`, `optic`, `sight`, `grip`, `mag`, `ammo`, `barrel`,
`stock`, `paint`, `skin`, `bipod`, `laser`, `charm`, `sling` or `light`. The
catalog has 76 real GTA VI attachment and ammo names; the 10 rail/follower/
shell-saddle names without one of those words are dropped, while
`w_at_sg_choke_01` and the `w_ammo_*` base models are kept. The startup log also
resolves every non-stock part once and prints
`part model: <slot> <item> -> <model> 0x<key>` or
`part <name>: no game model (code shape <kind>)`, followed by
`attachment coverage: 54 of 54 parts have a game model; 0 use code shape fallback`.
All 54 parts have explicit rows: 33 single-model rows and 21 composite recipes,
91 recipe models in total from 63 distinct game models. Every part in a slot
uses its own model keys.

Matching works in this order:

1. A row in `config-attachment-models.toml` wins for that part id.
2. A missing row, or a row set to `"auto"`, uses closest name matching from the
   part's slot and the part id.
3. `"auto"`/missing rows prefer the part name first, then the slot name, then
   the lower model name on a tie. So `muzzle.suppressor` picks
   `w_at_pi_suppressor_01`; `muzzle.brake` picks `w_at_ar_muzzle_01`;
   `optic.scope4x` picks `w_at_optic_scope_01` (the explicit row uses
   `w_at_optic_scopeinner_01`); `underbarrel.vertical` picks
   `w_at_vertgrip_01`; `magazine.extended` picks `w_at_ar_mag_01a`.
4. A row set to `""` means "no game model" and forces the code-shape fallback.
5. A row with a key (`0x...`) or model name is used only if that model is in
   the startup model list. An unknown name or key counts as unmatched.

Each part is scaled from its game model's own bounding box and the gun box
(`m_bbMin`/`m_bbMax` at `CBaseModelInfo +0x30`/`+0x40`). The model face toward
the gun touches the slot bone at local zero on the slot axis and is centred on
the other two axes, so it meets the gun with no gap and no float. Part rotation
follows the slot bone basis, not the world basis. `<slot>.none`,
`<slot>.standard` and `<slot>.irons` are stock choices and spawn nothing.

Missing key behaviour:

- A part with no matched model logs once `part <name>: no game model` (for
  example `part charm.paracord: no game model`).
- It then uses the old code-shape fallback and logs which shape was used once:
  `attach: fallback <slot> uses code shape <kind> for <item>`.
- The fallback object uses `stand_in_model` from `settings.ini` `[keys]` (or
  `bolt-on-keys.ini`) when set, otherwise the gun's own model key. It is still
  placed and followed; only the visual model is the fallback shape.
- A missing model size logs
  `part <item>: no model size for <model>; using scale 1.0` and keeps unit scale.
- A missing `attach:<slot>` node places a part from the gun bounding-box edge
  and logs
  `model: no attach node for <slot>=<item>; placed from the <family> bounding box edge`.
- A missing or unreadable `config-attachment-models.toml` is not fatal: every
  part uses name matching. A bad line logs a readable warning and is ignored.

To change one line, for example make the suppressor use
`w_at_pi_suppressor_02`, edit the `muzzle.suppressor` row in
`config-attachment-models.toml`:

```toml
"muzzle.suppressor" = "w_at_pi_suppressor_02"
```

Then press **F3** (or restart). The plugin reloads the table and logs
`reload: attachment models 54 line(s) from ...`. Use `"auto"` for automatic
matching; use `""` to force the code-shape fallback. The fake-host tests in
`native/bolt-on-mod/tests/attachments.rs` cover startup listing once, name
matching for suppressor, brake, scope, grip and magazine, unknown-part log and
fallback, zero-gap placement on two gun boxes, bone rotation, and editing one
table line. No game was booted and no game file edited.

### Fit limits, recipe rows and auto-fit

Every fitted part uses the same code in runtime, editor preview and self-check:
`shape::fit_part_model_checked` for a single model and
`shape::fit_part_recipe_checked` for a recipe. A recipe first combines each
model's bounds after its local offset, rotation and scale, then clamps the whole
recipe's raw uniform scale to these per-slot limits and places the mounting face
so it stays flush:

| Slot | Min scale | Max scale | Slot | Min scale | Max scale |
| --- | ---: | ---: | --- | ---: | ---: |
| muzzle | 0.25 | 2.50 | magazine | 0.25 | 2.50 |
| barrel | 0.25 | 3.00 | stock | 0.25 | 3.00 |
| optic | 0.25 | 2.50 | ammo | 0.30 | 3.00 |
| underbarrel | 0.25 | 2.50 | charm | 0.30 | 4.00 |
| laser | 0.25 | 2.50 | paint | 0.25 | 3.00 |
| other | 0.25 | 2.50 | | | |

Self-check reports one line per recipe model with its name, key, local offset,
final world position and PASS or FAIL, then a summary that counts both parts and
recipe models. The `attach: spawned` log line also gives the final clamped
scale.

`config-attachment-models.toml` holds one row per part id. A single string is a
one-row recipe with zero offset, identity rotation, scale 1 and white tint, so
old single-model rows keep working. A recipe is an inline or multiline array of
`{ model = "...", offset = [x, y, z], rotation = [x, y, z, w], scale = 1.0, tint = [r, g, b, a] }`
entries:

- Offset is in metres in the model's raw local units, relative to the part
  mount point. Recipe space is **X forward, Y up, Z width**. The whole recipe
  is fitted together and the mount face stays flush.
- Rotation is a quaternion `[x, y, z, w]`, normalised when parsed.
- Scale is a positive multiplier applied before the whole recipe is fitted; the
  final per-model scale is the fitted uniform recipe scale times this value.
- Tint is `[r, g, b, a]` from 0 to 1 or `#RRGGBB`. The recipe stores it and the
  editor preview draws it; the game has no verified tint call yet, so runtime
  per-model tint is a safe no-op hook for now.
- One part can list at most **6** models (`model_key::MAX_RECIPE_MODELS`); a
  larger row is rejected to the safe code-shape fallback, and the runtime has a
  second cap check before spawning.
- Every spawned model is tracked under its part and freed together on part swap,
  unequip, spawn stop, self-check cleanup and mod shutdown. A failed spawn frees
  earlier models in the same recipe.

The offline viewer doubles as a fitting editor. Open
`tools/parts-viewer/out/index.html` by double-clicking it; no server, install or
network is needed. Press **Fit editor**, pick a part and a gun family, then
drag the offset, rotation and scale controls for each model in its recipe. The
preview draws the gun proxy and the part on one scale in side, top and front
views, and values update while you drag.

- The scale controls use the same per-slot limits as the mod, read from
  `native/bolt-on-mod/src/fit_limits.rs`. Rotation is always normalised and a
  recipe is capped at 6 models, so the editor does not write a value the loader
  rejects.
- A warning appears when two recipe model boxes overlap, when the part stays
  more than 30 mm from the gun proxy boxes, or when the mod will clamp the
  fitted scale to the slot limit.
- **Import config-attachment-models.toml** loads a file back into the editor.
  **Download config-attachment-models.toml** writes the edited table with the
  same keys and order. If the tuned part is not selected in `config.toml`, the
  export also downloads a ready `config.toml` with that part selected.
- Put the downloaded files in `<Larp>\mods\BoltOn\`, then restart, or press F3
  in game with keybinds on.

**Auto-fit** works out offset, rotation and scale for each model in the chosen
recipe. It uses the real model box from the in-game dump when one exists, and a
proxy box only when none exists. Each model is turned the way its slot asks:
muzzle on the barrel end, barrel along the bore, optic on the top rail centred
in width, underbarrel under the front, magazine under the receiver, stock at the
rear, and charm hanging near the sling point. Models are placed in a flush
chain from the slot fit point with no gap and no overlap, inside the shared slot
clamps. Auto-fit previews in side/top/front views with the same overlap and
distance warnings before it changes anything. **Keep it** fills the sliders so
you can adjust by hand; **Discard** leaves the recipe unchanged. The readout
says plainly when a model uses a proxy box, because that fit is a guess until
the dump covers it. **Auto-fit all parts** runs the same rule for all 54 parts
on the chosen gun preview family and shows a table with part, slot, real or
proxy box, any clamp hit and any warning. **Download tuned
config-attachment-models.toml** writes the whole table with every tuned recipe.
To use real boxes:

```powershell
node tools\import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
```

This fills `tools/parts-viewer/model-catalog.json` with real boxes and rebuilds
`tools/parts-viewer/out/index.html`. Open that page, press **Fit editor**, choose
the gun preview family, then use **Auto-fit** or **Auto-fit all parts**.

### Model catalog, distinctness and audit

Model names come from the 76 attachment and ammo names in
`native/bolt-on-mod/src/model_key.rs`, plus the 45 gun root model names in the
repo sound table and docs. BBC-mods exposes no named attachment list (only
`LookupModelByKey` and RVA hooks). Test-only names such as `w_test_barrel_01`
are not real game models and are excluded. `model_key::MODEL_CATALOG` counts:

| Group | Names | Group | Names |
| --- | ---: | --- | ---: |
| barrel | 0 | stock | 0 |
| muzzle device | 17 | ammo | 6 |
| optic | 17 | charm-sized prop | 4 |
| grip | 5 | skin/rail | 15 |
| magazine | 6 | light/laser | 6 |
| weapon | 45 | **total** | **121** |

There are no true barrel, stock, sling, charm, bipod, laser or full-body paint
models in the set. The mapping uses composites or the least wrong single model
instead of pretending it is a match. Of the 121 names, only the 76 spawnable
attachment/ammo names can appear in `config-attachment-models.toml`; the 45
weapon root names are whole guns.

All 54 parts use explicit keys: 21 composite recipes and 33 single-model rows;
91 recipe models use 63 distinct game models from the 76 spawnable names. After
the collision pass there are **0 same-slot shared-key groups, 0 identical
key+offset groups and 0 identical recipes**. The 14 remaining cross-slot
shared-key groups are intentional generic rail/hardware or ammunition reuse at a
different slot scale/mount: `w_ammo_12g_01` (`ammo.rubber`, `charm.shell`),
`w_ammo_50cal_pistol_01` (`ammo.hollow`, `charm.spent-case`),
`w_at_ar_magpull_01` (`charm.spent-case`, `underbarrel.sling`),
`w_at_optic_rail_01` (`barrel.match`, `stock.riser`),
`w_at_optic_riser_02` (`charm.medal`, `stock.skeleton`),
`w_at_pi_muzzle_03` (`barrel.light`, `charm.medal`),
`w_at_pi_railplate_01` (`barrel.short`, `laser.dbla`, `stock.heavy`,
`underbarrel.laser`), `w_at_rail_bottom_01` (`barrel.heavy`, `charm.dogtag`,
`paint.desert`, `stock.folding`), `w_at_rail_bottom_02` (`charm.dogtag`,
`paint.night`, `stock.skeleton`), `w_at_rail_side_01` (`barrel.light`,
`charm.paracord`, `paint.worn`, `stock.light`), `w_at_rail_side_02`
(`paint.ranger`, `stock.riser`), `w_at_railcover_01` (`barrel.long`,
`paint.olive`, `stock.heavy`), `w_at_sg_choke_01_d01` (`charm.shell`,
`stock.folding`) and `w_at_sg_rail_01` (`charm.paracord`, `paint.rust`,
`stock.light`).

Per-slot summary:

| Slot | Parts | Unique model set | Shared keys | Close cousins / how they read |
| --- | ---: | ---: | ---: | --- |
| muzzle | 6 | 6/6 | 0 | All 6 use different muzzle models. Brake/flashhider are closest; oilcan/suppressor share a family but are different models. |
| barrel | 5 | 5/5 | 0 | No true barrel model; all 5 are three-piece tube + collar + rail composites. `long`/`match` and `short`/`light` are close cousins; `heavy` is thicker. |
| optic | 9 | 9/9 | 0 | 9 single optics. `prism2x`/`scope4x`, `thermal`/`nightvision` and `canted`/`micro` are close-cousin pairs. |
| underbarrel | 6 | 6/6 | 0 | Grips, bipod, laser, flashlight and loop sling have distinct sets. `bipod` is a mirrored pair of `w_at_vertgrip_02`; `sling` uses the pull loop only. |
| laser | 1 | 1/1 | 0 | Dedicated rail laser unit: flashlight body + mount + red lens rail plate; drives the beam and dot. |
| magazine | 5 | 5/5 | 0 | Six magazine models for 5 parts; each part has its own set. `drum`/`belt` and `extended`/`taped` are cousins. |
| stock | 5 | 5/5 | 0 | No true stock model; all 5 are composites of grip/rail/mount pieces. `heavy`/`light`/`riser` and `folding`/`skeleton` are cousins. |
| ammo | 5 | 5/5 | 0 | 5 distinct cartridge/shell models. Rifle rounds `ap`/`tracer`/`subsonic` are close cousins. |
| charm | 6 | 6/6 | 0 | No true charm model; 6 two-piece chains use distinct pairs. `brass-olive`/`medal`, `spent-case`/`shell` and `paracord`/`dogtag` are cousins. |
| paint | 6 | 6/6 | 0 | No full-body finish model; 6 single SkinRail panels, one per part. Colour comes from the part id, not the model. |

Composite recipes (21 parts; the other 33 stay single-model rows):

| Part | Models | What the recipe tries to look like |
| --- | ---: | --- |
| `barrel.long` | 3 | Long sniper-suppressor tube + sniper muzzle collar + flat rail cover |
| `barrel.short` | 3 | Compact rifle suppressor tube + compact pistol collar + small rail plate |
| `barrel.heavy` | 3 | Large-bore suppressor tube + heavy rifle collar + wide bottom rail |
| `barrel.light` | 3 | Compact suppressor tube + round pistol cap + short side rail |
| `barrel.match` | 3 | Long sniper-suppressor tube + long rifle collar + optic rail |
| `stock.heavy` | 4 | Shell saddle comb + rail-plate butt + angled-grip lower arm + rail cover cheek piece |
| `stock.light` | 3 | Front-grip body + side-rail butt + shotgun-rail horizontal arm |
| `stock.folding` | 3 | Shotgun optic-mount hinge body + bottom-rail butt + small choke-tube hinge |
| `stock.riser` | 3 | Raised optic-riser cheek comb + side-rail butt + optic rail spine |
| `stock.skeleton` | 4 | Optic-riser upper frame + bottom-rail lower frame + light-mount butt + light-mount front brace |
| `underbarrel.bipod` | 2 | Two mirrored short vertical grips tilted outward |
| `underbarrel.laser` | 2 | Pistol light body + small red-tinted rail-plate lens |
| `laser.dbla` | 3 | Flashlight body + rail mount + small red-tinted rail-plate lens |
| `magazine.drum` | 4 | Wide quad-stack magazine body + two side stacks + lower step (`w_at_ar_mag_02a` x4) |
| `magazine.belt` | 3 | Wide box magazine + two fanned lower slim-magazine blocks |
| `charm.brass-olive` | 2 | Shotgun-follower link + magazine-follower olive disc |
| `charm.spent-case` | 2 | Pull-loop ring + heavy pistol cartridge |
| `charm.paracord` | 2 | Short side-rail tail + shotgun-rail wrapped bar |
| `charm.dogtag` | 2 | Bottom-rail chain bar + bottom-rail plate |
| `charm.medal` | 2 | Optic-riser ribbon bar + round muzzle cap as a disc |
| `charm.shell` | 2 | Choke-tube ring + 12g shell |

Every shipped recipe row (one row per recipe model; key is the 64-bit
MurmurHash3_x64_128 low half of the model name; paint rows stay single-model
rows with no tint change):

| Part | Recipe model | Game model key | Local offset | Local rotation | Scale | Tint | Role / how close it looks |
| --- | --- | --- | --- | --- | ---: | --- | --- |
| `muzzle.suppressor` | `w_at_pi_suppressor_01` | `0x70E99EEAABEE0EC2` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Exact pistol suppressor. |
| `muzzle.oilcan` | `w_at_pi_suppressor_02` | `0x8C6D4D18F1E21EEA` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Fat pistol suppressor; reads as an oil-can; close cousin of suppressor (same family, different model). |
| `muzzle.compensator` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Pistol compensator; close cousin of suppressor in size but not shape. |
| `muzzle.brake` | `w_at_ar_muzzle_01` | `0x5B7377764C2D77FB` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle muzzle brake; close cousin of flash hider. |
| `muzzle.flashhider` | `w_at_ar_muzzle_02` | `0x27F7FC5A2DA5BBB5` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle flash hider; close cousin of brake. |
| `muzzle.choke` | `w_at_sg_choke_01` | `0xA3259A0F13F1EE23` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Shotgun choke; narrow ring; distinct. |
| `barrel.long` | `w_at_sr_suppressor_02` | `0x304EA98309C88C16` | `[0.12, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[0.34, 0.36, 0.38, 1.0]` | long tube. Long suppressor tube + sniper collar (`w_at_sr_muzzle_01`) + flat rail cover; close cousin of `barrel.match`. |
| `barrel.long` | `w_at_sr_muzzle_01` | `0x8046283AB7C785F0` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.5` | `[0.24, 0.25, 0.26, 1.0]` | sniper muzzle collar. Long suppressor tube + sniper collar (`w_at_sr_muzzle_01`) + flat rail cover; close cousin of `barrel.match`. |
| `barrel.long` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.1, 0.022, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.55` | `[0.28, 0.29, 0.3, 1.0]` | top rail cover. Long suppressor tube + sniper collar (`w_at_sr_muzzle_01`) + flat rail cover; close cousin of `barrel.match`. |
| `barrel.short` | `w_at_suppressor_01` | `0xC24135E1915DE3E9` | `[0.065, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.85` | `[0.34, 0.36, 0.38, 1.0]` | compact tube. Compact tube + compact pistol collar + small rail plate; close cousin of `barrel.light`. |
| `barrel.short` | `w_at_pi_muzzle_02` | `0x5A4558BA50A037BB` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.35` | `[0.24, 0.25, 0.26, 1.0]` | compact pistol collar. Compact tube + compact pistol collar + small rail plate; close cousin of `barrel.light`. |
| `barrel.short` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.04, 0.018, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.4` | `[0.28, 0.29, 0.3, 1.0]` | small rail plate. Compact tube + compact pistol collar + small rail plate; close cousin of `barrel.light`. |
| `barrel.heavy` | `w_at_sg_suppressor_01` | `0x85FCDA235B7BAEFC` | `[0.13, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.05` | `[0.34, 0.36, 0.38, 1.0]` | heavy tube. Thick large-bore tube + heavy rifle collar + wide bottom rail; heaviest barrel. |
| `barrel.heavy` | `w_at_ar_muzzle_03` | `0x14D8E6938BDB2FF4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.55` | `[0.24, 0.25, 0.26, 1.0]` | heavy muzzle collar. Thick large-bore tube + heavy rifle collar + wide bottom rail; heaviest barrel. |
| `barrel.heavy` | `w_at_rail_bottom_01` | `0xBDC7B93724BCB29D` | `[0.1, 0.024, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.65` | `[0.28, 0.29, 0.3, 1.0]` | wide bottom rail. Thick large-bore tube + heavy rifle collar + wide bottom rail; heaviest barrel. |
| `barrel.light` | `w_at_suppressor_02` | `0x704E832B13D9F9B8` | `[0.07, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.8` | `[0.34, 0.36, 0.38, 1.0]` | slim tube. Slim compact tube + round pistol cap + short side rail; close cousin of `barrel.short`. |
| `barrel.light` | `w_at_pi_muzzle_03` | `0x781693403C9B71C6` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.3` | `[0.24, 0.25, 0.26, 1.0]` | round pistol cap. Slim compact tube + round pistol cap + short side rail; close cousin of `barrel.short`. |
| `barrel.light` | `w_at_rail_side_01` | `0x6BADA6643422BC3F` | `[0.04, 0.015, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.35` | `[0.28, 0.29, 0.3, 1.0]` | short side rail. Slim compact tube + round pistol cap + short side rail; close cousin of `barrel.short`. |
| `barrel.match` | `w_at_sr_suppressor_01` | `0x50A8424114BF496B` | `[0.16, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.05` | `[0.34, 0.36, 0.38, 1.0]` | match tube. Long thin sniper tube + long rifle collar + optic rail; close cousin of `barrel.long`. |
| `barrel.match` | `w_at_ar_muzzle_04` | `0x2C4B9924C9726F5B` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.5` | `[0.24, 0.25, 0.26, 1.0]` | long muzzle collar. Long thin sniper tube + long rifle collar + optic rail; close cousin of `barrel.long`. |
| `barrel.match` | `w_at_optic_rail_01` | `0x92D58CEB044949EA` | `[0.12, 0.022, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.65` | `[0.28, 0.29, 0.3, 1.0]` | long optic rail. Long thin sniper tube + long rifle collar + optic rail; close cousin of `barrel.long`. |
| `optic.reddot` | `w_at_optic_dot_01` | `0xB4AD11C631C9725E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Compact reflex dot; distinct optic model. |
| `optic.holo` | `w_at_optic_holo_01` | `0xF77ACA85F18EE28B` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Holographic sight; distinct optic model. |
| `optic.prism2x` | `w_at_optic_scope_01` | `0xD7B05D6162DE60B4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Compact prism scope body; close cousin of `optic.scope4x`. |
| `optic.scope4x` | `w_at_optic_scopeinner_01` | `0x0637A87ED5714078` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Compact inner scope tube; close cousin of `optic.prism2x` (different model). |
| `optic.scope8x` | `w_at_optic_scope_02` | `0xF09E8181C4147D97` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Long 8x scope tube; distinct. |
| `optic.thermal` | `w_at_optic_scope_03` | `0x834EF337349FB474` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Large thermal scope body; close cousin of `optic.nightvision`. |
| `optic.nightvision` | `w_at_optic_scope_04` | `0x753F5191CB07EBD3` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Large night-vision scope body; close cousin of `optic.thermal`. |
| `optic.canted` | `w_at_optic_dot_02` | `0x2D48AF9353473C8E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Small canted dot; close cousin of `optic.micro`. |
| `optic.micro` | `w_at_optic_dot_03` | `0x6810B273DC2A7CB0` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Micro dot; close cousin of `optic.canted`. |
| `underbarrel.angled` | `w_at_angledgrip_01` | `0xA74ECF99A94947BE` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Exact angled foregrip. |
| `underbarrel.vertical` | `w_at_vertgrip_01` | `0xFD15F6D15481C907` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Exact vertical foregrip. |
| `underbarrel.bipod` | `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` | `[0.02, -0.045, 0.035]` | `[0.1305262, 0.0, 0.0, 0.9914449]` | `0.55` | `[0.2, 0.21, 0.22, 1.0]` | left leg. Two mirrored short vertical grips tilted outward; close cousin of vertical grip. |
| `underbarrel.bipod` | `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` | `[0.02, -0.045, -0.035]` | `[-0.1305262, 0.0, 0.0, 0.9914449]` | `0.55` | `[0.2, 0.21, 0.22, 1.0]` | right leg (mirrored). Two mirrored short vertical grips tilted outward; close cousin of vertical grip. |
| `underbarrel.laser` | `w_at_pi_flashlight_01` | `0x6D6970233A9F59B6` | `[0.02, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.8` | `[0.22, 0.23, 0.25, 1.0]` | body. Pistol light body + red lens rail plate; generic lens/plate reuse only. |
| `underbarrel.laser` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.075, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.25` | `[0.75, 0.12, 0.1, 1.0]` | red lens block. Pistol light body + red lens rail plate; generic lens/plate reuse only. |
| `underbarrel.flashlight` | `w_at_flashlight_torch_01` | `0xE4D6B17B0C7070F5` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Exact rail flashlight body; distinct from laser (no red lens piece). |
| `underbarrel.sling` | `w_at_ar_magpull_01` | `0x695D3BFE97784E32` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single magazine pull loop as sling loop; no true sling model; loop reuse is intentional. |
| `laser.dbla` | `w_at_pi_flashlight_02` | `0x8308DB53EE7F1570` | `[0.02, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.8` | `[0.22, 0.23, 0.25, 1.0]` | Dedicated rail laser unit: flashlight body + mount + red lens rail plate; drives the spawned beam and dot. |
| `laser.dbla` | `w_at_flashlight_mount_02` | `0x0375EBE17329FB24` | `[0.0, -0.005, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.6` | `[0.2, 0.21, 0.22, 1.0]` | Dedicated rail laser unit: flashlight body + mount + red lens rail plate; drives the spawned beam and dot. |
| `laser.dbla` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.075, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.25` | `[0.75, 0.12, 0.1, 1.0]` | Dedicated rail laser unit: flashlight body + mount + red lens rail plate; drives the spawned beam and dot. |
| `magazine.extended` | `w_at_ar_mag_01a` | `0x53B519C645D811D7` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Standard box magazine; distinct model. |
| `magazine.drum` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.9` | `[0.22, 0.23, 0.24, 1.0]` | centre body. Four copies of wide quad-stack magazine stacked side/low; own key set; close cousin of `magazine.belt`. |
| `magazine.drum` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | `[0.0, -0.03, 0.035]` | `[0.0, 0.0, 0.0, 1.0]` | `0.7` | `[0.19, 0.2, 0.21, 1.0]` | left side stack. Four copies of wide quad-stack magazine stacked side/low; own key set; close cousin of `magazine.belt`. |
| `magazine.drum` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | `[0.0, -0.03, -0.035]` | `[0.0, 0.0, 0.0, 1.0]` | `0.7` | `[0.19, 0.2, 0.21, 1.0]` | right side stack. Four copies of wide quad-stack magazine stacked side/low; own key set; close cousin of `magazine.belt`. |
| `magazine.drum` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | `[0.0, -0.08, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.6` | `[0.16, 0.17, 0.18, 1.0]` | lower step. Four copies of wide quad-stack magazine stacked side/low; own key set; close cousin of `magazine.belt`. |
| `magazine.quickdraw` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Slim box magazine; distinct model. |
| `magazine.taped` | `w_at_ar_mag_01b` | `0x6C17BCE2292B16A6` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Long box magazine; close cousin of `magazine.extended` (different model). |
| `magazine.belt` | `w_at_ar_mag_02b` | `0x3E13518796C2DF97` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.9` | `[0.22, 0.23, 0.24, 1.0]` | centre body. Wide box magazine + two fanned slim blocks; own key set; close cousin of `magazine.drum`. |
| `magazine.belt` | `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` | `[0.0, -0.05, 0.025]` | `[0.0, 0.0, 0.1305262, 0.9914449]` | `0.65` | `[0.19, 0.2, 0.21, 1.0]` | upper fanned block. Wide box magazine + two fanned slim blocks; own key set; close cousin of `magazine.drum`. |
| `magazine.belt` | `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` | `[0.0, -0.1, -0.02]` | `[0.0, 0.0, -0.1305262, 0.9914449]` | `0.55` | `[0.16, 0.17, 0.18, 1.0]` | lower fanned block. Wide box magazine + two fanned slim blocks; own key set; close cousin of `magazine.drum`. |
| `stock.heavy` | `w_at_sg_shellsaddle_01` | `0x4F6CA2D3BB932971` | `[-0.1, 0.035, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.85` | `[0.25, 0.26, 0.27, 1.0]` | comb/body. Shell-saddle comb + rail-plate butt + angled-grip arm + rail cover; close cousin of `stock.light` and `stock.riser` (solid stocks). |
| `stock.heavy` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[-0.28, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.9` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Shell-saddle comb + rail-plate butt + angled-grip arm + rail cover; close cousin of `stock.light` and `stock.riser` (solid stocks). |
| `stock.heavy` | `w_at_angledgrip_02` | `0x170FFA4053F2C32C` | `[-0.13, -0.05, 0.0]` | `[0.0, 0.0, -0.1736482, 0.9848078]` | `0.65` | `[0.2, 0.2, 0.21, 1.0]` | lower arm. Shell-saddle comb + rail-plate butt + angled-grip arm + rail cover; close cousin of `stock.light` and `stock.riser` (solid stocks). |
| `stock.heavy` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[-0.285, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.6` | `[0.12, 0.12, 0.13, 1.0]` | butt/cheek rail. Shell-saddle comb + rail-plate butt + angled-grip arm + rail cover; close cousin of `stock.light` and `stock.riser` (solid stocks). |
| `stock.light` | `w_at_frontgrip_00` | `0xD4030E3F0D5FDCAE` | `[-0.09, 0.045, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.8` | `[0.25, 0.26, 0.27, 1.0]` | slim body. Front-grip body + side-rail butt + shotgun-rail arm; slim open stock; close cousin of `stock.heavy`. |
| `stock.light` | `w_at_rail_side_01` | `0x6BADA6643422BC3F` | `[-0.23, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.7` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Front-grip body + side-rail butt + shotgun-rail arm; slim open stock; close cousin of `stock.heavy`. |
| `stock.light` | `w_at_sg_rail_01` | `0xE3FE0FF7CC939E05` | `[-0.13, -0.04, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.45` | `[0.2, 0.2, 0.21, 1.0]` | horizontal arm. Front-grip body + side-rail butt + shotgun-rail arm; slim open stock; close cousin of `stock.heavy`. |
| `stock.folding` | `w_at_sg_opticmount_01` | `0xC8F8B8A277D027DB` | `[-0.11, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.8` | `[0.25, 0.26, 0.27, 1.0]` | hinge body. Shotgun optic-mount hinge + bottom-rail butt + choke-tube hinge; compact folding stock; no shared keys. |
| `stock.folding` | `w_at_rail_bottom_01` | `0xBDC7B93724BCB29D` | `[-0.24, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.7` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Shotgun optic-mount hinge + bottom-rail butt + choke-tube hinge; compact folding stock; no shared keys. |
| `stock.folding` | `w_at_sg_choke_01_d01` | `0xCEA5F0D1FB98FF80` | `[-0.02, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.3` | `[0.18, 0.18, 0.19, 1.0]` | folded hinge tube. Shotgun optic-mount hinge + bottom-rail butt + choke-tube hinge; compact folding stock; no shared keys. |
| `stock.riser` | `w_at_optic_riser_01` | `0xFB6C4BE3FB351B14` | `[-0.1, 0.055, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.9` | `[0.25, 0.26, 0.27, 1.0]` | raised cheek comb. Optic-riser cheek comb + side-rail butt + optic rail spine; close cousin of `stock.heavy` (raised comb). |
| `stock.riser` | `w_at_rail_side_02` | `0x40DE05266089B360` | `[-0.24, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.7` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Optic-riser cheek comb + side-rail butt + optic rail spine; close cousin of `stock.heavy` (raised comb). |
| `stock.riser` | `w_at_optic_rail_01` | `0x92D58CEB044949EA` | `[-0.13, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.7` | `[0.2, 0.2, 0.21, 1.0]` | rail spine. Optic-riser cheek comb + side-rail butt + optic rail spine; close cousin of `stock.heavy` (raised comb). |
| `stock.skeleton` | `w_at_optic_riser_02` | `0xECAA3DDD938E3DA1` | `[-0.12, 0.045, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.85` | `[0.25, 0.26, 0.27, 1.0]` | upper frame. Optic-riser top frame + bottom-rail lower frame + light-mount butt + light-mount brace; open skeleton frame. |
| `stock.skeleton` | `w_at_rail_bottom_02` | `0xC8E8D89D2330BC63` | `[-0.12, -0.045, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.75` | `[0.2, 0.2, 0.21, 1.0]` | lower frame. Optic-riser top frame + bottom-rail lower frame + light-mount butt + light-mount brace; open skeleton frame. |
| `stock.skeleton` | `w_at_sg_flashlight_mount_01` | `0x32EFFDE7555ABF8F` | `[-0.27, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.75` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Optic-riser top frame + bottom-rail lower frame + light-mount butt + light-mount brace; open skeleton frame. |
| `stock.skeleton` | `w_at_flashlight_mount_01` | `0xEF883DDC1A7FCF8F` | `[-0.06, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.25` | `[0.18, 0.18, 0.19, 1.0]` | front brace. Optic-riser top frame + bottom-rail lower frame + light-mount butt + light-mount brace; open skeleton frame. |
| `ammo.ap` | `w_ammo_50cal_rifle_01` | `0x12C072AD09F1662E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Heavy .50 rifle cartridge; close cousin of tracer/subsonic (rifle rounds, different models). |
| `ammo.hollow` | `w_ammo_50cal_pistol_01` | `0xE6E415CA374CB017` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Heavy pistol cartridge; distinct; shares model with tiny spent-case charm. |
| `ammo.tracer` | `w_ammo_556mm_01` | `0xE1BF485C64387F8B` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | 5.56 rifle cartridge; close cousin of ap/subsonic. |
| `ammo.rubber` | `w_ammo_12g_01` | `0xAB51288FCABF6BF8` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | 12g shell; shares shell model with tiny shell charm; distinct in ammo slot. |
| `ammo.subsonic` | `w_ammo_762mm_01` | `0x9CE1BA39D556F8D4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | 7.62 rifle cartridge; close cousin of ap/tracer; distinct model. |
| `charm.brass-olive` | `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` | `[0.0, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.18` | `[0.72, 0.55, 0.25, 1.0]` | brass link. Shotgun-follower link + magazine-follower olive disc; close cousin of `charm.medal` (round discs). |
| `charm.brass-olive` | `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` | `[0.0, -0.07, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.22` | `[0.38, 0.42, 0.28, 1.0]` | olive disc. Shotgun-follower link + magazine-follower olive disc; close cousin of `charm.medal` (round discs). |
| `charm.spent-case` | `w_at_ar_magpull_01` | `0x695D3BFE97784E32` | `[0.0, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.25` | `[0.35, 0.35, 0.34, 1.0]` | pull-loop ring. Pull-loop ring + heavy pistol cartridge as spent case; close cousin of `charm.shell` (ammo charms). |
| `charm.spent-case` | `w_ammo_50cal_pistol_01` | `0xE6E415CA374CB017` | `[0.0, -0.075, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.38` | `[0.62, 0.52, 0.32, 1.0]` | heavy pistol case. Pull-loop ring + heavy pistol cartridge as spent case; close cousin of `charm.shell` (ammo charms). |
| `charm.paracord` | `w_at_rail_side_01` | `0x6BADA6643422BC3F` | `[0.0, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.12` | `[0.24, 0.28, 0.18, 1.0]` | cord tail. Short side-rail tail + shotgun-rail wrapped bar; abstract cord; no true paracord charm model. |
| `charm.paracord` | `w_at_sg_rail_01` | `0xE3FE0FF7CC939E05` | `[0.0, -0.07, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.3` | `[0.32, 0.36, 0.22, 1.0]` | knotted wrap. Short side-rail tail + shotgun-rail wrapped bar; abstract cord; no true paracord charm model. |
| `charm.dogtag` | `w_at_rail_bottom_02` | `0xC8E8D89D2330BC63` | `[0.0, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.12` | `[0.5, 0.52, 0.54, 1.0]` | chain link. Long bottom-rail chain bar + bottom-rail tag plate; flat tag; unique pair. |
| `charm.dogtag` | `w_at_rail_bottom_01` | `0xBDC7B93724BCB29D` | `[0.0, -0.06, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.28` | `[0.62, 0.64, 0.66, 1.0]` | tag plate. Long bottom-rail chain bar + bottom-rail tag plate; flat tag; unique pair. |
| `charm.medal` | `w_at_optic_riser_02` | `0xECAA3DDD938E3DA1` | `[0.0, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.12` | `[0.55, 0.2, 0.18, 1.0]` | ribbon bar. Optic-riser ribbon bar + round muzzle cap as medal disc; close cousin of `charm.brass-olive`. |
| `charm.medal` | `w_at_pi_muzzle_03` | `0x781693403C9B71C6` | `[0.0, -0.065, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.22` | `[0.78, 0.64, 0.28, 1.0]` | round medal disc. Optic-riser ribbon bar + round muzzle cap as medal disc; close cousin of `charm.brass-olive`. |
| `charm.shell` | `w_at_sg_choke_01_d01` | `0xCEA5F0D1FB98FF80` | `[0.0, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.1` | `[0.62, 0.55, 0.35, 1.0]` | brass ring. Choke-tube ring + 12g shell; close cousin of `charm.spent-case`; shares 12g with `ammo.rubber`. |
| `charm.shell` | `w_ammo_12g_01` | `0xAB51288FCABF6BF8` | `[0.0, -0.065, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.45` | `[0.7, 0.18, 0.14, 1.0]` | 12g shell. Choke-tube ring + 12g shell; close cousin of `charm.spent-case`; shares 12g with `ammo.rubber`. |
| `paint.olive` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single flat rail-cover panel; close cousin of the other five paint panels (no full-body finish model). |
| `paint.worn` | `w_at_rail_side_01` | `0x6BADA6643422BC3F` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single short side-rail panel; close cousin of the other paint panels. |
| `paint.ranger` | `w_at_rail_side_02` | `0x40DE05266089B360` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single long side-rail panel; close cousin of the other paint panels. |
| `paint.desert` | `w_at_rail_bottom_01` | `0xBDC7B93724BCB29D` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single bottom-rail panel; close cousin of the other paint panels. |
| `paint.night` | `w_at_rail_bottom_02` | `0xC8E8D89D2330BC63` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single long bottom-rail panel; close cousin of the other paint panels. |
| `paint.rust` | `w_at_sg_rail_01` | `0xE3FE0FF7CC939E05` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Single shotgun-rail panel; close cousin of the other paint panels. |

The model audit checked all 54 add-on models against the 49 downloaded Sketchfab
sources in `meta.json` / `CREDITS.md` (repo copy:
[`docs/ASSET-CREDITS.md`](ASSET-CREDITS.md)). No LarpCity game file was read or
changed and the game was not booted. Totals: 54 add-on parts with exactly one
model; 48 third-party Sketchfab-derived GLBs and 6 paint code-shape GLBs
shipped; 49 downloaded sources (47 shipped, 2 unused spare alternatives:
`charm__dogtag-alt`, K. Piotrowski, CC0 and `stock__skeleton-alt`,
HEAVY_PAYLOAD, CC-BY); 0 parts with no model, more than one model or an unused
model; 16 multi-variant/multi-object source packs reduced to one chosen variant;
33 single rows / 21 composite recipes / 91 recipe models; 63 distinct game
models; 0 same-slot shared-key, identical key+offset or identical-recipe groups;
14 intentional cross-slot shared-key groups. Every other downloaded source is
shipped as exactly one part GLB, and no repo model is absent from `meta.json`.
The audit table records each part's source, author, licence, shipped file size,
triangles, chosen variant, runtime game model and status; the full source and
licence list is in [ASSET-CREDITS.md](ASSET-CREDITS.md).

Collision pass: before the fix there were 17 same-slot shared-key groups
covering 32 parts (including 8 groups with an identical key and offset and 4
exact duplicate recipe groups, 12 lookalike parts) and 13 cross-slot shared-key
groups, of which 9 made a part look wrong (stocks built from magazine models,
barrels from muzzle models, a stock from a bipod grip). All 17 same-slot and all
9 wrong cross-slot groups were fixed. The 14 remaining cross-slot groups are
listed above.

Audit fixes: (1) multi-variant source packs now keep exactly one chosen
variant/component in each GLB (16 files; the full chosen list is in
ASSET-CREDITS); (2) `barrel.heavy.glb` licence metadata changed from
`CC-BY-4.0` to `CC0-1.0` to match `meta.json`/`CREDITS.md`; (3) author metadata
for `muzzle.compensator` (Coozy), `optic.scope8x` (SpatialNeglect),
`optic.nightvision` (Dylusion), `charm.dogtag` (IU Indianapolis University
Library), `magazine.belt` (David Falke) and `muzzle.brake` (TriQMakar) now match
the download record, with the original Sketchfab author URL kept in `authorUrl`;
(4) all 48 third-party GLBs are now centred on their attachment origin, rotated
to their slot axis (X for muzzle/barrel/stock/optic/angled/bipod/flashlight/
laser; Y for ammo/charm/magazine/vertical/sling) and scaled to a realistic slot
size (for example 0.20 m suppressor, 0.41 m heavy barrel, 0.152 m Colt Python
barrel, 0.045 m compensator, 0.057 m 5.56 cartridge, 0.06 m charm); (5) the
offline viewer now reads `assets/models/*.glb` instead of old preview shapes and
seats each model at its slot mounting face; (6) docs state that the 48 Sketchfab
GLBs are offline-only (viewer, icons, audit) while the game spawns the keys in
`config-attachment-models.toml`; (7) runtime game model keys collide in no slot
and no wrong cross-slot reuse remains.

Runtime reachability: every one of the 54 add-on parts has an explicit row in
`config-attachment-models.toml`; every recipe model name is in the 76-name
`GAME_MODEL_NAMES` catalog and resolves to a non-zero 64-bit key. Native tests
`every_shipped_part_resolves_to_a_renderable_game_model`,
`every_shipped_part_recipe_passes_the_clamps_on_every_compatible_family`,
`editor_preview_uses_the_same_game_fitted_bounds_as_the_runtime`,
`shipped_part_glbs_never_override_the_game_model_preview` and
`no_two_parts_in_a_slot_share_a_model_key_and_offset` prove the config resolves
each part, the editor preview draws fitted game model bounds, self-check lists
the game model name/key, and no two parts in a slot share a model key at the
same offset or an identical recipe.

### Game model keys

These are the stock game model keys used by the recipes. The same table is read
by `tools/make-donor-part.ps1`:

| Game model | Key |
| --- | --- |
| `w_ammo_12g_01` | `0xAB51288FCABF6BF8` |
| `w_ammo_50cal_pistol_01` | `0xE6E415CA374CB017` |
| `w_ammo_50cal_rifle_01` | `0x12C072AD09F1662E` |
| `w_ammo_556mm_01` | `0xE1BF485C64387F8B` |
| `w_ammo_762mm_01` | `0x9CE1BA39D556F8D4` |
| `w_at_angledgrip_01` | `0xA74ECF99A94947BE` |
| `w_at_angledgrip_02` | `0x170FFA4053F2C32C` |
| `w_at_ar_mag_01a` | `0x53B519C645D811D7` |
| `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` |
| `w_at_ar_mag_01b` | `0x6C17BCE2292B16A6` |
| `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` |
| `w_at_ar_mag_02b` | `0x3E13518796C2DF97` |
| `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` |
| `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` |
| `w_at_ar_magpull_01` | `0x695D3BFE97784E32` |
| `w_at_ar_muzzle_01` | `0x5B7377764C2D77FB` |
| `w_at_ar_muzzle_02` | `0x27F7FC5A2DA5BBB5` |
| `w_at_ar_muzzle_03` | `0x14D8E6938BDB2FF4` |
| `w_at_ar_muzzle_04` | `0x2C4B9924C9726F5B` |
| `w_at_flashlight_mount_01` | `0xEF883DDC1A7FCF8F` |
| `w_at_flashlight_mount_02` | `0x0375EBE17329FB24` |
| `w_at_flashlight_torch_01` | `0xE4D6B17B0C7070F5` |
| `w_at_frontgrip_00` | `0xD4030E3F0D5FDCAE` |
| `w_at_optic_dot_01` | `0xB4AD11C631C9725E` |
| `w_at_optic_dot_02` | `0x2D48AF9353473C8E` |
| `w_at_optic_dot_03` | `0x6810B273DC2A7CB0` |
| `w_at_optic_holo_01` | `0xF77ACA85F18EE28B` |
| `w_at_optic_rail_01` | `0x92D58CEB044949EA` |
| `w_at_optic_riser_01` | `0xFB6C4BE3FB351B14` |
| `w_at_optic_riser_02` | `0xECAA3DDD938E3DA1` |
| `w_at_optic_scope_01` | `0xD7B05D6162DE60B4` |
| `w_at_optic_scope_02` | `0xF09E8181C4147D97` |
| `w_at_optic_scope_03` | `0x834EF337349FB474` |
| `w_at_optic_scope_04` | `0x753F5191CB07EBD3` |
| `w_at_optic_scopeinner_01` | `0x0637A87ED5714078` |
| `w_at_pi_flashlight_01` | `0x6D6970233A9F59B6` |
| `w_at_pi_flashlight_02` | `0x8308DB53EE7F1570` |
| `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` |
| `w_at_pi_muzzle_02` | `0x5A4558BA50A037BB` |
| `w_at_pi_muzzle_03` | `0x781693403C9B71C6` |
| `w_at_pi_railplate_01` | `0x80B85DB478F24734` |
| `w_at_pi_suppressor_01` | `0x70E99EEAABEE0EC2` |
| `w_at_pi_suppressor_02` | `0x8C6D4D18F1E21EEA` |
| `w_at_rail_bottom_01` | `0xBDC7B93724BCB29D` |
| `w_at_rail_bottom_02` | `0xC8E8D89D2330BC63` |
| `w_at_rail_side_01` | `0x6BADA6643422BC3F` |
| `w_at_rail_side_02` | `0x40DE05266089B360` |
| `w_at_railcover_01` | `0xD0E5BF5AA7647028` |
| `w_at_sg_choke_01` | `0xA3259A0F13F1EE23` |
| `w_at_sg_choke_01_d01` | `0xCEA5F0D1FB98FF80` |
| `w_at_sg_flashlight_mount_01` | `0x32EFFDE7555ABF8F` |
| `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` |
| `w_at_sg_opticmount_01` | `0xC8F8B8A277D027DB` |
| `w_at_sg_rail_01` | `0xE3FE0FF7CC939E05` |
| `w_at_sg_shellsaddle_01` | `0x4F6CA2D3BB932971` |
| `w_at_sg_suppressor_01` | `0x85FCDA235B7BAEFC` |
| `w_at_sr_muzzle_01` | `0x8046283AB7C785F0` |
| `w_at_sr_suppressor_01` | `0x50A8424114BF496B` |
| `w_at_sr_suppressor_02` | `0x304EA98309C88C16` |
| `w_at_suppressor_01` | `0xC24135E1915DE3E9` |
| `w_at_suppressor_02` | `0x704E832B13D9F9B8` |
| `w_at_vertgrip_01` | `0xFD15F6D15481C907` |
| `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` |

`python3 tools/model_audit.py check` validates all 62 GLBs (54 add-on + 8 stock
defaults), the catalogue/index mapping, the 49-source cross-check, chosen-variant
metadata, bounds, centring, slot scale and orientation, every recipe row, and
that no two parts in a slot share a model key at the same offset or have an
identical recipe. `python3 tools/model_audit.py report` writes the full generated
reports to `tools/parts-viewer/model-audit.md` and
`tools/parts-viewer/part-models.md`.

## Stream override and custom mesh options

### Stream override

Checked on 16 December 2026 from public source only. No game was started and no
game file was read, changed or moved. Claims are marked **[proven]** or
**[likely]**. This is option 1 from the custom mesh research below, built into
Bolt-On's own plugin. It does not touch BBC-mods, `xinput1_4.dll` or any game
file. It is off by default.

What VISE does (source reading: `letilav0/VISE`, MIT,
`plugins/vise-vfs/src/stream_hook.cpp`, `stream_index.hpp`,
`docs/vfs-modding-guide.md` and `docs/re-deep/rage9-fidevice-vfs-1.0.2.1.md`;
RVAs are for stock build 1.0.2.1, `game_scarlett_master.exe`, the same build
BBC-mods and Bolt-On target):

| Item | RVA / offset | What it does | Status |
| --- | --- | --- | --- |
| `strPackfileManager::RegisterStreamingFile` | `+0x0258_E220` | `uint32_t* (uint32_t* outStrIndex, uint32_t handle)`; called when a packfile asset is registered. 16-byte prologue `41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 48`. | **[proven, VISE source]** |
| `RawStreamer::sm_Instance` | `+0x07BC_7FC0` | Global pointer to the `RawStreamer` singleton (collection 0); vtable checked against `base + 0x0631_CDD0`. | **[proven, VISE source]** |
| `fiCollection::GetCollection` | `+0x04EF_C9F0` | `void* (void* registry, uint32_t handle)`; registry global at `+0x098D_4B30`. Resolves the collection for a packfile handle. | **[proven, VISE source]** |
| `RawStreamer`/`fiCollection` vtable `+0x2A8` | `GetEntryIndex(this, const char* path) -> uint16_t` | Registers a loose local UTF-8 disk path and returns an entry index; `0xFFFF` on failure. | **[proven, VISE source]** |
| vtable `+0x2B0` / `+0x2B8` | `GetHash32` / `GetHash64` | JOAAT32 and MurmurHash3-64 of the lowercase filename stem. | **[proven, VISE source]** |
| vtable `+0x2C0` | `GetFileTypeId` | Streaming file type id `0..254`; `0xFF` means unknown extension. | **[proven, VISE source]** |
| vtable `+0x308` | `IsResource` | Non-zero when the file starts with `RSC8`; not needed for this stock-only path. | **[proven, VISE source]** |

A stock asset is replaced like this: VISE scans its stream folder and keeps each
file's local UTF-8 path, lowercase stem and extension; it ignores symlinks, `..`,
control characters, paths over 250 bytes, and `.txt`/`.md`/`.ini`/`README` files
**[proven]**. At the first packfile registration it calls `GetEntryIndex` for
each file, reads `(file type id, hash32, hash64)` from `RawStreamer`, and stores
them. In the `RegisterStreamingFile` detour, for a packfile handle
(`handle >> 16 != 0`) it asks `fiCollection::GetCollection` for the asset's
`(type id, hash32, hash64)`; on a match it calls the original with the
`RawStreamer` entry index (collection 0) instead of the packfile handle; other
handles pass through unchanged **[proven]**. VISE also has a later "late
replacement" pass (`GetStreamingModuleByTypeId` `+0x055A_EC90`, `MakeStrIndex`
`+0x04D9_EDB0`, `IsLoaded` `+0x04E5_1F40`, `SetObjectHandle` `+0x0556_1790`,
`SetResourceFlag` `+0x055A_EC40`) for missed or new add-on names; Bolt-On does
not use it. Calling `RegisterStreamingFile` for an already loaded asset trips an
`int3` at `0x0258_E3B2`; the stock-only detour only swaps the handle passed to
the original at mount time, so it never calls `RegisterStreamingFile` itself and
never mutates a loaded slot.

VISE expects `mods/stream/` next to the runner and `<stock asset name>.<ext>`
(for a drawable, `<name>.zdr`); the lowercase stem is hashed by `RawStreamer`,
so the name must be the exact stock model name. The `.zdr` is a loose RAGE9
resource: the 16-byte `RSC8` header followed by the system and graphics parts.
VISE's `scripts/stream-prop/` writes it from OpenRAGE's decoded `.#dr` donor plus
a new mesh **[proven]**. It replaces the stock asset before it loads and skips
an asset that is already loaded. VISE's live verification lists LarpCity as
verified for the runtime VFS and stream layer on 1.0.2.1 **[proven, VISE docs;
not re-run here]**.

Bolt-On's implementation is in `native/bolt-on-mod/src/stream.rs`, installed
from `bbc_mod_init`:

- Reads `[stream_overrides]` from `<Larp>\mods\BoltOn\config.toml` (`enabled`,
  `models`), once at start. It is off by default:
  ```toml
  [stream_overrides]
  enabled = false
  models = []
  ```
  `enabled` (`true`/`false`, default `false`) is the master switch; when false
  no hook is installed even if files exist. `models` is a list of quoted stock
  model names (lowercase, no extension) to replace with
  `<Larp>\mods\BoltOn\stream\<name>.zdr`. Only names in the stock model
  catalogue with a non-empty `.zdr` file of 64 MiB or less become active.
  Unknown, unlisted, empty, oversized or non-`.zdr` files are logged as warnings
  and ignored. The parser ignores every other `config.toml` section, so the
  loadout editor and config sets do not touch this table. Restart after changing
  it.
- Maps each active file to the stock 64-bit model key of that name
  (`model_key64(name)`), the key Bolt-On already spawns. With `enabled = false`
  or no active file, nothing is hooked.
- With a file ready, it checks the exact 16-byte prologue at `+0x0258_E220`,
  makes the iced-x86 detour plan with Bolt-On's own planner, and places the
  detour through Bolt-On's existing thread-safe patch. No hook is placed in
  BBC-mods or `xinput1_4.dll`.
- At the first packfile registration the detour checks the `RawStreamer`
  singleton (`vtable == base + 0x0631_CDD0`), binds each active file through
  `GetEntryIndex`, reads `(type id, hash32, hash64)` and swaps matching packfile
  handles to the `RawStreamer` handle. If the singleton is not ready it retries
  on later calls and gives up after 200 attempts with one log line.
- F5 adds one line per fitted part model:
  `stream override: installed=<yes|no> file=<present|absent> will_use=<our mesh|stock model>`.

The detour is written from VISE source but has **not run in the game**. Whether
the LarpCity 1.3.1 executable bytes and `RawStreamer` state match the VISE
1.0.2.1 checks is **[likely]** until a real PC confirms the log lines.

To use it:

1. Put one cooked `.zdr` per stock model in
   `<Larp>\mods\BoltOn\stream\`, named after the stock model (for example
   `w_at_pi_suppressor_01.zdr`).
2. In `<Larp>\mods\BoltOn\config.toml`, set:
   ```toml
   [stream_overrides]
   enabled = true
   models = ["w_at_pi_suppressor_01"]
   ```
3. Restart the game. Check `logs\bolt-on.log` for `stream override: ...` lines:
   `hook placed at +0x258E220; N replacement(s) enabled` means the patch is in;
   `bound N replacement file(s) to RawStreamer` means the game accepted our
   file; `game bytes do not match ...` or `hook not placed` means only the
   override is off. On mismatch:
   `stream override hook scan failed ... override disabled only, mod keeps running`.
4. Run F5. Each fitted part says whether the override is installed, the file is
   present, and whether the game will use our mesh or the stock model.

Limits: one model per part, one file per stock model name. A replaced stock
model changes every object that uses that stock model, on every gun, not only
Bolt-On parts. The file must be a cooked RAGE9 `.zdr` built on a stock donor
drawable; the free Sketchfab GLBs are not `.zdr` files (build new geometry with
VISE's `stream-prop.py --replace` or OpenRAGE on the user's own donor). The
donor's shaders, textures, bounds and LOD distances are kept; expect the donor's
look unless the builder changes materials or textures. Already loaded assets are
not replaced; restart after changing files or config. No `.rpf` or other game
file is written, renamed or deleted. A replaced stock model changes every object
using it, on every gun. No game file is written. `tools/make-donor-part.ps1`
builds a donor `.zdr`; its model key lookup reads the game model keys table in
this guide.

### Custom mesh options

Research notes, 16 December 2026; read-only on the game: no game file was read,
changed or moved and the game was not started. Claims are marked **[proven]**,
**[likely]** or **[unknown]**. Goal: show our own free Sketchfab GLB part models
(`assets/models/*.glb`) on the held gun in LarpCity while Bolt-On runs as a
BBC-mods plugin. Nate's rule: the high-detail free models must really look
right on the gun in game. Sources checked: `heylyfe/larphook-bolt-on` at
`052281b`, `fxceless/bbc-mods` public `main` (`loader/`, `src/`, `mods/*`),
`itimoreo/rhaihook` (`src/overlay.rs`, `src/hook.rs`), `letilav0/VISE` (`docs/`,
`scripts/stream-prop/`, `plugins/vise-vfs/`), `ragetools/openrage` docs,
`ClumsyPandal1/ML6` README, `larpcity/larp` issue #2270 and
`smokingonthatgeorgebush/larp-model-swap`.

Already proven in Bolt-On: it spawns one or more `CObject`s per fitted part by
64-bit model key through BBC-mods checked calls (`LookupModelByKey` `+0x000B_F810`,
`CModelRequest::Request` `+0x016F_74F0`, `strModelRequest::Request` `+0x007A_0F90`,
`CObjDataInit`, `CObjCreateSync`, `CObjAddWorldSync`, `GameWorldAdd`,
`SetEntityMatrixFast`, `QueueDestroyObject`). Parts follow the gun bone or box
edge; runtime tint is a no-op. The engine was checked for a path-based mesh
loader and none was found: every spawned model is a cooked model resolved by a
64-bit key (MurmurHash3_x64_128 low half of the model name). The GLBs draw only
in the offline viewer, icons and audit. The initial fallback mapped 54 parts to
76 real stock attachment names, with composite recipes of 2 to 4 models; it
works, but it is stock game shapes, not our GLBs.

BBC-mods exposes to a plugin: `loader/` (`xinput1_4.dll`) is an XInput forwarder
that patches `larp.exe`'s `LoadLibraryExW` IAT slot and catches the mapped title
image (`game_scarlett_master.exe`, build 1.0.2.1); it loads `bbc_mods.dll` and
`<larp>\mods\*.dll` right before title entry. Plugin entry:
`bbc_mod_init(base: usize, tls_index: u32)`. SDK seen by plugins:
`bbc_sdk_version`, `bbc_sdk_log`, `bbc_sdk_register_switch`. Internal
`src/host.rs` has inline-detour helpers `detour`/`detour_rip` and a 5-byte
call-site redirect `call_site` that bundled mods use to hook game functions at
checked RVAs with byte checks. BBC-mods has **no** hook on `IDXGISwapChain::Present`
/ `Present1`, `ResizeBuffers`, DXGI, D3D11 or D3D12 device/swap-chain creation;
the renderer, draw submission, materials or shaders; or entity draw/GPU mesh
buffers. The only render-adjacent data its bundled mods read is the camera frame
(`mods/first-person`, `mods/intimacy/src/camera.rs`): `camManager::Update`
`+0x00C6_C630`, the `PropagateFrame` call site, and `camFrame` fields at
`+0x00/+0x10/+0x20` (right/forward/up), `+0x30` (pos), `+0x50` (fov), `+0x54`
(near). No material API is exposed. VI CBBE changes skin by cooked texture hashes
and shader parameters, not meshes; the chainsaw mod spawns an existing cooked
model (`prop_am_chainsaw_01a`) as a `CObject`. RhaiHook's overlay
(`src/overlay.rs`) is a separate topmost layered window painted with Direct2D,
click-through, over the game's window; it does not hook the swap chain and has
no 3D depth. So a BBC-mods plugin can place any inline detour it wants (Bolt-On
already does its own iced-x86 placement), but gets no ready render hook. VISE, a
different loader, hooks DX12 (`Present1` / `ResizeBuffers1`) for its 2D ImGui
menu, and its `vise-vfs.asi` hooks `strPackfileManager::RegisterStreamingFile`
(`RVA 0x0258E220`) and binds loose RAGE9 stream files through
`RawStreamer::sm_Instance` (`RVA 0x07BC7FC0`).

Options, ranked by chance of success against effort:

| Rank | Option | Chance it shows our GLB | Effort | Main risk | Verdict |
| ---: | --- | --- | --- | --- | --- |
| 1 | Stream-file override of the stock attachment model: build a cooked `.zdr` from our mesh on a stock donor and replace the stock model by name with VISE-style `mods/stream/<model>.zdr`, so Bolt-On's existing spawn path shows it | High **[likely]** | Medium | Loader clash: VISE and BBC-mods both need `bin\xinput1_4.dll` **[proven]**; donor textures/colour limits | Try first |
| 2 | Same stream override, but geometry built by OpenRAGE `mesh import` from our GLB into a donor drawable, then converted for the stream hook | Medium-high **[likely]** | Medium-high | OpenRAGE writes a loose `.#dr`, VISE wants `.zdr`; the hand-off is unproven **[unknown]** | Try after 1 if 1 works |
| 3 | Own overlay renderer: hook `Present`, read camera frame and gun matrix, draw our mesh with our own D3D12 code | Draws: Medium. Looks right: Low | High | No game depth buffer, so no real occlusion; lighting/material mismatch; duplicate Present hooks; DX12 frame-ring work | Backup only |
| 4 | Runtime 64-bit model entry added from a file by our plugin | Medium **[likely]** | High | This is what option 1 does at startup, with a working implementation already public | Do not build separately |
| 5 | In-memory mesh override: find the loaded model's vertex/index buffers or model info and swap to a GLB mesh | Low on Windows **[unknown]** | Very high | GPU hang (seen on PS5 with multi-meshlet meshes), driver crash, per-build offsets | Do not try now |
| 6 | Keep building parts from stock game models (current recipe fallback) | Proven, but not our GLBs | Zero | None; shape is only a look-alike | Keep as fallback |

Option 1 details: if the game streams our mesh under the same model name (for
example `w_at_pi_suppressor_01`), every fitted part using that model shows our
mesh; no new key and no spawn-path change. VISE's `vise-vfs.asi` does this from
a folder via `mods/stream/<name>.zdr` without `.rpf` rewrite or game-file edit.
VISE's `scripts/stream-prop/stream_prop.py --replace` builds
`mods/stream/<donor model>.zdr` from a Wavefront OBJ using a donor drawable the
user extracts from their own game with OpenRAGE; the donor keeps shaders and
textures, the mesh/bounds/LOD distances come from the OBJ **[proven, VISE source
and PR #266]**. The `--replace` path was seen in game on 1.0.2.1 by the PR
author; the new-name `.ztyp` add-on path was only covered by unit tests. Work
needed: extract one donor drawable per stock attachment model with OpenRAGE,
convert each part GLB to OBJ (metres, +Z up, +Y front), run `stream_prop.py
--replace` (colours are matte palette swatches, one-spot donor textures, or OBJ
UVs on a donor shader), and put `.zdr` files in `mods/stream/`. The real blocker
is the loader clash: VISE and BBC-mods both need `bin\xinput1_4.dll`; VISE docs
say two frameworks cannot own it at once and installing VISE backs up the
existing one, which would silently stop BBC-mods and Bolt-On. Ways round it:
port the stream hook into our BBC-mods side (VISE is MIT C++, about 5.6k lines
across `plugins/vise-vfs/src/`; for stock replacement only two hooks are needed,
`RegisterStreamingFile` `+0x0258_E220` and the `RawStreamer` bind `+0x07BC_7FC0`,
plus index/startup timing; Bolt-On already has a checked iced-x86 planner and
BBC-mods plugins can place inline detours; effort is a few days, not a rewrite
**[likely]**), or run VISE as the only `xinput1_4.dll` and load Bolt-On another
way (more work **[likely]**). Other risks: the Sketchfab GLBs carry their own
PBR textures but `stream_prop.py` does not carry them; expect exact geometry
with flat matte palette colours or donor textures, not a full PBR match (donor
`.ztd` replacement is **[unknown]**). Donor archetype bounds and LOD distances
are copied; keep each part near donor size. Replacing a stock model changes
every object with that model on every gun. A stream folder used to cause a long
black screen at startup; VISE fixed that with a readable-region cache in 0.5.2+;
swapping an already-loaded asset is skipped, so restart the game **[proven, VISE
PR #271 and docs]**. No `.rpf` is rewritten and no game file edited, so the
archive-signature problem in OpenRAGE's guide does not apply **[likely]**.

Option 2: OpenRAGE `openrage-cli mesh import` reads `.gltf`/`.glb`/`.fbx` and
replaces geometry in an existing drawable; the donor's channel set, materials,
textures, skeleton and box stay, vertex/index buffers come from our mesh, over
65,535 vertices is cut, and geometry count must match the donor. It does not
author a drawable from scratch and never writes into the archive it read
**[proven, OpenRAGE docs]**. Whether its saved loose `.#dr` is byte-compatible
with VISE's `mods/stream/<name>.zdr` or needs conversion is **[unknown]**;
VISE's `zdr.py` follows OpenRAGE's `drawable6.rs` and reads files "as OpenRAGE
extracts them". It may keep more materials and UV detail than option 1, so try
it only after option 1 shows the stream hook works.

Option 3: place an inline detour on `IDXGISwapChain3::Present` / `Present1`
(DXGI vtable, not a game function) and draw our GLB mesh with our own D3D12
pipeline or a small 3D pass beside an ImGui overlay. Camera data could come
from the verified `camFrame` offsets above or a view matrix; gun world matrix
comes from the gun entity matrix and `attach:<slot>` bone. VISE shows a DX12
`Present1` hook works in this game on LarpCity 1.0.2.1 for 2D UI **[proven,
VISE docs]**. Why low: no game depth buffer, so parts draw over the gun and
walls (reading depth is **[unknown]**); lighting/materials come from our shader
and will not match sun, shadows, fog or finish; frame timing must match
back-buffer format, resize and tearing and not fight VISE, ReShade, DLSS or
frame generation (VISE docs warn about competing `Present` hooks); per-frame
render-thread work risks crashes; effort is high (D3D12 device objects,
pipeline, mesh upload, camera/depth work, new hook family), and even if it
draws it is unlikely to pass the "looks right" bar. Backup only.

Option 4: there is no proven "load this GLB as a new 64-bit model key at
runtime" call; earlier work found no path-based loader. Option 1 already places
files under a stream folder and lets the game's streaming module register or
swap them before load, so building a separate loader is not worth it.

Option 5: on PS5 RAGE 9, ML6 allocates GPU buffers and bindless vertex
descriptors and swaps a stock drawable's buffers; one-meshlet custom meshes and
verbatim stock clones ran crash-free, a multi-meshlet custom mesh caused a GPU
hang, and held hero weapons use a separate drawable path that is still not
mapped **[proven, ML6 README]**. Windows addresses, GPU allocator and descriptor
path are not published in usable form **[unknown]**; our 47 GLBs are
multi-mesh/high-detail, the failing case. Risk: GPU hang/hard crash, per-build
offsets, high effort; not recommended now.

Option 6: recipes of stock game models are already shipped and tested (54
parts, 91 recipe models from 76 stock attachment names). Keep as the
always-working fallback for any part whose custom mesh fails or is not built.

Related work that does not do custom meshes: `bbc-wardrobe` (`model_swap.rs`)
and `larp-model-swap` swap a model-table or archetype entry in memory from one
stock cooked model to another, with no custom geometry **[proven, their
README/source]**; `larpcity/larp` issue #2270 says the LARP compatibility layer
has no RPF9 asset overlay or model replacement pipeline and a maintainer says
the repo cannot carry or distribute game assets; OpenRAGE `mods/` loader and
RPF patching edit archives on disk and need a loader switch for rebuilt
archives, which conflicts with "never edit game files" and the streaming folder
needs none of it.

Cheap test that proves or kills option 1 fast: do this on a **throwaway copy**
of the LarpCity folder, not the main install, and without BBC-mods for the first
run. (1) Extract one donor attachment drawable from the test copy with OpenRAGE,
for example `w_at_pi_suppressor_01.#dr` and its archetype file. (2) Make one
simple OBJ (or convert `muzzle.compensator.glb` to OBJ). (3) Run
`py -I scripts/stream-prop/stream_prop.py --obj test.obj --name test --replace --donor-dr donor/w_at_pi_suppressor_01.#dr --donor-typ donor/<archetype>.#typ --out <test Larp>\bin\mods\stream`.
(4) Install VISE on the test copy, start it, fit the stock suppressor on a gun
(or use the VISE menu to spawn the part), and look at it. Check `vise.log` for
`[stream:...] w_at_pi_suppressor_01.zdr`. (5) Pass: the suppressor shows our
mesh with donor colours. Fail: flat grey, stock shape, or a stream error in
`vise.log`. If it passes, the only open problem is the loader clash; then port
the two stream hooks into a small BBC-mods plugin (or Bolt-On itself) on the
same test copy with BBC-mods installed and look for the same `[stream:...]` line
and mesh. If that passes too, build all parts.

Recommendation: try option 1 first: stream-file override of the stock
attachment model Bolt-On already spawns, with the mesh built on a stock donor.
It keeps the game's own render path, so depth, lighting and following the gun
work for free. Plan for the `xinput1_4.dll` clash between VISE and BBC-mods:
port the stream hooks into our BBC-mods side (VISE is MIT, two hooks for stock
replacement), or replace BBC-mods with VISE as loader. Do not start an overlay
renderer or in-memory mesh patch until the stream test has been tried.

Credits and licences: Bolt-On and BBC-mods GPL-3.0-or-later; VISE MIT
(letilav0); OpenRAGE open source (ragetools); RhaiHook GPL-3.0-or-later
(itimoreo); ML6 GPL-3.0 (ClumsyPandal1). No game file, asset or repacked archive
is included in this plan. Part models stay the free Sketchfab models already
credited in [ASSET-CREDITS.md](ASSET-CREDITS.md); keep all credits and licences.

## Part catalogue and plan model

The catalogue and plan maths live in `tools/bolt-on-gui/catalogue.json`,
`main.lua` and the generated Rust catalogue. Tests and `node verify.js` keep the
copies equal: names, prices, effects, conditional effects, tags, cosmetic and
default flags and fit rules.

### Stat model and slots

All values are percent change against the unmodified gun. No game stat is
invented. A gun with no attachment is 100 in every percent field.

| Field | Unit | Better when | Notes |
| --- | --- | --- | --- |
| `damage` | % | higher | | |
| `rate` | % | higher | shots per second |
| `recoil` | % | lower | kick |
| `spread` | % | lower | bullet spread |
| `range` | % | higher | damage holds at distance |
| `ads` | % | lower | time to aim down sights |
| `reload` | % | lower | | |
| `noise` | % | lower | radius where the shot is heard |
| `capacity` | % | higher | rounds, rounded down, minimum 1 |
| `move` | % | higher | walk speed while aiming |
| `zoom` | x | context | absolute, not a percent |
| `pen` | 0..3 | context | penetration through cover |

Percent fields add up. `zoom` and `pen` take the value of the item that sets
them. `when` limits an effect: `always`, `hip` (only when not aiming) or
`braced` (only when prone or on cover). Every part has a cost: each non-default
item makes at least one field worse than 100, so no part is a pure upgrade.
Example: `recoil -12` and `recoil -14` give `-26`, so the final value is `74`.

Ten slots per gun, one item in each: `muzzle`, `barrel`, `optic`,
`underbarrel`, `laser`, `magazine`, `stock`, `ammo`, `charm`, `paint`. The
`laser` slot is the dedicated rail/underbarrel laser unit; its fitted part
spawns the visible in-game beam and dot described under [Laser](#laser). `charm`
and `paint` are cosmetic and change no stat. There is no wear, no durability
and no cleaning. Attachments are permanent once bought.

### Fit rules

Each gun has a family tag. The legacy planner chooses the family; the current
plugin and editor use each gun's class from [Gun registry](#gun-registry), whose
rules build on these family rules.

| Slot | pistol | smg | rifle | sniper | lmg | shotgun |
| --- | --- | --- | --- | --- | --- | --- |
| muzzle | yes | yes | yes | yes | yes | yes |
| barrel | no | yes | yes | yes | yes | no |
| optic | yes | yes | yes | yes | yes | yes |
| underbarrel | no | yes | yes | yes | yes | no |
| laser | no | yes | yes | yes | yes | no |
| magazine | yes | yes | yes | yes | yes | no |
| stock | no | yes | yes | yes | yes | no |
| ammo | yes | yes | yes | yes | yes | yes |
| charm, paint | yes | yes | yes | yes | yes | yes |

Two more rules on top of the family rules:

- `barrel.short` refuses `underbarrel.bipod`.
- `magazine.drum` refuses `stock.folding`.

### Catalogue

Format: price in game money, then only the fields the item changes. Stock parts
have no effect. Conditional fields use the `when` key. `—` means no tag.

| Part | Name | Price | Slot | Effects | Tags |
| --- | --- | ---: | --- | --- | --- |
| `muzzle.none` | Bare muzzle | 0 | muzzle | no change | — |
| `muzzle.suppressor` | Suppressor | 1400 | muzzle | damage -8; recoil -12; range -12; ads +6; noise -55; move -3 | — |
| `muzzle.oilcan` | Oil-can suppressor | 140 | muzzle | damage -5; recoil -6; range -18; ads +3; noise -45; move -1 | `junk` |
| `muzzle.compensator` | Compensator | 250 | muzzle | recoil -18; spread +6; noise +8; ads +2; move -1 | — |
| `muzzle.brake` | Muzzle brake | 400 | muzzle | recoil -24; spread +5; noise +25; move -2 | — |
| `muzzle.flashhider` | Flash hider | 30 | muzzle | spread -6; recoil -4; noise +5 | — |
| `muzzle.choke` | Shotgun choke | 300 | muzzle | spread -10; range +8; ads +5; move -1 | — |
| `barrel.none` | Stock barrel | 0 | barrel | no change | — |
| `barrel.long` | Long barrel | 900 | barrel | range +18; damage +6; ads +10; move -4; noise +8 | — |
| `barrel.short` | Short barrel | 350 | barrel | ads -12; move +5; range -14; spread +8; noise +5 | — |
| `barrel.heavy` | Heavy barrel | 800 | barrel | recoil -14; spread -8; ads +12; move -6 | — |
| `barrel.light` | Light barrel | 600 | barrel | move +8; ads -6; recoil +8; spread +4 | — |
| `barrel.match` | Match barrel | 850 | barrel | spread -10; range +8; ads +4; move -2 | — |
| `optic.irons` | Iron sights | 0 | optic | zoom 1 | — |
| `optic.reddot` | Red dot | 150 | optic | zoom 1.2; ads -8; spread -4; move -2 | — |
| `optic.holo` | Holographic sight | 300 | optic | zoom 1.4; ads -6; spread -5; move -2 | — |
| `optic.prism2x` | 2x prism | 500 | optic | zoom 2; ads +4; spread -8; range +10 | — |
| `optic.scope4x` | 4x scope | 700 | optic | zoom 4; ads +14; spread -14; range +25 | — |
| `optic.scope8x` | 8x scope | 1100 | optic | zoom 8; ads +28; spread -18; range +40; move -4 | — |
| `optic.thermal` | Thermal scope | 2200 | optic | zoom 3; ads +16; range +30; spread -10; move -4 | `heat` |
| `optic.nightvision` | Night vision | 1300 | optic | zoom 1.6; ads +4; move -2; spread -2; range +8 | `dark` |
| `optic.canted` | Canted sight | 90 | optic | ads -6; spread -2; move -1 | — |
| `optic.micro` | Micro red dot | 110 | optic | zoom 1.1; ads -7; spread -1; move -1 | — |
| `underbarrel.none` | Nothing | 0 | underbarrel | no change | — |
| `underbarrel.angled` | Angled grip | 250 | underbarrel | recoil -8; spread -4; ads -5; move -2 | — |
| `underbarrel.vertical` | Vertical grip | 220 | underbarrel | recoil -14; spread -2; ads +4; move -2 | — |
| `underbarrel.bipod` | Bipod | 400 | underbarrel | ads +10; move -8; braced: recoil -30, spread -10 | — |
| `underbarrel.laser` | Laser | 200 | underbarrel | move -1; hip: spread -18 | `beam` |
| `underbarrel.flashlight` | Flashlight | 120 | underbarrel | move -2 | `light` |
| `underbarrel.sling` | Sling | 60 | underbarrel | ads -6; move +2; reload +5 | `swap` |
| `laser.none` | No laser | 0 | laser | no change | — |
| `laser.dbla` | DBLA laser | 300 | laser | spread -5; move -1 | `beam` |
| `magazine.standard` | Standard magazine | 0 | magazine | no change | — |
| `magazine.extended` | Extended magazine | 380 | magazine | capacity +60; reload +12; move -2 | — |
| `magazine.drum` | Drum magazine | 1200 | magazine | capacity +150; reload +45; ads +12; move -10 | — |
| `magazine.quickdraw` | Quick-draw magazine | 300 | magazine | reload -25; capacity -15 | — |
| `magazine.taped` | Taped pair | 40 | magazine | capacity +100; reload +40; move -4 | `junk` |
| `magazine.belt` | Belt box | 700 | magazine | capacity +100; reload +20; ads +3; move -5 | — |
| `stock.standard` | Stock stock | 0 | stock | no change | — |
| `stock.heavy` | Heavy stock | 550 | stock | recoil -20; ads +14; move -8 | — |
| `stock.light` | Light stock | 420 | stock | ads -12; move +6; recoil +10 | — |
| `stock.folding` | Folding stock | 300 | stock | ads -8; move +4; recoil +6 | `fold` |
| `stock.riser` | Cheek riser | 260 | stock | spread -8; range +8; ads +4 | — |
| `stock.skeleton` | Skeleton stock | 480 | stock | move +7; ads -6; recoil +4 | — |
| `ammo.standard` | Standard ammo | 0 | ammo | pen 1 | — |
| `ammo.ap` | Armour-piercing ammo | 250 | ammo | damage -8; range +10; pen 2 | — |
| `ammo.hollow` | Hollow-point ammo | 200 | ammo | damage +14; range -10; pen 0 | — |
| `ammo.tracer` | Tracer ammo | 100 | ammo | spread -5; damage -2; pen 1 | `trace` |
| `ammo.rubber` | Rubber ammo | 150 | ammo | damage -45; recoil -10; noise -10; pen 0 | `stun` |
| `ammo.subsonic` | Subsonic ammo | 200 | ammo | noise -25; range -15; damage -5; pen 1 | — |
| `charm.brass-olive` | Brass olive | 40 | charm | no change | — |
| `charm.spent-case` | Spent case | 25 | charm | no change | — |
| `charm.paracord` | Paracord wrap | 30 | charm | no change | — |
| `charm.dogtag` | Dog tag | 60 | charm | no change | — |
| `charm.medal` | Lucky medal | 90 | charm | no change | — |
| `charm.shell` | Spare shell | 20 | charm | no change | — |
| `paint.olive` | Olive paint | 150 | paint | no change | — |
| `paint.worn` | Worn paint | 200 | paint | no change | — |
| `paint.ranger` | Ranger green | 100 | paint | no change | — |
| `paint.desert` | Desert tan | 250 | paint | no change | — |
| `paint.night` | Night blue | 300 | paint | no change | — |
| `paint.rust` | Rust patch | 180 | paint | no change | — |

Tag effects:

- `junk` (`muzzle.oilcan`, `magazine.taped`): marks a cheap improvised part.
- `heat` (`optic.thermal`): enemies show as bright shapes.
- `dark` (`optic.nightvision`): the view gets brighter at night.
- `beam` (`underbarrel.laser`, `laser.dbla`): other people see the dot.
  `underbarrel.laser` has `spread -18` on `hip` only; `laser.dbla` spawns a
  real thin beam entity and dot entity that follow the held gun and aim, maps
  to Accuracy +0.6 and Handling -0.1 bars in the menu-card mapping, and fits
  only `smg`, `rifle`, `sniper` and `lmg` families. Its offline model is the
  Steiner DBLA-II Tactical Laser by Igor Pakov, CC-BY; in game the unit spawns
  the recipe `w_at_pi_flashlight_02`, `w_at_flashlight_mount_02` and
  `w_at_pi_railplate_01`. See [Laser](#laser) for limits.
- `light` (`underbarrel.flashlight`): lights the area in front of the gun. It
  changes `move -2` and no other stat.
- `swap` (`underbarrel.sling`): the next gun comes up faster.
- `fold` (`stock.folding`): the gun fits in a bag.
- `trace` (`ammo.tracer`): your shots show where they go.
- `stun` (`ammo.rubber`): the target goes down, not out. It has `pen 0`.

The optic `zoom` values drive the aimed camera FOV through the checked camera
frame hook. Edit `[optic_zoom]` in `config.toml` to change them; see
[Optics](#optics) for the research, restore rules and limits.

Prices: a cheap part costs 25 to 150 and the strong ones hurt. `muzzle.flashhider`
30, `optic.reddot` 150, `underbarrel.laser` 200, `muzzle.compensator` 250,
`barrel.short` 350, `underbarrel.bipod` 400, `muzzle.brake` 400,
`magazine.extended` 450, `barrel.long` 900, `magazine.drum` 1,200,
`muzzle.suppressor` 1,400, `optic.scope8x` 1,100, `optic.thermal` 2,200. The
shipped rifle build costs 3,900 (it was 4,400). Every part is bought on its own;
there are no bundles and no locks.

Legacy model build (Blender 5.3, headless) used for the primitive demo parts:
`tools/bolt-on-models/build_models.py` writes one `.glb` per item to `out/glb/`,
54 PNGs to `out/renders/` (one sheet per slot, one shot per family, one shot per
part on a proxy gun), `out/bolt-on.blend` and `out/manifest.json`. Every part has
its origin at its mounting datum, `+X` forward and `+Z` up; the rail is
M1913-style (21.2 mm wide, 10 mm slot pitch); each slot has its own interface
(threaded collar for muzzle parts, rail clamp for optics and underbarrel parts,
catch ledge for magazines, latch for stocks). Surfaces use real material values
(anodised aluminium, steel, blued steel, polymer, rubber, glass, brass, copper)
and EEVEE with a three-light studio; no image texture files. The primitives have
no image textures and no LODs and are not proof of fit on a real gun; LarpHook
never loaded them. The shipped high-detail models are the 54 add-on GLBs in
`assets/models/`, credited in [ASSET-CREDITS.md](ASSET-CREDITS.md).

### Worked example

Gun: rifle, 30 rounds, pen 1. Loadout: suppressor, long barrel, red dot, angled
grip, extended magazine, heavy stock, subsonic.

| Field | Sum | Final |
| --- | --- | --- |
| damage | -8 +6 -5 | 93 |
| recoil | -12 -8 -20 | 60 |
| spread | -4 -4 | 92 |
| range | -12 +18 -15 | 91 |
| ads | +6 +10 -8 -5 +14 | 117 |
| noise | -55 +8 -25 | 28 |
| capacity | +50 | 45 |
| move | -3 -4 -2 -2 -8 -2 | 79 |
| zoom | red dot | 1.2 |
| pen | subsonic | 1 |

Read it: very quiet, very steady, slow to raise, holds 45 rounds. A sneaking
build that loses a close fight.

### Plan config, saving and sharing

Set a loadout in `config.toml` and read `larphook.log` (legacy loader) or the
plugin log (BBC-mods):

```toml
family = "rifle"
rounds = 30

[items]
muzzle = "muzzle.suppressor"
barrel = "barrel.long"
optic = "optic.reddot"
```

Rules:

- `family` is required for a plan. Without it the mod logs one hint line.
  A `gun = "<id>"` line from `assets/guns/guns.json` plans against that gun's
  class and refused parts instead.
- `rounds` is optional. It adds the round count to the line.
- `[items]` takes one entry per slot. A slot you leave out stays at stock.
- A bad item, a bad slot or a gun that cannot take the part logs
  `config loadout: <code>: <reason>` and plans nothing.
- After the plan line, each fitted part logs one line with its own change
  against stock: `change <item id>: <field> <delta>, ...`. Only fields the part
  touches appear, with a sign. Price comes last.
- One more line follows the parts: `net vs stock: <field> <delta>, ...`. It is
  the sum of the part lines. A field that ends at its stock value is left out.
  Price stays in the plan line and the part lines.

The shipped log example:

```text
config loadout rifle: damage 93  recoil 60  spread 92  range 91  aim 117  reload 112  noise 28  capacity 150  move 79  zoom 1.20  pen 1  rounds 45  price 3900
change muzzle.suppressor: damage -8, recoil -12, range -12, aim +6, noise -55, move -3, price 1400
change barrel.long: damage +6, range +18, aim +10, noise +8, move -4, price 900
change optic.reddot: spread -4, aim -8, move -2, zoom +0.20, price 150
change underbarrel.angled: recoil -8, spread -4, aim -5, move -2, price 250
change magazine.extended: reload +12, capacity +50, move -2, price 450
change stock.heavy: recoil -20, aim +14, move -8, price 550
change ammo.subsonic: damage -5, range -15, noise -25, price 200
net vs stock: damage -7, recoil -40, spread -8, range -9, aim +17, reload +12, noise -72, capacity +50, move -21, zoom +0.20
```

The change lines are in slot order and use the same field names as the plan
line (`aim +6`, `aim 117`). With `development_mode = true` in the framework
config the mod reloads within about 250 ms and logs the new plan; the reload
runs `Larp.OnUnload`, so old guns go back to stock first. Without development
mode, restart the game.

On load `main.lua` builds the catalogue, family table and conflicts; checks each
item (unique id, known slot, known field, effect unless default or cosmetic);
logs one line with item and slot counts; plans `config.toml`; registers the
`Customize` prompt through `Larp.UI.prompt` at 2.5 m (a refused `ui.prompts`
permission or capability registers nothing and throws nothing; nothing draws
the prompt yet); and on unload removes the prompt and puts changed guns back.

Saved loadouts are kept per gun by name in LarpHook storage (`BoltOn.save`,
`BoltOn.load`, `BoltOn.sheet`); storage has no list call, so loadouts are only
counted when loaded by name. `BoltOn.items`, `fits`, `guns`, `gun`, `plan`,
`save`, `load`, `sheet`, `describe`, `changes`, `net`, `set_target`, `apply`,
`revert`, `revert_all`, `applied`, `conflicts`, `shot_sound`, `shot_target`,
`fire`, `customize`, `editing` and `prompt_id` make up the Lua API. Every call
fails with a code and a message and never returns a guessed value.

The 3D editor's own saved builds and share code are described under
[Offline editor and load times](#offline-editor-and-load-times).

## Offline editor and load times

`tools/bolt-on-gui/bolt-on-3d.html` is the attachment screen. It shows a
stand-in rifle in the middle with a plus sign on each of the ten mounts. Click a
plus sign, pick a part and the part appears on the gun. Drag to turn the gun;
scroll or use the zoom buttons to change the view. Keyboard and mouse both work.
The file is one page with CSS, scripts, catalogue, part models, three rifles and
the picture sheet inside, so it opens from `file://` with no server. Each model
is a packed block of its own; the page reads one rifle and the fitted parts when
it needs them and the browser unpacks each block itself with
`DecompressionStream` (no library, no second file). The layout and part list
draw before any model, a line says "Drawing the gun…" until it is there, and the
other two rifles and the picture sheet wait until first needed.

The rifle is a stand-in: the repo has no real gun meshes. The three rifles are
our own models in `assets/models/guns/`, built by
`tools/bolt-on-models/build_guns.py` in plain Python, with no Blender and no
game asset: a short carbine, a standard rifle and a long marksman rifle. Each
has a stock, a pistol grip, a magazine well, a handguard with a top rail, a
barrel, a muzzle thread and a receiver with an ejection port. The three files and
their mount table are 298,227 bytes together. `index.json` gives the mount offset
and rotation for all ten slots on each rifle; a small gun switch picks which
rifle is shown and the parts re-seat when it changes.

The parts on the rifle are the real `.glb` models from `assets/models/`, placed
by a hand-written `.glb` parser and WebGL 1 renderer in `viewer.js`. The rifle
drops its own barrel, stock and magazine when those parts are fitted, and the
muzzle mount follows the fitted barrel. The view is a dark studio: soft key
light, rim light, gradient background and soft shadow under the gun.

`tools/bolt-on-gui/bolt-on-editor.html` is the plain one-file version for a
browser without WebGL or when one file must stay small. It has no 3D view;
every part still fits from the slot list. `tools/bolt-on-gui/guide.html` is the
player guide, one file built by `build-guide.js` from `guide.src.html`, with no
script and no external link. Its gallery pictures are taken by `shots.js` from
the real screen in headless Chrome at `?build=<id>&shot=1` into `shots/guide/`.

Every page carries the version and build day small and grey in a corner:
`Bolt-On 1.3.0 · built 2026-12-16`. The version comes from `mod.toml`, so a page
cannot claim a version the package does not have; the day comes from
`tools/bolt-on-gui/build-date.txt`, written by the build step.

In the editor:

- **Saved builds.** A build list lives in browser storage
  (`bolt-on-builds-v1`): save under a name, load, rename, delete. Each row shows
  the gun, part count and build price. **Copy build list** writes the whole list
  as plain JSON and **Read in** reads it back, so a build moves to another
  browser by copy and paste. Reading is strict: one bad build refuses the whole
  text with one line and leaves the saved list alone. `builds.js` holds the
  store, text form and checks; `test-builds.js` covers them.
- **Finishes.** A fitted part can take one of five built-in finishes: matte
  black, tan, olive, brushed metal and two-tone camo. `finishes.js` holds a
  colour, shader pattern and shine value; patterns are drawn in the fragment
  shader, so no image file. A finish applies to one part; **Same finish on all**
  and **Reset finishes** cover the whole build. A finish changes no stat, price
  or fit rule. The export carries `[finishes]` so a build reads back the same;
  the mod ignores that table.
- **Pictures.** Each of the 59 item rows has a small picture beside its name and
  the picked part shows its picture in the left panel with name, price and slot.
  `tools/bolt-on-models/build_icons.js` reads every `.glb` with the same parser
  and draws a 96 px three-quarter view, 3× oversampled and box-filtered, into one
  sheet with its own PNG writer: `assets/models/icons/parts.png`, 111,972 bytes,
  with `assets/models/icons/index.json` giving each part's rectangle. Icons have
  straight alpha and no background. The page carries the sheet once as one data
  URI in `#icon-data`; each picture is a CSS `background-position` into it, so
  the set costs one copy of about 80 KB instead of 59 separate images. The
  bytes are the same on every run.
- **Compare.** Hover or focus a part and the sheet shows a new column, "if
  fitted": the value that part would give and the gain or loss beside the current
  value. The part list shows up to four changes per row. `BoltOnLogic.compare`
  plans the loadout with the part fitted and subtracts the plan without it, so it
  cannot drift from the mod. `node test-logic.js` checks this for every fitting
  part on four loadouts: 192 cases.
- **Tablet and small windows.** Above 1200 px the screen is the desktop one. At
  1200 px and below the parts move into a slide-over sheet: a **Parts** button
  opens it, the gun dims behind it and a tap outside closes it, so nothing needs
  a hover. Slot tabs wrap to two rows, saved builds and finish controls stack,
  and every button is at least 40 px tall. The gun stays centred and the page
  does not scroll sideways at 1024 or 768 px wide. Both pages share the CSS.
- **Version and pages.** `bolt-on-editor.html` is 306,188 bytes and
  `guide.html` 405,217 bytes when measured with the sound block still present.
  The current `bolt-on-3d.html` was 661,949 bytes after the sound block went;
  see the load section below.

### Share code

A build goes out as one short text code (`share.js`): about 51 characters for an
empty build and 71 for a build with all nine mounts filled, including the name.
The code adds about 17 KB to each page. There is no lookup table: a part is one
number, its place in the catalogue, and a version number in the code makes a
page with a different catalogue refuse a code from another version. A pasted
build fits its parts to the gun family; a saved build keeps its gun. A share
code does not carry the gun yet.

### Load times

`tools/bolt-on-gui/measure-load.js` opens the built page from `file://` in
headless Chrome, slows the CPU to stand in for a tablet, and reads probe marks:

| Mark | Meaning |
| --- | --- |
| first paint | browser has painted the page once |
| part list drawn | the mount rows are in the page, so the list can be clicked |
| gun drawn | the gun's geometry has been drawn on the canvas |
| icon sheet ready | the part picture sheet is in CSS and the browser has decoded it |
| usable | list and gun are both there: the screen can be worked in |
| main thread free | the page has stopped doing long work |

The probe only reads: `#slots` rows, the CSS variable for the sheet, and a
`drawElements` hook (the call the viewer makes for mesh geometry). Conditions:
Chrome headless, 1280×900, `file://`, disk cache warm; CPU throttled 4× slower
(5 runs) and 8× slower (3 runs); median run in ms from page start, same machine,
Chrome and probe for both builds.

Repeat it with:

```text
cd tools/bolt-on-gui
node measure-load.js --runs 5 bolt-on-3d.html
node measure-load.js --runs 5 --throttle 8 older/bolt-on-3d.html
node measure-load.js --runs 5 --throttle 4 older/bolt-on-3d.html bolt-on-3d.html
```

Set `BOLT_ON_CHROME` when Chrome or Edge is not in a usual place, and
`BOLT_ON_SAMPLES=1` to print every run instead of the median.

Before: `bolt-on-3d.html`, 2,166,146 bytes, decoded all three rifles and all 59
parts before the first frame. After: 693,459 bytes, decoding the rifle on
screen and fitted parts only, every model block packed.

Medians at 4× slower CPU, 5 runs:

| Stage | Before | After |
| --- | ---: | ---: |
| First paint | 90 ms | 62 ms |
| Part list drawn | 417 ms | 99 ms |
| Gun drawn | 251 ms | 218 ms |
| Icon sheet ready | 450 ms | 316 ms |
| Usable | 420 ms | 278 ms |
| Main thread free | 409 ms | 278 ms |

Medians at 8× slower CPU, 3 runs:

| Stage | Before | After |
| --- | ---: | ---: |
| First paint | 118 ms | 102 ms |
| Part list drawn | 740 ms | 232 ms |
| Gun drawn | 506 ms | 418 ms |
| Icon sheet ready | 816 ms | 530 ms |
| Usable | 748 ms | 423 ms |
| Main thread free | 812 ms | 437 ms |

The list is what a player touches first and is now on screen in about a fifth of
the old time at 4× and a third at 8×. The gun still needs its own model and
WebGL setup, so it is about 70 ms quicker, not five times quicker.

What changed:

1. **Models are packed.** `build-3d.js` gzips each model into its own
   `<script type="application/json" id="model-…" data-pack="gzip">` block. Plain
   base64 was 1.86 MB of the 2.17 MB file; packed it is 365 KB. The page unpacks
   with the browser's `DecompressionStream`. File went from 2,166,146 to
   693,459 bytes.
2. **List and sheet draw first.** `app.js` builds the mount rows and sheet, waits
   two frames, then starts the gun. Before, `initView()` ran before `render()`
   and the list waited for every model.
3. **Only the rifle on screen is decoded.** `viewer.js` decodes one rifle for
   the first frame and keeps the other two until the switch asks for one.
   `setRifle` returns a promise; the gun changes when the model arrives.
   `setParts` decodes only fitted parts, and a part joins the gun on the next
   frame after it arrives.
4. **The icon sheet is handed to CSS late.** A row shows its dark plate first;
   the 112 KB sheet goes in on an idle moment after the gun, or at once when the
   parts panel or a part list opens.
5. **A small line says what is happening.** "Drawing the gun…" sits in the gun
   view while the rifle decodes and removes itself; the list and sheet are
   usable and never covered by a spinner.

History of the packed shot sounds (now removed): the twelve shot sounds are
759,930 bytes as the mod ships them. They once travelled inside the page in a
gzipped base64 `#sound-block` (unpacked only when first played) with a
`#sound-index` list. To fit the budget, clips were mixed to 22,050 Hz, cut to
0.40 s and faded over the last 60 ms (248,924-byte block; pages 967,665 and
538,525 bytes). `test-sounds.js` and `test-load.js` failed if the page passed
1,000,000 bytes or the block passed 320,000 bytes. The page was later 984,810
bytes against the 1,000,000-byte budget, so three cuts kept it under: (1) sounds
at 15,000 Hz were tried and taken back because the shot crack above 1 kHz was
lost; they were restored at 32,000 Hz (358,592-byte block; peak within 0.05 of
the old clip, level within 0.8 dB, still 0.40 s long; 0.45 s and a 30 ms fade
made no worthwhile difference); (2) part models dropped unused texture
coordinates and used signed 16-bit positions with one scale/offset (worst corner
of any of the 62 models moved 0.006 mm; part blocks 311,236 → 253,136 bytes,
rifles 64,585 → 62,329; `test-models.js` checks triangles, normals, colours and
box against the original); (3) page copies of code and style were stripped of
comments and spare space while source files kept both (scripts 147,824 →
102,933 bytes, stylesheet 28,501 → 22,443).

After those cuts the pages were 793,970 and 438,209 bytes; with 32,000 Hz sounds
they were 985,079 and 629,209 bytes. The bare text is not compressed: it opens
from `file://`, where no server can gzip it. Everything that can be packed is
packed in blocks the browser unpacks with `DecompressionStream`.

**The sound block is now gone.** Packed clips were the largest single thing in
the page. `synth.js` makes a shot for the picked gun on first play, so the page
carries no audio at all: no `#sound-block`, no `#sound-index`, no `sounds.js`.
`test-load.js` fails if a sound block or packed audio comes back and checks that
no sound is made before one is played. Pages went from 985,079 to 661,949 bytes
(`bolt-on-3d.html`) and 629,209 to 306,188 (`bolt-on-editor.html`). The
difference, about 323 KB per page, is the 358 KB block less the synth, the gun
registry (`#gun-registry`, 63 guns with measured numbers) and the gun picker.
Making a shot costs about 35 ms in Node and up to 170 ms for the slowest, once
per gun, case and take, on first press. The load tables above were measured
with the block in the page and were not measured again; the block was never
unpacked on the first screen, so its cost was only its bytes.

What did not help: unpacking the rifle's bytes during first paint measured
211 ms against 218 ms at 4×, inside the noise of five runs, so it is not in the
build. Measuring "gun drawn" by reading pixels back from the canvas was dropped
because it had to guess where the gun was and slowed the page; the
`drawElements` hook is smaller and exact.

## Legacy LarpHook package

The old Lua package (`main.lua` and `mod.toml`) and its `.larpmod` installer are
kept for old installs, its Lua tests and the catalogue/fit checks. LarpHook has
no reliable weapon apply path, so Lua `BoltOn.apply` returns `UNSUPPORTED`. The
primary Bolt-On package is the BBC-mods native Windows DLL in `native/bolt-on-mod`
(`bin\mods\BoltOn.dll` via `bin\xinput1_4.dll`); the BBC-mods install does not
load `main.lua`. Status on 2026-12-15: the package layout and `mod.toml` match
LarpHook 0.5.0, and LarpCity v1.3.1 loads LarpHook from `Larp\mods\` at startup
(normal `--execute` starts; `LARP_NO_MODS=1` turns mods off). In-game effects stay
blocked: no draw hook, no audio hook and no verified weapon read/write path.

### What the game gives us

- `data/ttdb/weapons/ttdb_weapons.ttpf` (1.4 GB) and
  `weapon_liveries.ttpf` (740 MB) are texture page stores, not stat tables. Both
  start with `RDS5` and hold an `ETPF` index of texture pages, keyed by 64-bit
  texture hashes. Stat tables are not in these files.
- The archives next to the executable (`data.rpf`, `common.rpf` and 11 more)
  start with `RPF9`. No reader or writer for this title's archives is verified.
- The game executable has no words for attachment, optic, silencer or magazine.
  It has "livery", "weaponinfo", "WeaponReady", "WeaponReloading" and
  "weaponanimcontrollerdata". There is no attachment system to extend.
- LarpHook gives Lua, timers, events, storage, config and logs. It gives no
  weapon, player, frame or UI access. No mod can change a gun in game today.

So this mod owns the whole system: parts, rules and numbers. It only needs one
thing from the game later: read and write a weapon's stat block.

### Implementation choice and phases

Chosen way: **one Lua package with a TOML catalogue, and one small applier
interface.** Reasons: it runs with today's framework (no native build, no hook);
all numbers sit in one table in `main.lua` so balance changes need no logic
change; a future native applier reads the same file; it is testable now by
loading the package and planning a loadout. Rejected: a native DLL that writes
weapon stats now (no verified way to reach a weapon, and guessed offsets are
forbidden), and replacing the weapon table in an archive (the `.ttpf` files hold
textures, not stats; an RPF9 stats table would need a verified reader/writer, a
bad write breaks the game with no rollback, and the change would outlive the
mod).

| Phase | Work | State |
| --- | --- | --- |
| A1 | Catalogue, fit rules, stat maths, loadout planner | Built |
| A2 | Save and load loadouts per gun, text stat sheet | Built |
| B | Applier: write the planned stats to the real weapon | Blocked: needs a verified weapon read/write path |

Phase B stays a stub that returns `UNSUPPORTED`. It never guesses.

Phase B stages, each with a gate (a repo test or a test a person watches in the
game; no gate passes on a guess):

| Stage | Work | Gate |
| --- | --- | --- |
| B0 | Study `game_scarlett_master.exe` read only: follow `weaponinfo` and weapon-state names to the code that reads a gun's stats; write down field order. | Field table, each field tied to one number a player reads on screen |
| B1 | Native test build logs one gun's capacity from memory, read only. | Value matches the game screen for two guns, and again after a restart |
| B2 | One write with restore: capacity plus one, reload, see one more round, then restore. | Extra round shows, restore brings the old count back, no save file changes |
| B3 | Adapter `weapon_stats` read, write, restore through the native interface, used by `BoltOn.set_target`. | One loadout changes one gun, and an unload puts it back |
| B4 | Journal and crash test. | Kill the game with a loadout on; next start is stock |
| B5 | Turn on `apply` and remove `UNSUPPORTED`. | Sheet matches the gun in game for three loadouts |

Rules for every stage: read first (no write before B1 passes twice); a field
counts as verified only when two separate readings agree with the screen (one
reading is not proof); memory only (never write a save file or archive); game
capability stays off on any build hash not in `compatibility.toml`; a failed
restore logs the old and new value and keeps the journal entry for another try.
B0 started on 2026-12-11; B1 to B5 wait for a field table and a game session.

#### B0 findings (2026-12-11, read only)

Build studied: `game_scarlett_master.exe`, 120,181,760 bytes, PE32+, image base
`0x140000000`, hash `3a8cd33b3575`. Not in `compatibility.toml`, so every game
capability stays off. Addresses fit this file only; ASLR moves them at run time.

- The string `weaponinfo` sits at VA `0x14677ea86`; one function returns it:
  `0x1458150a0` (`lea rax, [rip+0xf699df]; ret`).
- That block is a vtable, not a table of records, starting at `0x1463e3630`
  (15 entries, null at `0x1463e36a8`). The six entries before `0x1463e3660` are
  `0x1432cd8b0`, `0x145afbc80` (jump to `0x141d45680`), `0x1432cda70`,
  `0x141d45750`, and `0x145955790` twice (a function that is only `ret`).
  Entries from `0x1463e3660`:

  | Slot | Value | Disassembly gives |
  | --- | --- | --- |
  | `0x1463e3660` | `0x140a790c0` | a real function, not a getter |
  | `0x1463e3668` | `0x1432cdad0` | `lea rax, [rip+0x34adf0e]; ret`; returns `Weapons` |
  | `0x1463e3670` | `0x145815080` | returns `_common` |
  | `0x1463e3678` | `0x1432cdae0` | `mov ax, 0x22; ret`; returns 34 |
  | `0x1463e3680` | `0x1432cdaf0` | writes `0x6008fa03` at `[rdx]`, returns `rdx` |
  | `0x1463e3688` | `0x1458150a0` | returns `weaponinfo` |
  | `0x1463e3690` | `0x1432cdb00` | returns `something` |
  | `0x1463e3698` | `0x140004870` | `mov al, 1; ret`; always true |
  | `0x1463e36a0` | `0x14542c5c0` | walks a pointer array at `[rcx+0x20]`, count at `[rcx+0x1c]`, and calls slot `+0x10` of each element |

- Constructor `0x1432cd710` installs two vtables: `lea rax, [rip+0x3115f10]`
  gives `0x1463e3630` and stores it at `[rcx-0x98]`; `lea rdx, [rip+0x3115f89]`
  gives `0x1463e36b0` and stores it at `[rcx]`. The object has two bases `0x98`
  apart. The second vtable at `0x1463e36b0` has four entries; its first entry
  is `0x1432cd710`, the constructor itself. The constructor starts a list at
  `this+0x18` through `0x141dcf180` and frees a block at `this+0x20`; cleanup
  entry `0x14542c5c0` uses the same fields.
- Entry `0x1463e3648`, `0x141d45750`, is a second constructor. It sets up
  `+0xb0`, calls `0x1432cdb10` to build the list at `+0xa0` to `+0xa8`, builds a
  node at `+0xe0`, and links it at `+0xd8`.
- `0x140004870` is two instructions, `mov al, 1; ret`. The next function,
  `0x140004880`, writes 0 to 32-bit field `+0x19c` and `0xffff` to 16-bit field
  `+0x184`, the shape of a reset for an index or handle.
- `0x1432cdb10` clears `+0xa0` and `+0xa4`, frees block `+0xa8`, sets `+0xa8`
  to null. It calls `0x145ed89a0`, reads a count at `[rax+4]` and array at
  `[rax+8]`. Each entry is a 32-bit value. For each entry it adds a pointer to
  one shared buffer, or null when the value is 0, and grows the array through
  `0x145761eb0` when full. It is an initialiser for a list of blocks, not a
  stat parser.
- The vtable is reached through `lea` sites `0x1432c11c5`, `0x1432cd719`,
  `0x1432cd8b9` and `0x145c6b6ce`; each loads `0x1463e3630` and `0x1463e36b0`.
  Getters `0x1432cdb00` and `0x14542c5c0` also appear in tables `0x1463df130`
  and `0x1463df620`.
- Names become 32-bit hashes at run time. `0x1423fecc0` mixes a 32-bit key like
  MurmurHash3 fmix32: `xor >> 16`, `imul 0x85ebca6b`, `xor >> 13`,
  `imul 0xc2b2ae35`, `xor >> 16`. It also compares the `.rpf` suffix (string at
  `0x1467814a7`, sites `0x1423fe870` and `0x1423fed0b`). The game hashes a name
  and looks the entry up by hash, so the name getters have no direct callers.
- The file has one export, `__XMemAllocationHooks__`. Nothing is exported for
  weapons. `RDS5` files under `data/ttdb/weapons` are texture page stores and do
  not hold stats.
- Names tell us the game has a `weaponinfo` data type, but a name is not a
  field. Nothing static so far gives a field order, offset or size. Two pointers
  give a small handle: `0x1432cdb10` and `0x1432cda70` both touch `+0xa4`, and
  `0x1432cdb10` owns a list at `+0xa0` to `+0xa8`. The code that fills the
  object is not found yet. Class functions reached so far have no direct call or
  jump: `0x1432cd710`, `0x1432cd8b0`, `0x141d45750`, `0x14542c5c0` and hash
  function `0x1423fecc0` are called through vtables. Next ways forward: (1)
  runtime gate B1, find the live block by a player-readable number such as
  magazine capacity and walk back to its object (needs one game run); (2)
  static deeper analysis with a full disassembler and vtable/RTTI analysis such
  as Ghidra to follow virtual calls. Gate B1 still needs two game runs by the
  player.

#### Phase B investigation (read only, 2026-12-11, `v1.3.1-amd-rc.3`)

The game was not started.

| Question | Result |
| --- | --- |
| Does `ttdb_weapons.ttpf` hold gun stats? | No. It is a texture page store. |
| Can that file be read without guessing? | Its container can. Header and `ETPF` block follow the public RDS5 layout. It holds textures, not numbers. |
| Where are the stats then? | Not in any `ttdb` file. The `.rpf` archives are the likely place, but this is not proven. No entry name there is plain text. |
| Can a live weapon's stat block be read? | No. No mod interface, no symbol, no table. |

Evidence from file headers and string scans: `ttdb_weapons.ttpf` header is `RDS5`,
8497 chunk entries, virtual size `0xa1fc3000`, tag `0x16000000`, `ETPF` at
`0x10a00` (the documented RDS5/ETPF texture store, not a record table);
`weapon_liveries.ttpf` has the same shape, 5448 chunks, `ETPF` at `0xab00`. Every
other `ttdb` file is a `.ttpf` store (peds, props, ui, vfx, maps, terrain); no
stats file exists by name anywhere on disk. No stat word appears in 1.4 GB of the
weapons file: no `damage`, `recoil`, `ammo` or plain weapon name; the index is
keyed by a 64-bit texture hash. All four archives start with RPF9 magic; a scan
of `common.rpf` finds 0 readable entry names, so a resource cannot be picked by
name. `larp.exe` has no `ttdb`, `ttpf` or `RDS5` string; the layer does not read
these files, the game does. This proves only that gun stats are not in the `ttdb`
files. It does not prove where they are; the archives are the likely place
because they hold the rest of the game data. Phase B stays blocked: a live stat
block needs a pointer nobody publishes; an offline read needs the archive schema
and key, if stats are in an archive resource at all. Do not guess offsets or
field layouts.

Still unknown: (1) where weapon definitions live (not the `ttdb` files; the
`.rpf` archives are likely but unproven, so phase A uses a family the player
picks); (2) whether the game keeps weapon stats in that resource or in the save
(this decides where phase B writes); (3) whether the game has a UI a mod can
draw into (without one, the planner is driven by config and chat commands, not a
workbench screen).

### Package layout and install

The `.larpmod` zip has these files at its root (there is no wrapper folder):

```text
main.lua
mod.toml
config.toml
assets/models/<id>.glb
assets/models/index.json
assets/models/guns/...
assets/sounds/<id>.wav
assets/sounds/index.json
```

The sandbox removes `io`, `require`, `dofile` and `package`, so the Lua code is
one file with no imports. Catalogue, rules and planner all live in `main.lua`.
`mod.toml` (legacy LarpHook manifest; top comments say it is legacy and not used
by the BBC-mods plugin):

```toml
schema_version = 1

[mod]
id = "larp.bolt-on"
name = "Bolt-On"
version = "1.3.0"
author = "Bolt-On contributors"
description = "Legacy LarpHook Lua package for Bolt-On gun attachments. Not used by the BBC-mods native plugin."
type = "lua"
entry = "main.lua"

[compatibility]
larphook = ">=0.2.0, <1.0.0"

[permissions]
storage = true
assets = true
input = false
ui = false
"ui.prompts" = true
audio = true
network = false
```

Windows install with PowerShell only (change `C:\Larp` to your LarpCity folder;
the file goes into `Larp\mods\LarpHook\packages\larp.bolt-on`):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\install.ps1 -Package larp.bolt-on-1.3.0.larpmod -Root "C:\Larp"
```

With the LarpHook CLI: `larphook-cli install larp.bolt-on-1.3.0.larpmod --root "C:\path\to\Larp" --yes`.
Without either, extract the zip with Explorer into
`Larp\mods\LarpHook\packages\larp.bolt-on`.

The catalogue `add(...)` helper builds each id from the slot and key and takes
the family list from the slot table; one example line:

```lua
add("muzzle", "suppressor", "Suppressor", 1200,
    { damage = -8, recoil = -12, range = -12, ads = 6, noise = -55, move = -3 })
```

Fit rules and conflicts in `main.lua` use `FAMILIES` (one line per slot from the
table under [Part catalogue and plan model](#part-catalogue-and-plan-model)) and:

```lua
local CONFLICTS = {
    { a = "barrel.short", b = "underbarrel.bipod" },
    { a = "magazine.drum", b = "stock.folding" },
}
```

There is no draw hook and no input API. The mod registers one `Customize` prompt,
but nothing draws it until the game gives the loader a draw hook, so a player
cannot see or press it yet. Set a loadout in `config.toml` and read
`larphook.log`; see [Plan config, saving and sharing](#plan-config-saving-and-sharing).

### Turn it off without deleting it

The packages loader skips any folder in `packages\` whose name starts with a
dot. A disabled mod is only a renamed folder; its files, storage and
`config.toml` stay on disk.

```text
larphook-cli mods disable larp.bolt-on --root C:\path\to\Larp
larphook-cli mods enable larp.bolt-on --root C:\path\to\Larp
larphook-cli mods list --root C:\path\to\Larp
```

`mods list` shows an `on` or `off` column. The command finds the folder by the
id in `mod.toml`, so the folder name can differ from the id. Without the command
line, rename `packages\larp.bolt-on` to `packages\.disabled-larp.bolt-on`; to
turn it back on, remove the `.disabled-` prefix. Do either while the game is
closed if you can. A disabled mod does not run: the next start logs no
`[larp.bolt-on]` lines. If the game is running, restart it; the loaded copy stays
in memory until then. A disabled mod reverts nothing because it never ran, which
is safe today when the mod only logs a plan.

### Safe to add and remove

You can add the mod or delete it at any time. Every attachment disappears from
the gun when the mod is gone. **The rule: the mod may change a live gun in memory
and nothing else.** It never writes to a save file and never writes to the weapon
table. With no save data touched, there is nothing to clean up:

| What happens | What the gun does |
| --- | --- |
| Mod runs and you apply a loadout | Gun changes until the mod reverts it or the game exits |
| Clean game exit | Unload callback reverts every gun, then memory is gone |
| Game crashes | Changes were in memory only, so they are gone |
| You delete the mod folder, then start the game | No mod runs, so the gun is stock. No cleanup code runs, and none is needed |
| You delete the mod folder while the game runs | Loaded mod keeps working until the game exits. Deleting files does not unload a running mod |

Guarantees come from this shape, not from cleanup code. A mod cannot run after
you delete it, so a design that wrote into a save would leave parts on the gun
for ever.

How a change is undone: the mod keeps the original value of each changed gun in
memory, keyed by gun id. To undo, it hands the saved value back to the target;
the target owns the format, so the mod never guesses a field:

```lua
local target = {
  read    = function(gun_id) end,  -- copy of the live stat block
  write   = function(gun_id, stats) end,
  restore = function(gun_id, original) end,
}
BoltOn.set_target(target)
```

The adapter must follow four rules: (1) read live memory only, never a save file
or `ttdb_weapons.ttpf`; (2) return a copy, so the journal cannot change under the
mod; (3) restore every field `write` changed, even when the game changed it
since; (4) fail loudly: a failed restore logs one error line with gun id, loadout
and reason and stays in the journal. While the mod runs, a second `revert_all`
can try again; at unload there is no second try. `set_target` refuses a new
target while any gun still has attachments, so original values can never be
lost.

Limits: no retry after unload (the unload callback runs once, then the framework
drops all mod state including the journal; a failed restore leaves the gun
changed until the game exits, the log names the gun and says so, and the next
start is stock because the change was only in memory); a hot reload runs
`Larp.OnUnload`, so the old version reverts its guns while the new one takes
over, and the journal is not carried across, so a reload starts with stock guns
and an empty journal; deleting mod files while the game runs does not unload it,
and cleanup runs at the next reload or exit; phase B needs a verified weapon
read and write path, until then `apply` returns `UNSUPPORTED` and no gun changes.

## Test list

The Bolt-On suite has 38 tests in `tests/bolt_on.rs`. Run
`cargo test --test bolt_on`. A1 and A2 share this one file, so the suite size is
stated once here. The test `the_doc_lists_every_test_in_this_suite` fails when
this number, or a test name in the table below, does not match the file.

| Test | Checks |
|---|---|
| `catalogue_loads` | ids unique, slots known, families valid, one log line |
| `the_shipped_models_are_read_at_start` | one summary line: 59 models, total bytes, no failures |
| `every_catalogue_item_has_a_model_and_the_index_matches` | every item has a `.glb` and the index lists each id once |
| `a_broken_index_logs_one_line_and_loads_no_models` | a cut-off index logs one line and the mod still starts |
| `an_empty_index_logs_one_line_and_loads_no_models` | an empty index logs one line and the mod still starts |
| `a_missing_or_refused_model_is_counted_and_the_rest_load` | a missing file and a refused name are counted; the other 57 load |
| `every_item_trades_off` | each non-default item has one field worse than 100 |
| `fit_rules` | pistol refuses barrel and stock; scope8 fits rifle only |
| `a_gun_refuses_what_its_class_cannot_take` | a launcher refuses a suppressor, a revolver refuses a magazine, each with the slot named; family calls answer as before |
| `the_mod_and_the_editor_agree_on_every_gun` | every part on every gun and family, and every derived sound, matches `fit-fixture.json` written from the editor's rules |
| `the_gun_registry_matches_the_mod` | the gun table in `main.lua` is the one generated from `assets/guns/guns.json` |
| `a_config_gun_is_planned_against_that_gun` | `gun = "duke-556"` in the config plans against that gun, and a part it refuses is reported |
| `conflict_rules` | short barrel plus bipod is refused |
| `worked_example` | the table above comes out number for number |
| `plan_rejects_unknown_item` | error code, not a silent skip |
| `save_and_load` | a loadout survives a runtime restart |
| `applier_is_unsupported` | returns `UNSUPPORTED`, writes nothing |
| `revert_restores_the_original` | every field is back, an untouched field stays, unknown gun is `NOT_FOUND` |
| `unload_reverts_every_gun` | two guns change, the unload callback puts both back |
| `a_failed_restore_stays_for_a_retry` | a failed restore is logged, stays in the journal, and a second call puts the gun back |
| `apply_writes_no_storage` | apply adds no storage key, so nothing must be cleaned up |
| `config_loadout_is_planned` | a config loadout is planned and logged with the right numbers |
| `config_loadout_shows_each_change` | each fitted part logs its own signed change, then the net line, and nothing else |
| `sheet_lists_each_change` | the text sheet shows the totals, each part line and the net line |
| `config_loadout_reports_a_bad_item` | an unknown item logs the code and changes nothing |
| `the_shipped_config_prints_a_plan` | the shipped `config.toml` gives the worked example |
| `hot_reload_puts_the_guns_back` | a reload reverts every applied gun before the new plan |
| `the_doc_lists_every_test_in_this_suite` | the test count and every test name here match the test file |
| `the_gui_catalogue_matches_the_mod` | the GUI's catalogue copy matches the mod: names, prices, effects, tags, flags and fit rules |
| `the_customize_prompt_is_its_own_prompt` | the prompt registers with the label `Customize` at 2.5 m, and the talk prompt lives beside it |
| `activating_the_customize_prompt_opens_the_editor` | an activation from the host runs the mod's editing path |
| `unloading_removes_the_customize_prompt` | the unload callback leaves no prompt behind |
| `a_fitted_suppressor_picks_the_suppressed_sound` | every muzzle and barrel case picks the sound `assets/sounds/index.json` names |
| `a_shot_is_requested_through_the_audio_host` | one play request at the default volume, and no master-volume change |
| `repeated_shots_cycle_through_the_variants` | four shots use the three variants of the case in turn, then wrap, and the volume stays |
| `a_missing_prompt_permission_registers_nothing` | a refused permission or capability means no prompt, no error, and the mod still starts |
| `a_missing_audio_permission_means_no_request_and_no_error` | a refused permission or capability means no request and no error |
| `every_part_agrees_with_the_editor_and_the_models` | all 59 items against the editor catalogue and the model index, 54 fit pairs both ways, both conflicts, and all 59 parts on the shipped rifle: 2,040 comparisons |

`tests/sounds.rs` holds one more test,
`every_sound_listed_exists_and_is_a_valid_wav`, which checks that each listed
file exists, is a valid 44.1 kHz mono 16-bit WAV, matches its declared size and
length, that the three variants of a case differ and share one length band, that
the folder holds no unlisted `.wav`, and measures each case's zero-crossing rate
so the dull, sharp and deep shapes are measured and not only claimed.

Run: `cargo test --test bolt_on`, then
`larphook-cli mods validate "C:\path\to\Larp\mods\LarpHook\packages\larp.bolt-on"`
(or validate the built `.larpmod` file).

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
The 48 Sketchfab GLBs and six paint code shapes in `assets/models/<id>.glb` are
offline-only for viewer, icons and
[Attachment models and recipes](#attachment-models-and-recipes); they are not
spawned/drawn in game. Code shapes are only fallback for a missing/invalid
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
2. **Live gun bones and per-shape keys:** spawn/follow/free calls are verified
   and `EntityRef16` is derived at runtime. The real build's exact instruction
   stream was not checked here; if the decoder cannot find a safe pool layout it
   logs `handle: path off` once and keeps running. There are still no verified
   `attach:<slot>` bone tags, so parts use the gun box edge fallback. Startup
   logs real GTA VI model keys containing suppressor, muzzle or scope (plus the
   equipped gun key); Nate can copy one into `stand_in_model`. There is still no
   automatic per-shape mapping for magazine, stock, grip and other shapes:
   needed is a verified key per shape, or accept one `stand_in_model` prop for
   all parts. The plugin already requests unknown keys through BBC-mods' checked
   model-stream calls before creating the `CObject`. Spawned `CObject`s use the
   numeric game model key from `config-attachment-models.toml` (or
   `stand_in_model`) because no verified BBC-mods call injects an arbitrary GLB
   mesh; preview/fit use the same box. An old gun GLB can still be supplied as
   an optional override. [Native function reference](#native-function-reference)
   lists exact gaps.
3. **Reload event hook:** no verified reload function exists in BBC-mods 1.0.2.1;
   `ReloadEvent` logs its scan reason and reload sound keeps the `R` key edge
   fallback. Shot playback uses the placed hook.
4. **Real in-game test:** no game was booted in the repository. Live Mod
   Settings, detour placement/thread freezing, keybinds, audio output and the
   input-edge fallback are untested in the real game.
5. **Cosmetic parts have no stat effect:** `charm.*` and `paint.*` change no
   stat; they bind a game geometry key and spawn/fit like other parts.

**Legacy LarpHook package:** `main.lua` and `mod.toml` remain for the old
`.larpmod` installer, Lua tests and catalogue/fit checks; see
[Legacy LarpHook package](#legacy-larphook-package). Both say at the top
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
- [ROADMAP.md](ROADMAP.md) — open work and dropped live reticle editor
- [ASSET-CREDITS.md](ASSET-CREDITS.md) and [CREDITS.md](../CREDITS.md)
- [sound-clips/SOUND-AUDIT.md](../sound-clips/SOUND-AUDIT.md) — generated audit
