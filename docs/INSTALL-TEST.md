# Install rehearsal test

`tools/test-install.ps1` proves that a fresh install works on a machine that
has never had the mod. It does not need LarpCity. It makes a fake game folder
in the system temp path and uses the real install, doctor, uninstall and
acceptance scripts against only that folder.

CI runs it on Windows on every push. `tools/windows-smoke.ps1` also calls it,
and the Windows CI job has its own step for it.

## What the rehearsal covers

1. Makes a fake game folder with a dummy `LarpCity.exe` and an empty `bin`
   folder. No real game files are read or written.
2. Runs `tools/install-mod.ps1 -GamePath <fake>` with the real DLL and the
   repo assets.
3. Checks what a real install must produce and prints a PASS line per check:
   - `bin\mods\BoltOn.dll` exists and is not empty;
   - `mods\BoltOn\config.toml` exists and parses;
   - `mods\BoltOn\config-attachment-models.toml` exists;
   - `mods\BoltOn\assets\models\` has 62 GLB files;
   - the sound clips are present with the pack count: 54 shot clips,
     53 reload clips, 863 attachment variants, and 2 base clips (970 clips
     plus 2 base clips);
   - `mods\BoltOn\stream\` exists.
4. Runs `tools/doctor.ps1` on the fake folder. The installed files must report
   OK and there must be no FAIL line.
5. Runs `tools/doctor.ps1 -Root <repo>` to check it reports a clear FAIL for a
   folder with no `bin`, without crashing.
6. Deletes `bin\mods\BoltOn.dll`, then runs doctor. It must report FAIL and
   name the missing DLL. It must not crash. The test then restores the install.
7. Deletes `mods\BoltOn\`, then runs doctor. It must report FAIL and name the
   missing `mods\BoltOn` folder. It must not crash. The test then restores the
   install.
8. Runs `tools/uninstall-mod.ps1` without `-Force`. It must refuse and change
   nothing. Then runs it with `-Force`, checks the printed removals, and checks
   the fake folder is back to its starting files. It also checks that a file
   outside the fake folder is untouched.
9. Runs `tools/uninstall-mod.ps1 -Force` on a second fake folder that has an
   older `BoltOn.dll` and a `mods.ini` with `bolt_on.*` keys and another key.
   It checks that install made a backup, uninstall removed the old DLL and
   restored the backup `mods.ini`, and uninstall removed only the `bolt_on.*`
   keys from `mods.ini`.
10. Runs `tools/acceptance.ps1` against the fake folder with no logs. It must
    exit cleanly with UNKNOWN or FAIL lines and must not throw. The report
    `logs\bolt-on-acceptance.txt` must exist and have one line for each of the
    13 features.

## What the rehearsal cannot cover

The fake folder has no game engine, so it cannot prove these things:

- Real LarpCity loads `BoltOn.dll` through BBC-mods (`xinput1_4.dll` and
  `bbc_mods.dll`) at startup.
- The real `larp.exe` hook bytes at `+0x258E220` match this game build, and the
  runtime hooks are placed.
- RawStreamer accepts the donor `.zdr` model for a stand-in part.
- The game window opens, parts render on the held gun, the editor responds to
  keys, and the F5 self-check and F7 box dump complete in a live session.
- The editor stat panel shows the four bars plus raw damage and the +/- part
  preview; a fitted non-optic part changes the real accuracy block and raw
  damage in memory and F8/F3 restores them. The Damage/Accuracy/Handling/Range
  menu bars still need a verified runtime offset (see `docs/GUIDE.md#stats-and-part-effects`).
- The live stock gun shot sound is unchanged and an attached part changes the
  shot sound.
- Real file permissions, antivirus or SmartScreen behaviour on that PC.

These need one short run on a real Windows PC with LarpCity installed.

## Commands on a real Windows PC

Install BBC-mods first (`bin\xinput1_4.dll` and `bin\bbc_mods.dll`). Replace
`C:\Larp` with the folder that holds `bin\larp.exe`.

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

`uninstall-mod.ps1` removes `bin\mods\BoltOn.dll`, any older `mods\BoltOn.dll`, the `mods\BoltOn\` folder,
the `bolt_on.*` keys in `mods.ini`, and restores any `*.bolt-on.bak` files made
by the install (for example `mods.ini.bolt-on.bak`). It leaves `logs\` in place.
It refuses to run without `-Force` and only touches paths inside the folder
passed to `-Root` or `-GamePath`.
