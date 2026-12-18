# Changelog

All notable changes to the Bolt-On mod. The mod id is `larp.bolt-on`, and the
version here matches `native/bolt-on-mod/Cargo.toml`.

## 1.4.2

- Sound playback uses a private Windows `winmm` `waveOut` voice instead of the
  process-wide `PlaySoundW` channel. Stopping or replacing a clip resets and
  closes only the mod's own voice, so it can never cut a game sound; a failed
  new clip clears the old playing state instead of restoring it. A machine with
  no audio device skips playback without failing. Sound cache checks, duplicate
  events, stowed guns, reload overlap and per-gun allow checks are fixed.
- Recipe generation now removes DC offset before limiting and the end fade; the
  sound audit measures the worst DC offset against a 1% full-scale limit and
  reports it in `sound-clips/SOUND-AUDIT.md`.
- Installer cleanup: `tools/install-mod.ps1` removes old v1.4.0
  `SideArmSounds` and `PistolReloads` folders from `mods\BoltOn\` on every
  install (read-only files included) and logs `removed legacy sound folder`.
  The runtime still ignores those folders. Tests sweep all 59 guns and 16
  sound parts, every family with old folders present, and both fitted shot
  parts on one gun playing one clip.
- F1 editor fit greying: the held gun is resolved from the runtime auto-match
  (with last-known fallback or a plain `No gun detected` state). Parts whose
  slot the gun's family/class does not support, and all parts when the gun is
  off in `[guns]`, are dimmed and cannot be picked, staged or saved. The list
  refreshes when the held gun changes while open; compare, F9 quick cycle,
  stats preview, F10, self-check and the loadout card ignore non-fitting
  selections. Small window layouts, DPI changes, live reload, malformed
  section headers and malformed share-code numbers are handled safely. The GTA
  rule stays: every gun that supports a slot accepts the same parts for that
  slot.
- On-screen `BOLT-ON ON` badge under `[extras] badge = 1` (on by default): a
  small, low-opacity, click-through top-right corner indicator while the mod
  is enabled and effects are active; hidden on F8 off, F3 reload applies the
  setting, and saves keep it. It repositions on display changes, has no timer
  and does no per-tick Win32 work unless its state changes. Photo mode and the
  loadout card stay off by default. Doctor, START-HERE, README and the guide
  document the new switch and editor fit rules.
- Installer and uninstaller safety: Bolt-On conflicts are checked before
  BBC-mods files are unpacked, read-only mod files are handled, and uninstall no
  longer restores unrelated `*.bolt-on.bak` files.
- Hook, model and memory safety: live spawned parts are freed when the attach
  path turns off, stale player and weapon pointers are checked, hook publish
  and bind races and torn snapshots are fixed, model box JSON recursion and
  game pointer checks are bounded, log rotation keeps its 2 MiB cap, duplicate
  DLL loading is handled, and config and settings writes are atomic.
- Tooling and docs: doctor, load probe, model audit, pack and verify checks and
  docs match the 14 slots, 58 add-on parts and 70 model GLBs. Fixed stale slot
  lists and tool counts, keybind help text (F1 opens the editor) and the GUIDE
  editor slot count.

## 1.4.1

- Sound fix: the legacy `SideArmSounds` and `PistolReloads` folders are
  ignored. Each gun and sound case now holds one clip, so a shot or reload
  never cycles through a shared list of every gun sound. Held `EVENT_SHOT` and
  `EVENT_RELOAD` bits play once until they clear, which stops bursts while the
  event stays set. `tools/install-mod.ps1` no longer copies the legacy folders.
  The Windows smoke test checks that one shot event plays exactly one clip with
  the expected sound, and that a stock gun with no fitted part plays no mod
  sound.
- Four new attachment slots after the existing ten: `bipod`, `bayonet`,
  `flashlight` and `grenade_launcher` (14 slots, 70 items, 58 add-on parts).
  Same GTA rule: every family that supports a slot accepts the same parts.
  Families: bipod (smg, rifle, sniper, lmg), bayonet (smg, rifle, sniper,
  shotgun), flashlight (all six), grenade_launcher (smg, rifle, shotgun).
  Class rows updated for all 59 guns; launcher and stun keep their old slots.
- New parts and effects: `flashlight.torch` (price 150, move -2, tag `light`,
  Handling -0.1) spawns a real wide beam and dot entity in game with the
  verified object spawn/matrix path and a `WorldProbe` raycast; it can coexist
  with the laser, and there is no dynamic light or tint. `bipod.harris` (price
  400, recoil -4, spread -8, ads +8, move -5, Accuracy +0.8, Handling +0.3)
  writes the real accuracy stat change and models its handling; there is no
  verified bracing hook. `bayonet.blade` (price 150, recoil -2, ads +2, move
  -1, Handling -0.2) and `grenade_launcher.m203` (price 700, recoil -6, ads +8,
  move -5, Handling -1.2) are model plus modelled stats only: no verified melee
  or extra fire-mode path.
  Built-in defaults cover 46 non-stock parts; `settings.ini` stays trimmed.
- Editor and tools: F1 editor shows 14 slot cards in two columns of 7; existing
  10 cards keep working. 1-9/0 still picks slots 0-9; arrows/click select the
  new slots. Compare, loadout card, F9 cycle, F10 build line, self-check (58
  parts, 101 recipe models) and `config-attachment-models.toml` include the new
  slots. Box dump still checks 121 names. Share codes are `B2` for the 14
  mounts; older `B1` codes are refused as older.
- Models and recipes: 10 new recipe rows use existing game models plus
  `w_at_flashlight_torch_02` and `w_ammo_40mm_01`; 101 recipe models from 65
  distinct game models in 24 composite recipes and 34 single-model rows.
  8 new offline GLBs: copies of existing models for the none/bipod/flashlight
  parts and interim GPL-3.0-or-later procedural shapes for `bayonet.blade` and
  `grenade_launcher.m203`. Existing GLBs, WAVs, textures and stream files are
  untouched. New copies reuse the existing credits; Sketchfab picks are listed
  in `docs/ASSET-CREDITS.md`.
- Tests: new checks for the four slots' family/class fit, stat deltas, built-in
  defaults, config parse/save round trip, flashlight beam/dot spawn/follow/free
  and laser coexistence, editor 14-card layout and 58-part/101-model self-check,
  plus updated fixtures, counts and regenerated pages/icons/previews.

## 1.4.0

- Gun stat writes and restore: fitted non-optic parts change the real
  accuracy block and raw damage per shot in memory; the editor previews the
  changes, F9 quick cycle applies them, and F10 writes them to the log. F8
  off/on, F3 reload, gun change and mod off restore every applied gun to stock
  exactly. Raw damage stays clamped, early exits restore applied weapons, and
  stat restore is covered by runtime tests.
- Optics FOV zoom: a fitted optic narrows the aimed camera frame FOV by its
  zoom value (1.1x to 8.0x, 6 degree floor, aimed range 5-42 degrees). Hip,
  un-aimed and cutscene FOV above 42 degrees stay unchanged; stock returns on
  un-aim, optic removal, F3 reload, F8 off and shutdown. Edit `[optic_zoom]`
  in `config.toml`; the hook logs `camera=true` when placed.
- Dedicated laser slot (`laser.dbla`): a tenth slot with an offline model and
  a real in-game spawned beam and dot entity that follow the held gun and aim.
  See `docs/GUIDE.md#laser` for the limits and the laser credit.
