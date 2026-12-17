# Custom mesh options: showing our GLBs on the gun in game

Research notes, 16 December 2026. Read-only on the game: no game file was
read, changed or moved, and the game was not started. All claims are marked
**[proven]**, **[likely]** or **[unknown]**.

Goal: show our own free Sketchfab GLB part models (`assets/models/*.glb`) on
the held gun in LarpCity while Bolt-On runs as a plugin of BBC-mods. Nate's
rule: the high-detail free models must really look right on the gun in game.

Sources checked:

- `heylyfe/larphook-bolt-on` at `052281b`, docs and `native/bolt-on-mod/src`.
- `fxceless/bbc-mods` public `main`: `loader/`, `src/`, `mods/*`.
- `itimoreo/rhaihook` `main`: `src/overlay.rs`, `src/hook.rs`.
- `letilav0/VISE` `main` (MIT): `docs/vfs-modding-guide.md`,
  `docs/custom-props.md`, `scripts/stream-prop/`, `plugins/vise-vfs/`,
  `docs/live-verification.md`, `docs/launcher-integration.md`.
- `ragetools/openrage`: `docs/guides/GTA_VI_Modding.md`,
  `docs/features/Mesh_Interchange.md`.
- `ClumsyPandal1/ML6` README (PS5 RAGE 9 framework).
- `larpcity/larp` issue #2270; `smokingonthatgeorgebush/larp-model-swap`.

## What is already proven in Bolt-On

- **[proven, from repo source and tests]** Bolt-On spawns one or more
  `CObject`s per fitted part by 64-bit model key, through BBC-mods checked
  calls: `LookupModelByKey` `+0x000B_F810`, `CModelRequest::Request`
  `+0x016F_74F0`, `strModelRequest::Request` `+0x007A_0F90`,
  `CObjDataInit`, `CObjCreateSync`, `CObjAddWorldSync`, `GameWorldAdd`,
  `SetEntityMatrixFast`, `QueueDestroyObject`. Parts follow the gun bone or
  box edge. Tint at runtime is a no-op.
- **[proven, from repo source]** The engine was checked for a path-based mesh
  loader and none was found. Every spawned model is a cooked model resolved
  by a 64-bit key (MurmurHash3_x64_128 low half of the model name). The GLBs
  draw only in the offline viewer, icons and audit (`docs/MODEL-AUDIT.md`).
- **[proven, from repo source]** The fallback is already in use: 54 parts
  are mapped to 76 real stock attachment model names, with 20 composite
  recipes of 2 to 4 models each. It works, but it is stock game shapes, not
  our GLBs.

## What BBC-mods exposes to a plugin

**[proven, from the public source]** `bbc-mods` is a Rust code base with:

- `loader/` (`xinput1_4.dll`): an XInput forwarder. It patches `larp.exe`'s
  `LoadLibraryExW` IAT slot, catches the mapped title image
  (`game_scarlett_master.exe`, build 1.0.2.1), and loads `bbc_mods.dll` and
  `<larp>\mods\*.dll` right before the title entry.
- Plugin entry: `bbc_mod_init(base: usize, tls_index: u32)`.
- SDK seen by plugins (`docs/GUIDE.md#plugin-and-file-paths`): `bbc_sdk_version`,
  `bbc_sdk_log`, `bbc_sdk_register_switch` (pause-menu Mod Settings tab).
- Internal `src/host.rs`: an inline-detour helper `detour`/`detour_rip` and a
  5-byte call-site redirect `call_site`. Bundled mods use them to hook game
  functions at checked RVAs with byte checks. Mods that need to chain ahead
  of another host's detour can do so.

**[proven, from the public source]** BBC-mods has **no** hook on:

- `IDXGISwapChain::Present` / `Present1`, `ResizeBuffers`, DXGI, D3D11 or
  D3D12 device or swap-chain creation;
- the renderer, draw submission, materials or shaders;
- entity draw or the GPU mesh buffers.

The only render-adjacent data its bundled mods read is the camera frame
(`mods/first-person`, `mods/intimacy/src/camera.rs`): `camManager::Update`
`+0x00C6_C630`, the `PropagateFrame` call site, and `camFrame` fields at
`+0x00/+0x10/+0x20` (right/forward/up), `+0x30` (pos), `+0x50` (fov),
`+0x54` (near). No material API is exposed. VI CBBE (in BBC-mods releases)
changes skin by cooked texture hashes and shader parameters, not by adding
or swapping meshes. The chainsaw mod spawns an existing cooked model
(`prop_am_chainsaw_01a`) as a `CObject`.

**[proven, from source]** RhaiHook's overlay (`src/overlay.rs`) is a separate
topmost layered window painted with Direct2D, click-through, over the game's
window. It does not hook the game's swap chain and has no 3D depth.

