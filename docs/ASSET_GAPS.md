# Asset gaps: why the parts do not show in the game

Checked against the loader source on 2026-12-11. No game was started.

**Status:** `Larp.Assets` with `read` and `size` is merged into the loader
`main` (commit `c1c8fae`), behind `assets = true`. `Larp.UI.prompt` and
`Larp.Audio` are merged too, behind `"ui.prompts" = true` and `audio = true`:
the mod registers one `Customize` prompt and asks for its shot sound through
them. Both loader backends only record the call, because the game exposes no
draw hook and no audio hook, so a player sees no prompt and hears no shot. The
mod does not pretend to. The mod ships all 47 models in `assets/models/` with an
index, reads them at start and logs one summary line. Drawing is still missing;
the sections below record the gap and what is left.

## What works

A mod can ship extra files. `larphook-cli mods pack` zips every file in the
package folder (`pack_folder` in `crates/larphook-cli/src/main.rs`). The
installer extracts every entry, with limits of 4096 files, 256 MiB in total and
64 MiB per file (`ArchiveLimits` in `crates/larphook-packages/src/archive.rs`).
`docs/MOD_AUTHOR_GUIDE.md` already shows an `assets/` folder in the package
layout.

Proof: a package with `assets/muzzle.suppressor.glb` (33,124 bytes) packs and
installs, and the file lands at
`packages/larp.bolt-on/assets/muzzle.suppressor.glb` with the same size.

## What is missing

1. **Lua could not read a package file.** Fixed in the loader `main`
   (`c1c8fae`); the text below is the state before that change. The sandbox removes `io`, `package`,
   `debug`, `dofile`, `loadfile` and `require` (`Script::sandbox` in
   `crates/larphook-lua/src/lib.rs`). The `Larp` table has `System`, `Log`,
   `Events`, `Timer`, `Storage`, `Config`, `Diagnostics` and `OnUnload`
   (`Script::install_api`, same file). None of them opens a file.
   `Larp.Storage` writes to `mods/LarpHook/data/<id>/`, not to the package.
2. **No model or mesh API.** `docs/API_REFERENCE.md` lists `Larp.UI`,
   `Larp.World`, `Larp.Entity` and the rest as not implemented. There is no
   `Larp.Model`, `Larp.Mesh` or `Larp.Assets`.
3. **No render hook.** `ui.overlay` is a game capability
   (`crates/larphook-core/src/capabilities.rs`) and stays off, because the game
   build is not in `compatibility.toml`. Nothing in the loader can draw.

So the mod can ship the `.glb`, but no Lua call can open it, and nothing can
draw it.

## Smallest change that unblocks reading

Add one read-only table, `Larp.Assets`, with `read(name)` and `size(name)`.

1. `crates/larphook-packages/src/manifest.rs`: add `assets: bool` to
   `Permissions` (default `false`), so a mod asks for it in `mod.toml`.
2. `crates/larphook-lua/src/lib.rs`: pass the package root into `Script::new`
   and `Script::install_api`, then add the `Assets` table. Use `safe_join` from
   `crates/larphook-core/src/paths.rs` to resolve the name under the package
   root, refuse anything outside it, and cap the read at the existing 64 MiB
   file limit.
3. `crates/larphook-runtime/src/lib.rs`: `ScriptHost::load` already has the
   package `root` (the call at line 837), so pass it through.
4. `crates/larphook-core/src/capabilities.rs`: add `names::ASSETS = "assets"`
   to `FRAMEWORK_CAPABILITIES`, so `Larp.System.hasCapability("assets")` is
   true.
5. `docs/API_REFERENCE.md` and `docs/MOD_AUTHOR_GUIDE.md`: document the table
   and the permission.

With that, `main.lua` can do:

```lua
local bytes = Larp.Assets.read("assets/muzzle.suppressor.glb")
Larp.Log.info("model bytes " .. #bytes)
```

and log the size and the glTF magic. That proves the file is reachable. It does
not draw anything.

## What still blocks showing the part in game

- No render hook: the loader has no verified way to add a mesh to the scene.
  `ui.overlay` and `world.entities` stay off until a build is verified in
  `compatibility.toml`.
- No weapon read/write path, so the mod cannot attach a part to a gun.
- The game files are packed and encrypted, so the real gun meshes are not
  available to match a part to.

The next honest step is the `Larp.Assets` table above. Drawing needs a render
hook, which is a separate, larger change.