- Side-by-side compare view in the F1 editor: press **C** to compare Stock
  with Current build, or pick Stock, Current build and Last compared on either
  side. Both sides show fitted models at one scale, fitted part names, the
  four stat bars, raw damage and the change in the middle column.
- **F9** quick-test part cycle: each press fits the next valid part in the
  next slot for the held gun family and class, saves `config.toml`, applies
  stats/model/sound and shows a short on-screen line. Slots run in editor order
  and wrap.
- **F10** stats readout: writes one block to `logs\bolt-on.log` (gun, build,
  four menu stats with stock/fitted/diff, raw and minimum raw damage, optic
  zoom) and shows `Stats: <gun> -> log`. Unknown guns log a plain line; mod
  off, no gun or not allowed is a quiet no-op.
- Optional `[extras]` off by default: **Photo mode** (`photo_mode = 1`, **P**)
  hides panels, lets drag/arrow/wheel frame the gun, **B** cycles backgrounds
  and **Enter**/**S** saves a 1280x720 PNG to `screenshots\bolt-on\`; **Loadout
  card** (`loadout_card = 1`, **L**) saves a 1280x720 read-only card. Off extras
  hide their buttons, labels and keys and do no work.
- `[part_effects]` defaults now live in code for all 42 non-stock parts with
  effects. The shipped `settings.ini` has an empty section with commented
  examples; add `part_id = field=value` lines to override one field or add an
  effect. Old full 42-line tables still load the same effects and log one short
  warning, not 42. F3 reload re-reads the file, and removing the section returns
  to the built-in defaults.
- `settings.ini` comments are shorter and plain, with no change to the settings
  or their meaning.
- Reticle choice was removed: `[extras] reticle_choice`, the R key and Reticle
  button, `[reticles]`, reticle drawing, log lines and the F10 reticle line are
  gone. Guns use the game's normal reticle. Old `settings.ini` files with
  `reticle_choice = 1` still load and log one warning that the setting is gone
  and ignored. `docs/ROADMAP.md` notes the dropped live reticle editor and what
  it would need.
- `[guns]` is now exceptions only: every gun is on by default, the same set as
  the old 59-line list of `= 1` entries. The shipped `settings.ini` has an empty
  `[guns]` with a short comment; add `gun name = 0` to turn one off or `= 1` to
  turn it back on. Old full 59-line lists still load the same and log one short
  warning, not 59.
- The shipped `settings.ini` `[keys]` section now lists only the core keys.
  Optional keys (`toggle`, `selfcheck`, `dump_boxes`, `editor_photo`,
  `editor_card`, `editor_background`, `editor_zoom_in`, `editor_zoom_out`) keep
  their built-in defaults and can be added back under `[keys]` by name.
  `bolt-on-keys.ini` uses the same trimmed defaults.
- Optional `[extras]` stay quiet when off: a fresh install no longer logs an
  extras line.
- `[keys]` and `bolt-on-keys.ini` fail safe on duplicate or clashing keys:
  duplicate action lines and duplicate `[extras]` lines warn and the later
  valid value wins; a key already used by another action (including F8, F1 or
  another editor key) warns and keeps its default so two actions never fire
  from one key. Rejected `settings.ini` key lines stay authoritative and do
  not fall through to the fallback file. Turning `photo_mode` off releases an
  active photo drag with the window state cleared.
- The legacy LarpHook `.larpmod` path is gone from `main`: `main.lua`,
  `mod.toml`, `tests/bolt_on.rs`, the old Lua sound tools and `install.ps1`,
  `pack.ps1` and `pack.sh` are removed from main and kept only on branch `old`.
  The README names the BBC-mods native Windows DLL plugin as the primary
  package, and `tests/version.rs` checks the legacy paths stay gone.
- The native plugin crate version is now `1.4.0`; the startup log, self-check
  and acceptance tests report `1.4.0`. A test fails if the plugin crate, its
  lockfile, this changelog heading or the bundled BBC-mods files drift apart.
- Native plugin clippy now runs in both Linux and Windows CI with Rust 1.98.1,
  and native plugin tests run in Windows CI. The release workflow builds and
  verifies the package and attaches the BBC-mods zip as its own release asset.
- Bundled BBC-mods loader: the unmodified official
  `bbc-mods-universal-0.7.46.zip` (35,086,559 bytes, sha256
  `af398e7d2b2f3f896dd21905b2cd726e43c301fc416b56530e9797609bd23f10`, GPL-3.0)
  is included under `bbc-mods/` in the release zip with its GPL-3.0 licence
  text and `NOTE.md` source link, and uploaded as a separate release asset with
  the same bytes. `tools/install-mod.ps1` and `tools/START-HERE.ps1` unpack the
  loader into `<Larp>\bin` only when it is missing, skip existing files, never
  edit game files, and keep an existing or newer loader unless the user passes
  `-ReplaceBbcMods`. `tools/verify-pack.js`, `tools/pack.js` and
  `tools/test-pack.js` check the bundled zip size and sha256.
- Bug hunt fixes: settings and keybind parsing reject malformed section
  headers, duplicate action lines and clashing keys with warnings; settings.ini
  save keeps comments and unknown keys; config rejects duplicate item slots,
  non-finite numbers and BOMs; runtime reload, self-check lifecycle, sound
  fallback, F8 off/on restore, hook safety, stream override start state,
  quick-cycle family fit and editor input/minimise/drag handling are fixed;
  log rotation and self-check output stay under the size cap; package tools
  skip temporary files and reject them in `verify-pack.js`, and tool checks
  report missing files and bad sections plainly.

## 1.3.0

- A gun registry: `assets/guns/guns.json` lists the 63 named guns, each in one of
  ten classes (pistol, revolver, SMG, assault rifle, shotgun, sniper, machine
  gun, launcher, thrown, stun), with the slots the class takes and the parts it
  refuses (`docs/GUIDE.md#gun-registry`). `BoltOn.fits` and the editor's `fits` take a gun id
  as well as a family: a launcher refuses a suppressor, a revolver a magazine,
  with the slot named. A family name answers exactly as before. `BoltOn.gun`,
  `BoltOn.guns` and a `gun = "<id>"` config key are new. The editor has a gun
  list; picking a gun removes the parts it refuses and says which, and the 3D
  view says its model is a stand-in. `test-fit.js` and a fixture keep the mod and
  the editor in step.
- The shot sound follows the parts. One rule table, `sound_rules` in
  `guns.json`, picks the case in both the mod and the editor; the editor marks
  that case and **Fire** plays it. A sound picked by hand is now an override,
  and builds saved with one still load. `BoltOn.shot_target` gives a gun's own
  shot for the case: its measured numbers changed by fixed, documented rules.
- The editor makes each shot in the page (`synth.js`) from the picked gun's
  measured numbers, and carries no audio: the 358 KB sound block and `sounds.js`
  are gone. `bolt-on-3d.html` went from 985,079 to 661,949 bytes and
  `bolt-on-editor.html` from 629,209 to 306,188. `test-sound-bands.js` measures
  all 828 clips against their targets. The mod still ships and asks for the
  twelve WAVs, and the loader still has no audio hook, so nothing is heard in the
  game.
- The repository stores text with LF line ends (`.gitattributes`).

- The twelve shot sounds are rebuilt so a shot sounds like a shot. Nate
  measured two recordings of a real sidearm as the target, and every clip is
  now inside those windows: the share of energy in 200-1000 Hz went from 0.002
  to 0.065 up to 0.37 to 0.49, the 4 kHz and up share from 0.03 to 0.54 down to
  0.049 to 0.094, the centroid from 525-7280 Hz down to 1024-1481 Hz, and the
  decay to -20 dB from 95-279 ms out to 239-344 ms. Each clip is three layers
  with their own envelopes and pitch: a crack 0-15 ms wide over 1-5 kHz, a body
  150-900 Hz that peaks just after it, and a room 300-460 ms. The four cases
  change the balance, not the sound: suppressed lowers the crack and the tail
  and darkens the top, compensated keeps the crack and adds an 11 ms ring above
  4.6 kHz, the long barrel adds body and a longer tail. A shot is one hit: no
  clip has a second copy of itself, and the level never comes back up by more
  than 3.4 dB. The page carries the clips at 32,000 Hz again, not 15,000, which
  is where the crack lives, so the sound block grows from 169,392 to 358,268
  bytes and `bolt-on-3d.html` from 793,970 to 982,862.
- `test-sound-bands.js` holds the twelve clips to the shape of Nate's
  recordings: the four band shares, the centroid and the decay to -20 dB, with
  0.03, 100 Hz and 40 ms of margin, plus one hit per clip. It fails if a clip
  drifts back to a low thump. `tools/measure_sounds.py` prints the same table,
  and `docs/GUIDE.md` has the windows, the recipe and the numbers.
- The attachment screen is much smaller. `bolt-on-3d.html` went from 984,810 to
  793,970 bytes and `bolt-on-editor.html` from 554,190 to 438,209, with nothing
  taken out: 59 parts, three rifles, twelve sounds, five finishes and every test
  are still there. Three cuts did it, and none can be seen. The shot sounds are
  mixed at 15,000 samples a second instead of 22,050, which takes the block from
  248,924 to 169,392 bytes and keeps every clip 0.40 s long, within 0.05 of its
  old peak and 0.8 dB of its old level. The part models carry no texture
  coordinates, which the viewer never read, and their positions are written in
  16 bits with one scale for the part: the model blocks go from 311,236 to
  253,136 bytes. The code and the style sheet go into the page without comments
  or spare space, from 147,824 to 102,933 bytes and from 28,501 to 22,443; the
  source files keep both.
- `models.js` makes the small copy of each model at build time, `pack.js` strips
  the page's own code, and `BOLT_ON_FULL=1` builds the old page beside the new
  one for a picture comparison. `test-models.js` checks all 62 files: the same
  triangles, normals and colours, and a box that moves by 0.006 mm at most. CI
  runs it. `docs/GUIDE.md#offline-editor-and-load-times` has what the page held, biggest first, and the
  before and after of every cut.
- A build can be shared with another player with no server. **Share build**
  turns the current build into one short text code: every part, its mount, its
  finish, the magazine, the stance and the sound picked for the build. **Copy
  code** puts it on the clipboard, and the same code sits in a read-only box that
  can be selected and copied by hand when the clipboard is not allowed.
- **Load build from code** reads a pasted code and shows the name, the parts, the
  price and the stats before anything changes; the build loads on a second press.
  A code from an older or newer version of the page, a damaged or cut-short code,
  junk text, an empty paste and a code with a part or sound this page does not
  have are each refused with one plain sentence, and the current build stays as
  it was. The code starts with its version (`B1`) and carries a checksum.
- The code is short: 51 characters for an empty build, 71 for a build with all
  nine mounts filled and a name. It holds no player name and no time, and a code
  re-exports to the same `config.toml` it came from. `share.js` holds the form;
  `bolt-on-3d.html` is now 984,810 bytes and `bolt-on-editor.html` 554,190.
- `test-share.js` covers the round trip for every starter build and a full
  9-slot build, every refusal, and the two-press load, and writes a picture of
  the share panel at 1024×768 and 390×844. CI runs it. The guide has a **Share a
  build** section.
- The twelve shot sounds can be heard in the attachment screen. A **Shot
  sounds** section beside the finish picker has one row per sound: a press
  plays it, a second press stops it, and only one sound plays at a time. Each
  row shows its length and has a mute of its own. There is a volume slider and a
  mute button, and both are kept in the editor's saved settings, so a reload
  brings them back.
- **Pick a sound for this build** saves that choice with the build and in the
  saved build list. The loader still cannot play a sound in the game: there is
  no audio hook yet, so nothing in the game changes. A line under the section
  says exactly that, and the guide says the same.
- The sounds travel in one block, unpacked only when a sound is first played.
  Each clip is mixed to 22,050 samples a second, cut to 0.40 s and faded, so all
  twelve fit in 249 KB instead of 760 KB of WAV. `bolt-on-3d.html` went from
  701,302 to 967,665 bytes; the budget is 1,000,000 and `docs/GUIDE.md#offline-editor-and-load-times` has the
  method and the numbers.
- `test-sounds.js` works the section in a headless Chrome: every row and its
  button, one press plays one sound, a second press stops it, a second row takes
  over, the volume and the mute and the picked sound survive a reload, the page
  asks the network for nothing, and the page and the block stay inside their
  budgets. `test-load.js` gained the size check and a check that nothing is
  unpacked before a play; `test-guide.js` fails if the guide names shot sounds
  without saying the game has none. CI runs all of it.
- The attachment screen works under a finger. One finger drags to turn the gun,
  two fingers pinch to zoom by the ratio they move, and a tap is a tap: a wobble
  of up to 8 px turns nothing and counts as a tap, so the page can tell the two
  apart. The canvas takes the whole gesture, so the page never scrolls under a
  finger, and the mouse keeps its old drag and wheel. A tap on a mount opens that
  mount, and a tap on a part row fits the part; a mouse click on a row still
  previews it.
- The screen folds for a tablet held upright and for a phone. Below 900 px the
  gun keeps the top of the screen and the nine mounts become a strip along the
  foot of the screen, which scrolls sideways inside itself; the part list is a
  drawer that slides up from the bottom with a Close button. No text is smaller
  than the desktop page, and no page has a sideways scroll at 1024×768,
  820×1180 or 390×844. The camera measures every corner of the gun and its
  parts where the perspective puts it, so a wide short view no longer crops the
  barrel.
- `test-touch.js` sends real touch events to a headless Chrome with a touch
  screen: drag, pinch, a tap that must not turn the gun, a tap on a mount, a tap
  on a part row, a drag that must not scroll, and the drawer. It opens the page
  at 1024×768, 820×1180 and 390×844, checks every size for a sideways scroll and
  a reachable gun, mount strip and part list, and writes a picture per size to
  `shots/sizes/`. `test-load.js` gained two checks for the wide layout. CI runs
  both.
- The attachment screen opens much faster. Each model is stored as a packed
  block of its own and the browser unpacks a block when it is first needed, so
  the page is 693,459 bytes instead of 2,166,146 with no library and no second
  file. The layout and the part list are drawn before any model, the gun follows
  with a small "Drawing the gun…" line that removes itself, and only the rifle
  on screen is decoded: the other two wait for the rifle switch, and a part is
  decoded when it is fitted. The picture sheet goes in on an idle moment after
  the gun. At 4× slower processor the list is on screen in 99 ms instead of
  417 ms and the screen is usable in 278 ms instead of 420 ms; at 8×, 232 ms
  instead of 740 ms and 423 ms instead of 748 ms. `docs/GUIDE.md#offline-editor-and-load-times` has the
  method and every number.
- `measure-load.js`, `load-probe.js` and `cdp.js` time a page from opening the
  file to a usable screen in a headless Chrome, with the processor slowed down.
- `test-load.js` opens the real page from `file://` in a headless Chrome and
  checks that one rifle is decoded for the first screen, that the rifle switch
  decodes the next one, that a fitted part is decoded when it fits, and that the
  rows show their picture. It skips with exit 0 when there is no Chrome, and CI
  runs it.
- The player guide: `tools/bolt-on-gui/guide.html`, built by `build-guide.js`
  from `guide.src.html`. It says what Bolt-On is and that it is not usable in
  the game yet, how to open the screen, the nine mounts, how prices work, how to
  save a build and move it to another browser, how paints and finishes work, a
  gallery of the three starter builds, and a row for every part with its
  picture, price and change. One file, no script, no external link.
- The gallery pictures come from the real screen, not by hand: `shots.js` opens
  `bolt-on-3d.html?build=<id>&shot=1` in a headless Chrome once per starter
  build, which fits the build and leaves only the gun, and writes the PNGs to
  `shots/guide/`.
- Every page now carries the package version and the build day in a corner,
  from `mod.toml` and `tools/bolt-on-gui/build-date.txt`.
- `test-guide.js` checks the built guide: under the 1,200,000-byte budget, no
  `http://`, `https://`, `src="/` or `@import`, no script, a row for every part,
  the stamp against `mod.toml`, and one picture per starter build. CI runs it.
- The attachment screen draws a real stand-in rifle instead of boxes. Three
  rifles: a short carbine, a standard rifle and a long marksman rifle. Each has
  a stock, a pistol grip, a magazine well, a handguard with a top rail, a
  barrel, a muzzle thread and a receiver with an ejection port. They are our own
  models in `assets/models/guns/`, built by `tools/bolt-on-models/build_guns.py`
  with no Blender and no game asset: 298,227 bytes for the three files and the
  mount table, under the 400 KB budget.
- `assets/models/guns/index.json` gives the mount offset and rotation for all
  nine slots on each rifle. The screen places every fitted part on its mount,
  and the muzzle mount follows a fitted barrel.
- A small switch over the gun picks the rifle: carbine, rifle or marksman. The
  parts re-seat when it changes, and the gun family picks a sensible rifle.
- The screen is a dark studio now: a soft key light, a rim light, a gradient
  background and a soft shadow under the gun. The sheet, the compare column, the
  fit rules and the `config.toml` export are unchanged.
- `test-viewer.js` checks the three rifles: the part count and the triangle
  count stay in a band, each rifle has a body, barrel, stock and magazine
  group, and every rifle reports a mount for all nine slots.
- Saved builds. The 3D screen keeps a build list in the browser's own storage:
  save the current build under a name, load it, rename it and delete it. Each
  row shows the gun, the number of parts and the build price. One button copies
  the whole list as plain text and one reads it back in, so a build can move to
  another browser by copy and paste. A broken or unknown build is refused with
  one line and the saved list is left alone.
- Finishes. A part can take one of five built-in finishes: matte black, tan,
  olive, brushed metal and two-tone camo. The colours and the patterns are made
  in code, with no image file. A finish applies to one part, and there is a
  "same finish on all" button and a reset. A finish changes no stat, price or
  rule, and the screen says so.
- The `config.toml` export carries a `[finishes]` table, so a build reads back
  the same. The mod ignores that table.
- `test-builds.js` checks the build list: save, load, rename, delete, the text
  round trip, 16 broken texts refused with the saved list unchanged, a finish
  that changes no stat, price or rule, and the export read back in.
- Part pictures. The part list was text only. Now every part has a small picture
  beside its name in the list, and the part you pick shows its picture in the
  left panel with its name and price. The pictures are drawn in code at build
  time from the part models themselves: a plain three-quarter view on a dark
  plate, light enough to read at 48 pixels and made without a shader.
  `tools/bolt-on-models/build_icons.js` renders all 47 into one sheet,
  `assets/models/icons/parts.png`, 81,522 bytes, with
  `assets/models/icons/index.json` giving each part its rectangle. The bytes are
  the same on every run, so a rebuild changes nothing.
- `test-icons.js` checks the sheet: every part has a rectangle, no two parts
  share one, the sheet stays under 200 KB, a rebuild gives the same bytes and
  the same index, and both built pages carry the sheet and draw a picture in
  every part row.
- A tablet and small-window layout. At 1200 pixels wide and below the parts move
  into a slide-over sheet that a **Parts** button opens and a tap on the dimmed
  screen closes, the slot tabs wrap to two rows, the saved builds and the finish
  controls stack, and every button is at least 40 pixels tall. The gun stays
  centred and nothing scrolls sideways at 1024 or 768 pixels wide. Above 1200
  pixels the desktop layout is unchanged.

## 1.2.2

- Reworked the shot sounds. Each shot is three layers added together: a short
  mechanical click, a body of filtered noise with a fast attack and a low
  thump, and a quiet room tail. The suppressed shot is duller with a longer
  tail, the compensated shot is sharper with a shorter tail, and the
  long-barrel shot is deeper.
- Each case now has three variants that differ in their noise seeds and their
  body pitch, listed in `assets/sounds/index.json`. `BoltOn.fire` asks for the
  next variant on each shot and wraps around, so repeated fire does not sound
  identical. Twelve files, 44.1 kHz mono 16-bit, each under 200 KB.
- `tools/make_sounds.py` writes `index.json` too, so the list cannot drift from
  the files, and the same script still gives the same bytes every run.
- `tests/sounds.rs` now checks the twelve files: a valid WAV, the listed size
  and length, that the variants of a case differ, that they share one length
  band, and that the brightness and length order is right (zero-crossing rate).
- New `docs/GUIDE.md`: a table of every muzzle and barrel part, the sound it
  picks and why, and the rule when two parts are fitted.
- The release now has the package on it. `tools/pack.sh` builds
  `larp.bolt-on-<version>.larpmod` from the sources and prints its size and
  sha256, and `.github/workflows/package.yml` runs it when a release is
  published and attaches the file, so a player always has something to
  download.
- Fixed v1.2.1, which was published without a package file on it: the same
  workflow attaches `larp.bolt-on-1.2.1.larpmod` to that release.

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