So a BBC-mods plugin can legally place any inline detour it wants (Bolt-On
already does its own iced-x86 detour placement). It gets no ready render hook
from BBC-mods. BBC-mods does not block drawing; it just gives no support for
it.

**[proven]** VISE, a different loader, does hook DX12 (`Present1` /
`ResizeBuffers1`) for its 2D ImGui menu, and its `vise-vfs.asi` plugin hooks
`strPackfileManager::RegisterStreamingFile` (`RVA 0x0258E220`) and binds
loose RAGE9 stream files through `RawStreamer::sm_Instance`
(`RVA 0x07BC7FC0`).

## Options, ranked by chance of success against effort

| Rank | Option | Chance it shows our GLB | Effort | Main risk | Verdict |
| ---: | --- | --- | --- | --- | --- |
| 1 | Stream-file override of the stock attachment model: build a cooked `.zdr` from our mesh on a stock donor and replace the stock model by name with VISE-style `mods/stream/<model>.zdr`, so Bolt-On's existing spawn path shows it | High **[likely]** | Medium | Loader clash: VISE and BBC-mods both need `bin\xinput1_4.dll` **[proven]**; donor textures/colour limits | Try first |
| 2 | Same stream override, but geometry built by OpenRAGE `mesh import` from our GLB into a donor drawable, then converted for the stream hook | Medium-high **[likely]** | Medium-high | OpenRAGE writes a loose `.#dr`, VISE wants `.zdr`; the hand-off is unproven **[unknown]** | Try after 1 if 1 works |
| 3 | Own overlay renderer: hook `Present`, read camera frame and gun matrix, draw our mesh with our own D3D12 code | Draws: Medium. Looks right: Low | High | No game depth buffer, so no real occlusion; lighting and material mismatch; duplicate Present hooks; DX12 frame-ring work | Backup only |
| 4 | Runtime 64-bit model entry added from a file by our plugin | Medium **[likely]** | High | This is what option 1 does at startup, with a working implementation already public | Do not build separately |
| 5 | In-memory mesh override: find the loaded model's vertex/index buffers or model info and swap to a GLB mesh | Low on Windows **[unknown]** | Very high | GPU hang (seen on PS5 with multi-meshlet meshes), driver crash, per-build offsets | Do not try now |
| 6 | Keep building parts from stock game models (current recipe fallback) | Proven, but not our GLBs | Zero | None; shape is only a look-alike | Keep as fallback |

### 1. Stream-file override of a stock attachment model

How it would work:

- Bolt-On already spawns stock attachment model keys such as
  `w_at_pi_suppressor_01` (`0x70E99EEAABEE0EC2`). If the game streams our
  mesh under that same model name, every fitted part that uses that model
  shows our mesh. No new model key and no change to the spawn path.
- VISE's `vise-vfs.asi` does exactly this from a folder, with no `.rpf`
  rewrite and no game file edit. Layer 2 reads `mods/stream/<name>.zdr`: if
  the stem and extension match a stock asset, it swaps the packfile handle
  to `RawStreamer`; if not, it registers a new add-on. **[proven, from VISE
  source and docs]**
