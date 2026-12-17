# Acceptance run for Nate

One play session, then one report file to send back. The script starts nothing
and touches no game files. The stock-gun rule never changes: a gun with no
fitted sound part keeps the game's own shot and reload sounds and the mod plays
nothing.

## Before you start

1. Build and install the current files if you have not already:
   `powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1 -Root "C:\Larp"`
2. Start LarpCity through BBC-mods (`C:\Larp\bin\xinput1_4.dll`, not
   `larp.exe` directly). Use windowed or borderless mode so the editor panel can
   show.
3. Hold a gun that has a recorded clip, for example **Duke 556**, and make sure
   it has ammo.
4. Open **Pause menu > Mod Settings > Bolt-On**. Check that **Attachments**,
   **Spawn attachment objects**, **Shot and reload sounds** and **Keybinds** are
   on, and that **Config file set** is the active set.

## What to do in game

Do these steps in order. Pause the game for menu clicks; resume to hold/fire the
gun.

1. **Open the editor from Mod Settings.** In **Mod Settings > Bolt-On**, click
   **Open attachment editor** once. The dark **Bolt-On attachments** panel
   should open over the game. Press **Esc** to close it.
2. **Open the editor with F1.** Hold the gun, press **F1** once. The same panel
   should open. Press **Esc** to close it.
3. **Fit a muzzle only.** Open the editor with **F1** (or use the Mod Settings
   fallback controls if the window does not appear). Choose **Muzzle >
   Suppressor** and press **Enter**; choose **Magazine > Standard** (remove the
   extended magazine) and press **Enter**. Press **Esc** to close.
4. **Fire one shot and reload.** Resume, hold the gun, fire one shot with the
   left mouse button. You should hear the muffled suppressor shot, not the stock
   shot. Then press the game's reload key **R**. The reload should sound like
   the normal stock reload.
5. **Check the stock gun.** Open **Mod Settings > Bolt-On** and turn on the
   **Stock** set. Resume, fire one shot and reload with **R**. You should hear
   the normal game shot and reload, with no extra part on the gun. Turn the
   **Config file** set back on before the next step.
6. **Quick-test parts without the editor.** With the mod on and an allowed
   gun held, press **F9** several times. Each press should fit the next valid
   part in the next slot for that gun, save `config.toml`, change stats, model
   and sound at once, and show a short on-screen line such as
   `Muzzle: Suppressor`. After the last slot it should wrap to the first. Press
   **F3** to confirm the saved choice reloads, and **F8** twice to confirm off
   restores stock and on applies the saved part again.
7. **Check the stats readout.** Hold an allowed gun and press **F10** once. A
   short line `Stats: <gun name> -> log` should appear on screen. Open
   `logs\bolt-on.log` and check for one `stats readout:` block with the gun
   name, each slot and fitted part, the four menu stats with stock, fitted and
   difference, raw and minimum raw damage with stock, fitted and difference,
   and the fitted optic zoom. When `[extras] reticle_choice = 1`, the block
   also has the chosen reticle line; with the extra off, it has none. A gun that is not in the weapon database should
   log one plain "not in the weapon database" line instead. Press F10 with the
   mod off or a gun not allowed and check that nothing is logged.
8. **Run the self-check.** Hold the gun and press **F5** once. Wait for the
   self-check to finish; it walks all 54 parts and can take up to two minutes.
   Do not press F5 again or close the game while it runs. It safely restores
   your loadout at the end.
9. **Run the model box dump.** Press **F7** once. Wait for the dump to finish.
   Do not press F7 a second time; that stops it early.
10. **Close LarpCity normally** so the log files are complete.

## Keys at a glance

| Key / control | Action |
| --- | --- |
| `F1` | Open the attachment editor (close with `Esc`) |
| `Esc` | Close compare first, then the editor panel |
| Up / Down | Move the editor cursor between slots |
| Left / Right | Move the editor cursor between parts |
| `Enter` | Stage the highlighted part (writes `config.toml`) |
| `Backspace` | Remove the fitted part in the chosen slot |
| `C` | Open or close the side-by-side compare view |
| Compare buttons | Pick Stock, Current build or Last compared on either side |
| `P` | Open or close photo mode (editor) |
| `B` | Cycle photo background (photo mode) |
| `Enter` / `S` | Save a photo PNG (photo mode) |
| `+` / `-`, wheel | Zoom photo mode in or out |
| `L` | Save the loadout card PNG (editor) |
| `R` | Cycle the fitted optic's reticle (editor Optic slot) |
| `1` to `9`, `0` | Pick editor slots 0 to 8, or slot 9 (Paint) |
| Left click | Fire one shot |
| `R` | Reload the gun (outside the editor) |
| `F5` | Run the 54-part self-check (wait for it to finish) |
| `F7` | Run the model box dump once (wait for it to finish) |
| `F9` | Quick-test parts on the held gun without the editor; each press fits the next valid part and shows a short on-screen line |
| `F10` | Write one stats block for the held gun to `logs\bolt-on.log` and show a short on-screen line |
| `F3` | Reload `settings.ini`, `config.toml` and keybinds after a hand edit |

The editor extra keys (`P`, `B`, `Enter`/`S` photo save, `L` and `R`) only do
anything when their `[extras]` switch in `settings.ini` is `1`; all three
extras default to `0`.

## Run the report

In the Bolt-On repo folder:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\acceptance.ps1 -Root "C:\Larp"
```

It reads these four files from the session:

- `C:\Larp\logs\bolt-on.log`
- `C:\Larp\logs\bolt-on-selfcheck.log`
- `C:\Larp\logs\bolt-on-model-boxes.json`
- `C:\Larp\mods.ini`

It prints one `PASS`, `FAIL` or `UNKNOWN` line for each of the 13 features:

DLL loaded; hook addresses matched; held gun detected; attachment spawned;
attachment followed the gun; part model swapped; stock shot unchanged;
attachment shot differs; reload unchanged; editor opened from Mod Settings;
F1 window opened; self-check ran; box dump ran.

Every `FAIL` or `UNKNOWN` line has a `NEXT:` line with one thing to try. The
whole report is written to:

`C:\Larp\logs\bolt-on-acceptance.txt`

## What to send back

Send **`C:\Larp\logs\bolt-on-acceptance.txt`** back. That file replaces a
written description of what happened. If a `NEXT:` line asks for another file,
send that file too:

- `C:\Larp\logs\bolt-on.log`
- `C:\Larp\logs\bolt-on-selfcheck.log`
- `C:\Larp\logs\bolt-on-model-boxes.json`
- `C:\Larp\mods.ini`

Do not send `larp.exe`, and do not send game files.
