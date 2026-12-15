# What LarpCity v1.3.1 offers a mod

Checked on 2026-12-15 against the LarpCity `v1.3.1` tag (commit `354ae05`),
source at <https://git.larpcity.xyz/larpcity/larp>. No game was started and no
game files were read. Paths below are from the LarpCity source tree.

## Short answer

LarpCity v1.3.1 loads `.dll` and `.asi` files from `mods\` with
`LoadLibraryW`. That is the whole mod interface. The loader calls no export,
keeps no handle, and provides no callback, config key, data file, asset swap
or script loader. A loaded DLL is native code in `larp.exe`: it can call Win32,
spawn threads, patch memory, write files or set environment variables, like a
trainer. It gets no weapon, attachment, UI or asset API.

So Bolt-On's Lua/TOML/JSON/GLB/WAV package cannot change LarpCity today. No
Bolt-On data was wired to a fake override. The smallest real change for the
game is in the last section.

## Mod loader: what happens

| Checked | What the source does | Where |
| --- | --- | --- |
| Folders | Looks in `<larp-root>\mods`, `<exe-dir>\mods` and `%LOCALAPPDATA%\larp\mods`, in that order. Missing folders are skipped. | `apps/larp/src/mods.rs:100-111`, `116-118` |
| Files | Top-level files only, not subfolders. Extensions `.dll` and `.asi` (case-insensitive). Entries are sorted per folder. The first file with the same lowercase name wins. | `apps/larp/src/mods.rs:116-137` |
| Disable switch | `LARP_NO_MODS=1` returns before any folder is read. | `apps/larp/src/mods.rs:96-99` |
| Load call | Calls `LoadLibraryW` on each path. The returned handle is checked for null and then dropped. A failure is logged as a Windows error and the game continues without that mod. | `apps/larp/src/mods.rs:25-38`, `140-155` |
| Platform | On non-Windows builds `load_library` returns an error, so `mods\` is not loaded there. | `apps/larp/src/mods.rs:39-43` |
| When | Only on the `larp.exe run ... --execute` path. The normal launcher uses that path. `winmm.dll`, MFG Unlocker and `mods\` load in that order. | `apps/larp/src/main.rs:222-226`, `apps/larp/src/mods.rs:162-167`, `package/bin/launch.ps1:116` |
| Host name | `LARP_HOST_NAME` shows the main module under another file name while the mods load, then restores the real name. This only helps mods that check the host executable name in `DllMain`. | `apps/larp/src/main.rs:224`, `apps/larp/src/host_name.rs:1-16` |
| Load timing | Mods load before `run::run` reads and maps the title image, before LarpCity loads its settings and installs its title hooks, and before the title main thread starts. There is no title-ready callback and no per-frame callback. | `apps/larp/src/main.rs:222-226`, `apps/larp/src/run.rs:26-41`, `178` |
| Data in the mod folder | Only `.dll` and `.asi` files are read. Other files in the folder are ignored. Because the scan is not recursive, `Larp\mods\LarpHook\packages\...` is invisible to LarpCity. | `apps/larp/src/mods.rs:116-137` |
| Exports, callbacks, globals | The loader never calls `GetProcAddress` on a mod handle and never stores the handle. No exported function, callback table or global variable is provided to mods. LarpCity's own title hooks and `KnownBuild` offsets are internal, not an exported mod API. | `apps/larp/src/mods.rs:25-38`, `140-155`, `crates/larp-game/src/lib.rs:1-35` |
| What native code can do | `DllMain` runs inside the `larp.exe` process and has normal native Windows access: Win32 APIs, threads, memory patching, file and registry access, and the environment block. It can set `LARP_*` variables before `run::run` reads them. This is what trainers use, but it is not an attachment interface and needs its own native code and verified title offsets. | `apps/larp/src/main.rs:222-226`, `crates/larp-game/src/lib.rs:1-35` |

## Config, data, asset and script paths checked

| Checked | What the source does | Where |
| --- | --- | --- |
| Title package and drives | `G:` is mounted to the title folder and `T:` to the title's temp folder. Persistent storage is under `data\<title-id>\storage`. The title reads its own files through host file calls with virtual-drive paths rewritten. There is no mod overlay and no content/add-on package. | `apps/larp/src/run.rs:67-82`, `crates/larp-hle/src/modules/files.rs:50-83`, `140-183`, `crates/larp-hle/src/modules/xpackage.rs:1-3` |
| Title manifest | Reads `MicrosoftGame.config` from the title folder for `TitleId`, store id and storage size. It has no weapon or attachment fields. | `apps/larp/src/run.rs:70-71`, `crates/larp-hle/src/runtime.rs:90-108` |
| Launcher config | `game-dir.txt` names the game folder. `options.ini` holds only `frame_rate` (30, 40 or 60) and `stream_budget` (default or MB). Both are read by the PowerShell launcher before `larp.exe` starts; unknown keys are rejected. | `package/bin/launch.ps1:14-18`, `20-37` |
| LarpCity settings | `settings.ini` sits in `data\<title-id>\` and is loaded before the title starts. It holds the layer's display, graphics, input and menu settings, plus the layer key `pipeline_cache_dir`. `menu_style.ini` beside it only styles the F10 overlay. Neither has weapon or attachment keys. | `apps/larp/src/run.rs:178`, `crates/larp-hle/src/runtime.rs:116-118`, `crates/larp-hle/src/settings.rs:480-520`, `613-615`, `crates/larp-game/src/settings.rs:1-17` |
| Input key config | `controls.ini` or `LARP_CONTROLS_INI` gives keys, mouse settings and a few driving options. It does not hold item or weapon data. | `crates/larp-hle/src/settings/extra.rs:105-129`, `crates/larp-hle/src/modules/gameinput/mouse.rs:727-763`, `860` |
| Input script | `LARP_INPUT_SCRIPT=<path>` reads a text file of timed gamepad steps (press, down, up, stick, trigger). It injects input only; it does not define items, stats or assets. | `crates/larp-hle/src/modules/gameinput/script.rs:1-29`, `306-315` |
| Trainer shared page | `LARP_TRAINER=1` maps one 4 KiB page at `0x5A52_4F58_0000` (the normal launcher sets it). It carries the host pad buttons, a menu-open flag and a heartbeat so a mod menu can pause gamepad input while open. It has no attachment or asset fields. | `crates/larp-hle/src/modules/gameinput.rs:768-775`, `1814-1881`, `crates/larp-hle/src/modules/mod.rs:66-71`, `package/bin/launch.ps1:108` |
| Shader replacement | `LARP_SHADER_REPLACE=<folder>` reads DXIL shader files named `<hash>.<stage>.dxil` (plus optional `.views` and `.interface`). This replaces rendering shaders only; it is not game data, UI text, models or weapon config. | `crates/larp-gpu/src/shader_replace.rs:1-9`, `198-205`, `234-250` |
| DLL folder overrides | `LARP_FSR_PATH`, `LARP_DITTOSR_PATH`, `LARP_DLSS_PATH`, `LARP_STREAMLINE_DIR`, `LARP_AFTERMATH_PATH` and `LARP_SDL_PATH` choose folders for graphics/upscaler/input DLLs. The launcher also looks for a `fidelityfx` folder. These replace libraries, not game assets. | `crates/larp-gpu/src/ffx.rs:364-396`, `crates/larp-gpu/src/dlss.rs:602-605`, `crates/larp-gpu/src/slfg.rs:171-182`, `crates/larp-gpu/src/aftermath.rs:166`, `crates/larp-hle/src/modules/gameinput/sdl.rs:144-161`, `package/bin/launch.ps1:47-52` |
| Environment and path variables | `LARP_GAME_DIR`, `LARP_CACHE_DIR`, `LARP_DATA_DIR`, `LARP_PIPELINE_CACHE_DIR` and the `LARP_*` rendering/input options change host paths and the layer's own settings. None defines a weapon, attachment, model, texture or sound override. | `crates/larp-core/src/config.rs:11-31`, `apps/larp/src/run.rs:285-329`, `docs/environment-variables.md` |
| Lua and packages | LarpCity has no Lua runtime, no `.larpmod` reader and no package-data loader. It never reads Bolt-On's `main.lua`, `mod.toml`, `config.toml`, `assets/models/` or `assets/sounds/`. LarpHook is a separate native mod; LarpCity only loads its DLL from `mods\`. | `apps/larp/src/mods.rs:116-137` |

## Smallest change LarpCity needs to allow attachments

LarpCity does not need to read `.larpmod`; LarpHook owns package loading. The
missing piece is a small native hook interface from `larp.exe` to the mod
layer, so Bolt-On can reach real title data.

1. **Keep the module handle and add one optional export call.** Keep the
   `HMODULE` from `LoadLibraryW`, and call one exported entry point, for
   example `LarpCityModInit(const LarpCityModApi *api)`, after `run::run` has
   mapped the title and installed its hooks. `load_all` currently runs before
   the title is mapped, so it has no title-ready point (`main.rs:222-226`,
   `run.rs:26-41`). A version number in the struct lets LarpCity add calls
   later.
2. **Expose one verified weapon read/write hook.** In that struct, include
   functions to read and write one weapon field for a known build, using the
   same per-build `KnownBuild` offset pattern already used for the prompt hook
   (`crates/larp-game/src/lib.rs:1-35`). One field, such as magazine capacity,
   is enough for a first real attachment effect. Include a restore call so the
   mod can undo a change and a journal rule can clean up after a crash.
3. **Add UI, model or sound calls only when needed.** A stat hook shows one
   attachment effect. Names, icons, models and shot sounds need a text/UI hook
   and a model/audio hook as well. That is a larger change than the stat hook.

A generic mod data folder alone is not enough. LarpCity's file layer only
maps virtual drives (`files.rs:50-83`, `140-183`), there is no content package
(`xpackage.rs:1-3`), and LarpCity source has no weapon/attachment data parser.
A data-only solution would also need a verified title data format and a hook to
apply it at runtime.

## What Bolt-On does now

Bolt-On's package still loads through LarpHook, builds its catalogue, plans
`config.toml` and logs the plan. In LarpCity v1.3.1 nothing in the game draws
the prompt or models, plays the sounds or changes a gun stat. `BoltOn.apply`
returns `UNSUPPORTED`. No game files are edited and no guessed offsets are
used. `docs/ASSET_GAPS.md` lists the remaining gaps.