- VISE's `scripts/stream-prop/stream_prop.py --replace` builds
  `mods/stream/<donor model>.zdr` from a Wavefront OBJ using a donor drawable
  that the user extracts from their own game with OpenRAGE. The donor keeps
  its shaders and textures; the mesh, bounds and LOD distances come from the
  OBJ. **[proven, from VISE source and PR #266]** The `--replace` path was
  seen in the game on 1.0.2.1 by the PR author; the new-name `.ztyp` add-on
  path was only covered by unit tests. **[proven, from PR #266]**
- VISE's live verification lists LarpCity as verified for the `xinput1_4`
  attach, scripts and the early runtime VFS and stream overrides on 1.0.2.1.
  **[proven, from `docs/live-verification.md`; not re-run by us]**

What is needed:

1. Nate runs OpenRAGE on his own LarpCity install to extract one donor
   drawable per stock attachment model we want to replace (for example
   `w_at_pi_suppressor_01.#dr`), plus its archetype file. No game file is
   shipped or changed.
2. Convert each part GLB to OBJ (metres, +Z up, +Y front) and run
   `stream_prop.py --replace` with that donor. Colours are either matte
   palette swatches on the donor's body shader, one-spot samples of the
   donor's textures, or the OBJ's own UVs on a donor shader. Materials on
   different shaders become different geometries, up to the donor's geometry
   count.
3. Get the `.zdr` files into `mods/stream/` of the game folder.

What could go wrong:

- **Loader clash (the real blocker).** VISE attaches through
  `bin\xinput1_4.dll`. BBC-mods attaches through the same
  `bin\xinput1_4.dll`. VISE's own docs say two frameworks cannot own that
  file at once and that installing VISE backs up the existing one, which
  would silently stop BBC-mods and with it Bolt-On. **[proven, from VISE
  docs and bbc-mods loader source]** So VISE cannot simply be installed
  beside BBC-mods. Two ways round it:
  - **Port the stream hook into our side.** `vise-vfs` is MIT, C++, about
    5.6k lines across `plugins/vise-vfs/src/`. For stock replacement only two
    hooks are needed: `RegisterStreamingFile` at `+0x0258_E220` and the
    `RawStreamer` bind at `+0x07BC_7FC0`, plus the index and startup timing.
    Bolt-On already has a checked iced-x86 detour planner, and BBC-mods
    plugins can place inline detours. The RVAs are for build 1.0.2.1, the
    same build BBC-mods and Bolt-On already target. Effort: a few days, not
    a rewrite. **[likely]**
  - Run VISE as the only `xinput1_4.dll` and load Bolt-On another way. This
    means a new entry path for Bolt-On (VISE plugin or Luau bridge), which
    is more work than the port. **[likely]**
- **Look of the models.** The Sketchfab GLBs carry their own PBR textures;
  `stream_prop.py` does not carry them. Expect exact geometry with flat
  matte palette colours or donor textures (glass, plastic, metal spots).
  Good enough for "our models on the gun"; not a full PBR match. Replacing
  the donor's `.ztd` with our texture is an extra step and is **[unknown]**
  with `stream_prop.py`.
- **Size and bounds.** The donor's archetype bounds and LOD distances are
  copied. Keep each part near the donor's size.
- **One donor, every user.** Replacing `w_at_pi_suppressor_01.zdr` changes
  every object with that stock model, in every gun, not only Bolt-On parts.
  That is fine for a modded install, but say so in the readme.
- **Startup and hot swap.** A stream folder used to cause a long black
  screen at startup; VISE fixed that with a readable-region cache in 0.5.2+.
  Swapping an asset that is already loaded is skipped on hot rescan, so
  restart the game. **[proven, from VISE PR #271 and docs]**
- **Signature and checksums.** No `.rpf` is rewritten and no game file is
  edited, so the archive-signature problem in OpenRAGE's guide does not
  apply. **[likely]**

### 2. OpenRAGE geometry import into a donor drawable

- **[proven, from OpenRAGE docs]** `openrage-cli mesh import` reads a
  `.gltf`/`.glb`/`.fbx` and replaces geometry in an existing drawable. The
  donor's channel set, materials, textures, skeleton and box stay. Vertex and
  index buffers come from our mesh. More than 65,535 vertices is cut; the
  geometry count must match the donor's.
- **[proven, from OpenRAGE docs]** It does not author a drawable from
  scratch, and it never writes into the archive it read.
- **[unknown]** Whether OpenRAGE's saved loose `.#dr` is byte-compatible
  with what `vise-vfs` expects for `mods/stream/<name>.zdr`, or whether it
  needs a conversion step. The VISE `zdr.py` reader says its layout follows
  OpenRAGE's `drawable6.rs` and reads files "as OpenRAGE extracts them",
  which is a good sign but not a proof.
- This path could keep more materials and UV detail than option 1, so try it
  only after option 1 has shown that the stream hook works.

### 3. Own overlay renderer

How it would work:

- Our plugin places its own inline detour on `IDXGISwapChain3::Present` or
  `Present1` (DXGI vtable, not a game function) and draws our GLB mesh with
  our own D3D12 pipeline, or with a small 3D pass beside an ImGui overlay.
- Camera: Bolt-On could read the camera frame from the verified `camFrame`
  offsets above (`camManager::Update` / `PropagateFrame`), or compute a view
  matrix from it. Gun world matrix: Bolt-On already reads the gun entity
  matrix and the `attach:<slot>` bone.
- VISE already shows that a DX12 `Present1` hook works in this game on
  LarpCity 1.0.2.1 for 2D UI. **[proven, from VISE docs]**

Why it ranks low:

- **No depth from the game.** The game renders 3D into its own depth buffer.
  A separate overlay pass has no access to that buffer unless we also hook
  the renderer or copy the depth resource. Without depth, a part draws over
  the gun and over walls. Reading depth is the hard part and is **[unknown]**.
- **Lighting and materials** come from our own shader, so parts will not
  match the scene sun, shadows, fog or the gun's finish.
- **Frame timing.** We must match the game's back-buffer format, resize and
  tearing settings, and not fight VISE, ReShade, DLSS or frame generation if
  the user has them. VISE's own docs warn about competing `Present` hooks.
- **Per-frame work** in the game's render thread is risky for crashes.
- Effort is high: own D3D12 device objects, pipeline, mesh upload, camera
  and depth work, plus a new hook family in our plugin. Even if it draws, it
  is unlikely to pass Nate's "looks right" bar.

This is the backup if the stream path cannot be hooked inside BBC-mods.

### 4. Runtime 64-bit model entry added from a file

- There is no proven "load this GLB as a new 64-bit model key at runtime"
  call in this engine. Earlier Bolt-On work found no path-based loader.
  **[proven, from repo source]**
- What exists is what option 1 uses: files are placed under a stream folder
  and the game's own streaming module registers or swaps them before load.
  That is effectively "cooked entry from a file" and needs no new engine
  call. Building a separate loader is not worth it.

### 5. In-memory mesh override

- **[proven, from ML6 README]** On PS5 RAGE 9, a mod allocates GPU buffers
  and bindless vertex descriptors and swaps a stock drawable's buffers.
  One-meshlet custom meshes and verbatim stock clones ran crash-free; a
  multi-meshlet custom mesh caused a GPU hang, and held hero weapons use a
  separate drawable path that is still not mapped.
- **[unknown]** The Windows build's addresses, GPU allocator and descriptor
  path are not published in a usable form for this. Our 47 GLBs are
  multi-mesh and high-detail, which is exactly the failing case.
- Risk: GPU hang or hard crash, per-build offsets, high effort. Not
  recommended now.

### 6. Current fallback: recipes of stock game models

- Already shipped and tested. 54 parts, 91 recipe models from 76 stock
  attachment model names. No custom mesh. Keep it as the always-working
  fallback for any part whose custom mesh fails or is not built yet.

### Related work that does not do custom meshes

- `bbc-wardrobe` (`model_swap.rs`) and `larp-model-swap` swap a model-table
  or archetype entry in memory from one stock cooked model to another. No
  custom geometry. **[proven, from their README/source]**
- `larpcity/larp` issue #2270: the LARP compatibility layer has no RPF9
  asset overlay and no model replacement pipeline. A maintainer says the
  repo cannot carry or distribute game assets. **[proven]**
- OpenRAGE `mods/` loader and RPF patching edit archives on disk and need a
  loader switch for rebuilt archives; that conflicts with "never edit game
  files" and the streaming folder needs none of it. **[proven, from OpenRAGE
  docs]**

## Cheap test that proves or kills option 1 fast

Do this on a **throwaway copy** of the LarpCity folder, not the main install,
and without BBC-mods for the first run:

1. Extract one donor attachment drawable from the test copy with OpenRAGE,
   for example `w_at_pi_suppressor_01.#dr` and its archetype file.
2. Make one simple OBJ (or convert `muzzle.compensator.glb` to OBJ).
3. Run `py -I scripts/stream-prop/stream_prop.py --obj test.obj --name
   test --replace --donor-dr donor/w_at_pi_suppressor_01.#dr --donor-typ
   donor/<archetype>.#typ --out <test Larp>\bin\mods\stream`.
4. Install VISE on the test copy. Start it. Fit the stock suppressor on a
   gun (or use the VISE menu to spawn the part) and look at it. Check
   `vise.log` for `[stream:...] w_at_pi_suppressor_01.zdr`.
5. Pass: the suppressor shows our mesh with donor colours. Fail: flat grey,
   stock shape, or a stream error in `vise.log`.

If it passes, the only open problem is the loader clash. Then do the second
test: port the two stream hooks into a small BBC-mods plugin (or Bolt-On
itself) on the same test copy with BBC-mods installed, and look for the same
`[stream:...]` line and the same mesh. If that passes too, build all parts.

## Recommendation

Try option 1 first: stream-file override of the stock attachment model that
Bolt-On already spawns, with the mesh built on a stock donor. It is the only
option that keeps the game's own render path, so depth, lighting and the gun
follow all work for free. The one blocker to plan for is the `xinput1_4.dll`
clash between VISE and BBC-mods: the stream hooks must be ported into our
BBC-mods side (VISE is MIT, two hooks for stock replacement), or VISE must
replace BBC-mods as the loader. Do not start an overlay renderer or an
in-memory mesh patch until the stream test has been tried.

## Credits and licences

- Bolt-On, BBC-mods: GPL-3.0-or-later.
- VISE: MIT (letilav0). OpenRAGE: open source (ragetools).
- RhaiHook: GPL-3.0-or-later (itimoreo).
- ML6: GPL-3.0 (ClumsyPandal1).
- No game file, asset or repacked archive is included in this plan.
- Part models stay the free Sketchfab models already credited in
  `docs/ASSET-CREDITS.md`; keep all credits and licences.
