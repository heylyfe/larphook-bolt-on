# Bolt-On part model catalog and fit review
Checked on 15 December 2026 without the game running. No LarpCity game
file was read or changed.

## Offline model assets

All 53 add-on parts have one model in `assets/models/<part id>.glb`: 47
third-party Sketchfab derivatives and 6 paint code shapes. Each third-party
GLB is centred on its attachment origin, oriented to its slot axis and scaled
to a realistic size for the slot; multi-variant source packs keep exactly one
chosen variant. These GLBs are used by the offline 3D viewer, the icon sheet
and `docs/MODEL-AUDIT.md`. They are **not** spawned or drawn in game: the
runtime, editor preview and self-check use the game model keys and fitted game
model boxes described below. See `docs/MODEL-AUDIT.md` for the per-part table,
chosen variants and audit totals.

## Where the model names come from

- The 76 attachment and ammo names in `native/bolt-on-mod/src/model_key.rs`.

- The 45 gun root model names in the repo sound table (`native/bolt-on-mod/src/sound.rs`) and docs.

- The BBC-mods source tree (`/tmp/bbc-mods` from the earlier review) exposes no
  named attachment model list; it only carries `LookupModelByKey` and RVA hooks.
  No extra model names came from it.

- Test-only names such as `w_test_barrel_01` are not real game models and are excluded.

## Catalog groups
The catalog is in `model_key::MODEL_CATALOG`. Counts:

| Group | Names |
| --- | ---: |
| barrel | 0 |
| muzzle device | 17 |
| optic | 17 |
| grip | 5 |
| magazine | 6 |
| stock | 0 |
| ammo | 6 |
| charm-sized prop | 4 |
| skin/rail | 15 |
| light/laser | 6 |
| weapon | 45 |
| **total** | **121** |
There are no true barrel, stock, sling, charm, bipod, laser or full-body paint
models in the collected set. The mapping below says so and uses the least wrong
model for each such slot instead of pretending it is a match.

## Fit scale limits

Every fitted part uses the same code in the runtime, editor preview and self-check:
`shape::fit_part_model_checked` for a single model and `shape::fit_part_recipe_checked`
for a recipe. A recipe first combines each model's bounds after its local offset,
rotation and scale, then clamps the whole recipe's raw uniform scale to these
per-slot limits and places the mounting face so it stays flush:

| Slot | Min scale | Max scale |
| --- | ---: | ---: |
| muzzle | 0.25 | 2.50 |
| barrel | 0.25 | 3.00 |
| optic | 0.25 | 2.50 |
| underbarrel | 0.25 | 2.50 |
| magazine | 0.25 | 2.50 |
| stock | 0.25 | 3.00 |
| ammo | 0.30 | 3.00 |
| charm | 0.30 | 4.00 |
| paint | 0.25 | 3.00 |
| other | 0.25 | 2.50 |

Self-check reports one line per recipe model with its name, key, local offset,
final world position and PASS or FAIL, then a summary that counts both parts
and recipe models. The `attach: spawned` log line also gives the final clamped
scale.

## Tuning a fit offline

The offline viewer doubles as a fitting editor. Open
`tools/parts-viewer/out/index.html` by double-clicking it. No server, install or
network is needed. Press the **Fit editor** tab, pick a part and a gun family,
then drag the offset, rotation and scale controls for each model in its recipe.
The preview draws the gun proxy and the part together on one scale in side, top
and front views, and the values update while you drag.

- The scale controls use the same per-slot limits as the mod, read from
  `native/bolt-on-mod/src/fit_limits.rs`. A rotation is always normalised and a
  recipe is capped at 6 models, so the editor does not write a value the loader
  rejects.
- A warning appears when two recipe model boxes overlap, when the part stays
  more than 30 mm from the gun proxy boxes, or when the mod will clamp the
  fitted scale to the slot limit.
- **Import config-attachment-models.toml** loads a file back into the editor.
  **Download config-attachment-models.toml** writes the edited table with the
  same keys and order. If the tuned part is not selected in `config.toml`, the
  export also downloads a ready `config.toml` with that part selected.
- Put the downloaded `config-attachment-models.toml` (and `config.toml` if you
  downloaded it) in `<Larp>\mods\BoltOn\`, then restart the game. In game,
  pressing F3 with keybinds on reads the files again without a restart.

### Auto-fit

The **Auto-fit** button works out the offset, rotation and scale for each model
in the chosen recipe. It uses the real model box from the in-game dump when one
exists, and a proxy box only when none exists. Each model is turned the way its
slot asks for: muzzle on the barrel end, barrel along the bore, optic on the top
rail centred in width, underbarrel under the front, magazine under the receiver,
stock at the rear, and charm hanging near the sling point. The models are
placed in a flush chain from the slot fit point with no gap and no overlap, and
every value is kept inside the shared slot clamps.

Auto-fit shows a preview in the side, top and front views with the same overlap
and distance warnings before it changes anything. **Keep it** fills the sliders
so you can still adjust by hand; **Discard** leaves the recipe unchanged. The
readout says plainly when a model uses a proxy box, because that fit is a guess
until the dump covers it.

**Auto-fit all parts** runs the same rule for all 53 parts on the chosen gun
preview family and shows a table with the part, slot, real or proxy box, any
clamp hit and any warning. **Download tuned config-attachment-models.toml**
writes the whole table with every tuned recipe.

To use real model boxes:

```powershell
node tools\import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
```

This fills `tools/parts-viewer/model-catalog.json` with the real boxes found in
the dump and rebuilds `tools/parts-viewer/out/index.html`. Open that page, press
**Fit editor**, choose the gun preview family, then use **Auto-fit** or
**Auto-fit all parts**.

## How a recipe row works

`config-attachment-models.toml` holds one row per part id. A single string is a
one-row recipe with zero offset, identity rotation, scale 1 and white tint, so
all old single-model rows keep working. A recipe is an inline or multiline
array of `{ model = "...", offset = [x, y, z], rotation = [x, y, z, w], scale = 1.0, tint = [r, g, b, a] }` entries:

- Offset is in metres in the model's raw local units, relative to the part mount point. Recipe space is **X forward, Y up, Z width**. The whole recipe is fitted together and the mount face stays flush.
- Rotation is a quaternion `[x, y, z, w]`, normalised when parsed.
- Scale is a positive multiplier applied before the whole recipe is fitted; the final per-model scale is the fitted uniform recipe scale times this value.
- Tint is `[r, g, b, a]` from 0 to 1 or `#RRGGBB`. The recipe stores it and the editor preview draws it; the game has no verified tint call yet, so runtime per-model tint is a safe no-op hook for now.
- One part can list at most **6** models (`model_key::MAX_RECIPE_MODELS`); a larger row is rejected to the safe code-shape fallback, and the runtime has a second cap check before spawning.
- Every spawned model is tracked under its part and freed together on part swap, unequip, spawn stop, self-check cleanup and mod shutdown. A failed spawn frees any earlier model in the same recipe.

## Composite recipes and what they try to look like

20 of the 53 non-stock parts are composite recipes; the other 33 stay single-model rows. All 94 recipe models come from the 76-name catalog.

| Part | Models | What the recipe tries to look like |
| --- | ---: | --- |
| `barrel.long` | 3 | Long tube + muzzle collar + top rail; aims for a long rifle barrel with a front collar and top rail instead of a bare suppressor. |
| `barrel.short` | 3 | Short tube + muzzle collar + small rail plate; aims for a compact carbine barrel with a collar and top rail. |
| `barrel.heavy` | 3 | Thick tube + muzzle collar + wider rail piece; aims for a heavy profile barrel. |
| `barrel.light` | 3 | Slim tube + small muzzle collar + tiny rail plate; aims for a light tapered barrel. |
| `barrel.match` | 3 | Long thin tube + flash-hider collar + long top rail; aims for a match barrel with a clean top rail. |
| `stock.heavy` | 4 | Long comb + butt plate + angled arm + cheek/guard rail; aims for a heavy solid stock. |
| `stock.light` | 3 | Slim body + butt plate + horizontal arm; aims for a light open stock. |
| `stock.folding` | 3 | Hinge body + butt plate + folded hinge tube; aims for a compact folding stock. |
| `stock.riser` | 3 | Raised cheek comb + butt plate + rail spine; aims for an adjustable riser stock. |
| `stock.skeleton` | 4 | Open rail frame top and bottom + butt plate + front brace; aims for a skeleton stock with open gaps. |
| `underbarrel.bipod` | 2 | Two mirrored vertical posts tilted outward at the mount; aims for two bipod legs. |
| `underbarrel.laser` | 2 | Compact light body + red lens block; aims for an underbarrel laser module with a visible lens. |
| `magazine.drum` | 4 | Wide magazine body + two side stacks + lower step; aims for a wide stepped drum. |
| `magazine.belt` | 3 | Wide magazine body + two fanned lower blocks; aims for a stepped belt box. |
| `charm.brass-olive` | 3 | A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.spent-case` | 3 | A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.paracord` | 3 | A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.dogtag` | 3 | A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.medal` | 3 | A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.shell` | 3 | A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |

## Every shipped part row (one row per recipe model)

The key is the 64-bit MurmurHash3_x64_128 low half of the model name. Paint rows stay single-model rows with no tint change.

| Part | Recipe model | Game model key | Local offset | Local rotation | Scale | Tint | Role / how close it looks |
| --- | --- | --- | --- | --- | ---: | --- | --- |
| `muzzle.suppressor` | `w_at_pi_suppressor_01` | `0x70E99EEAABEE0EC2` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Exact pistol suppressor; good shape. |
| `muzzle.oilcan` | `w_at_pi_suppressor_02` | `0x8C6D4D18F1E21EEA` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Suppressor tube; reads as a fat oil-can muzzle device; close. |
| `muzzle.compensator` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Pistol compensator; close. |
| `muzzle.brake` | `w_at_ar_muzzle_01` | `0x5B7377764C2D77FB` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle muzzle brake; close. |
| `muzzle.flashhider` | `w_at_ar_muzzle_02` | `0x27F7FC5A2DA5BBB5` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle flash hider; close. |
| `muzzle.choke` | `w_at_sg_choke_01` | `0xA3259A0F13F1EE23` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Shotgun choke; exact. |
| `barrel.long` | `w_at_sr_suppressor_02` | `0x304EA98309C88C16` | `[0.12, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[0.34, 0.36, 0.38, 1.0]` | long tube. Long tube + muzzle collar + top rail; aims for a long rifle barrel with a front collar and top rail instead of a bare suppressor. |
| `barrel.long` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.45` | `[0.24, 0.25, 0.26, 1.0]` | muzzle collar. Long tube + muzzle collar + top rail; aims for a long rifle barrel with a front collar and top rail instead of a bare suppressor. |
| `barrel.long` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.10, 0.022, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.55` | `[0.28, 0.29, 0.30, 1.0]` | top rail. Long tube + muzzle collar + top rail; aims for a long rifle barrel with a front collar and top rail instead of a bare suppressor. |
| `barrel.short` | `w_at_pi_suppressor_01` | `0x70E99EEAABEE0EC2` | `[0.065, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.85` | `[0.34, 0.36, 0.38, 1.0]` | short tube. Short tube + muzzle collar + small rail plate; aims for a compact carbine barrel with a collar and top rail. |
| `barrel.short` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.35` | `[0.24, 0.25, 0.26, 1.0]` | muzzle collar. Short tube + muzzle collar + small rail plate; aims for a compact carbine barrel with a collar and top rail. |
| `barrel.short` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.04, 0.018, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.40` | `[0.28, 0.29, 0.30, 1.0]` | top rail plate. Short tube + muzzle collar + small rail plate; aims for a compact carbine barrel with a collar and top rail. |
| `barrel.heavy` | `w_at_sg_suppressor_01` | `0x85FCDA235B7BAEFC` | `[0.13, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.05` | `[0.34, 0.36, 0.38, 1.0]` | heavy tube. Thick tube + muzzle collar + wider rail piece; aims for a heavy profile barrel. |
| `barrel.heavy` | `w_at_ar_muzzle_01` | `0x5B7377764C2D77FB` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.55` | `[0.24, 0.25, 0.26, 1.0]` | heavy muzzle collar. Thick tube + muzzle collar + wider rail piece; aims for a heavy profile barrel. |
| `barrel.heavy` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.10, 0.024, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.65` | `[0.28, 0.29, 0.30, 1.0]` | wide top rail. Thick tube + muzzle collar + wider rail piece; aims for a heavy profile barrel. |
| `barrel.light` | `w_at_pi_suppressor_02` | `0x8C6D4D18F1E21EEA` | `[0.07, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.80` | `[0.34, 0.36, 0.38, 1.0]` | slim tube. Slim tube + small muzzle collar + tiny rail plate; aims for a light tapered barrel. |
| `barrel.light` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.30` | `[0.24, 0.25, 0.26, 1.0]` | small muzzle collar. Slim tube + small muzzle collar + tiny rail plate; aims for a light tapered barrel. |
| `barrel.light` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.04, 0.015, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.35` | `[0.28, 0.29, 0.30, 1.0]` | small rail plate. Slim tube + small muzzle collar + tiny rail plate; aims for a light tapered barrel. |
| `barrel.match` | `w_at_sr_suppressor_01` | `0x50A8424114BF496B` | `[0.16, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.05` | `[0.34, 0.36, 0.38, 1.0]` | match tube. Long thin tube + flash-hider collar + long top rail; aims for a match barrel with a clean top rail. |
| `barrel.match` | `w_at_ar_muzzle_02` | `0x27F7FC5A2DA5BBB5` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.50` | `[0.24, 0.25, 0.26, 1.0]` | muzzle collar. Long thin tube + flash-hider collar + long top rail; aims for a match barrel with a clean top rail. |
| `barrel.match` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.12, 0.022, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.65` | `[0.28, 0.29, 0.30, 1.0]` | long top rail. Long thin tube + flash-hider collar + long top rail; aims for a match barrel with a clean top rail. |
| `optic.reddot` | `w_at_optic_dot_01` | `0xB4AD11C631C9725E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Red dot sight; good. |
| `optic.holo` | `w_at_optic_holo_01` | `0xF77ACA85F18EE28B` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Holographic sight; good. |
| `optic.prism2x` | `w_at_optic_scope_01` | `0xD7B05D6162DE60B4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Scope tube; reads as a compact prism scope; close. |
| `optic.scope4x` | `w_at_optic_scope_01` | `0xD7B05D6162DE60B4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Scope tube; close. |
| `optic.scope8x` | `w_at_optic_scope_02` | `0xF09E8181C4147D97` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Larger scope tube; close. |
| `optic.thermal` | `w_at_optic_scope_03` | `0x834EF337349FB474` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Scope housing; no thermal lens detail; close enough. |
| `optic.nightvision` | `w_at_optic_scope_04` | `0x753F5191CB07EBD3` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Scope housing; no night-vision tube detail; close enough. |
| `optic.canted` | `w_at_optic_dot_02` | `0x2D48AF9353473C8E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Small red dot; reads as a canted sight; close. |
| `optic.micro` | `w_at_optic_dot_03` | `0x6810B273DC2A7CB0` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Small red dot; close. |
| `underbarrel.angled` | `w_at_angledgrip_01` | `0xA74ECF99A94947BE` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Angled grip; good. |
| `underbarrel.vertical` | `w_at_vertgrip_01` | `0xFD15F6D15481C907` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Vertical grip; good. |
| `underbarrel.bipod` | `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` | `[0.02, -0.045, 0.035]` | `[0.1305262, 0.0, 0.0, 0.9914449]` | `0.55` | `[0.20, 0.21, 0.22, 1.0]` | left leg. Two mirrored vertical posts tilted outward at the mount; aims for two bipod legs. |
| `underbarrel.bipod` | `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` | `[0.02, -0.045, -0.035]` | `[-0.1305262, 0.0, 0.0, 0.9914449]` | `0.55` | `[0.20, 0.21, 0.22, 1.0]` | right leg (mirrored). Two mirrored vertical posts tilted outward at the mount; aims for two bipod legs. |
| `underbarrel.laser` | `w_at_pi_flashlight_01` | `0x6D6970233A9F59B6` | `[0.02, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.80` | `[0.22, 0.23, 0.25, 1.0]` | body. Compact light body + red lens block; aims for an underbarrel laser module with a visible lens. |
| `underbarrel.laser` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.075, -0.02, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.25` | `[0.75, 0.12, 0.10, 1.0]` | red lens block. Compact light body + red lens block; aims for an underbarrel laser module with a visible lens. |
| `underbarrel.flashlight` | `w_at_flashlight_torch_01` | `0xE4D6B17B0C7070F5` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Flashlight; good. |
| `underbarrel.sling` | `w_at_ar_magpull_01` | `0x695D3BFE97784E32` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No sling; strap-like magazine pull loop; small and loop-shaped, not a full sling. |
| `magazine.extended` | `w_at_ar_mag_01a` | `0x53B519C645D811D7` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Box magazine; close. |
| `magazine.drum` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.90` | `[0.22, 0.23, 0.24, 1.0]` | centre body. Wide magazine body + two side stacks + lower step; aims for a wide stepped drum. |
| `magazine.drum` | `w_at_ar_mag_01b` | `0x6C17BCE2292B16A6` | `[0.0, -0.03, 0.035]` | `[0.0, 0.0, 0.0, 1.0]` | `0.70` | `[0.19, 0.20, 0.21, 1.0]` | left side stack. Wide magazine body + two side stacks + lower step; aims for a wide stepped drum. |
| `magazine.drum` | `w_at_ar_mag_01b` | `0x6C17BCE2292B16A6` | `[0.0, -0.03, -0.035]` | `[0.0, 0.0, 0.0, 1.0]` | `0.70` | `[0.19, 0.20, 0.21, 1.0]` | right side stack. Wide magazine body + two side stacks + lower step; aims for a wide stepped drum. |
| `magazine.drum` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | `[0.0, -0.08, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.60` | `[0.16, 0.17, 0.18, 1.0]` | lower step. Wide magazine body + two side stacks + lower step; aims for a wide stepped drum. |
| `magazine.quickdraw` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Slim box magazine; close. |
| `magazine.taped` | `w_at_ar_mag_01b` | `0x6C17BCE2292B16A6` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Box magazine; close. |
| `magazine.belt` | `w_at_ar_mag_02b` | `0x3E13518796C2DF97` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.90` | `[0.22, 0.23, 0.24, 1.0]` | centre body. Wide magazine body + two fanned lower blocks; aims for a stepped belt box. |
| `magazine.belt` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | `[0.0, -0.05, 0.025]` | `[0.0, 0.0, 0.1305262, 0.9914449]` | `0.65` | `[0.19, 0.20, 0.21, 1.0]` | upper fanned block. Wide magazine body + two fanned lower blocks; aims for a stepped belt box. |
| `magazine.belt` | `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` | `[0.0, -0.10, -0.02]` | `[0.0, 0.0, -0.1305262, 0.9914449]` | `0.55` | `[0.16, 0.17, 0.18, 1.0]` | lower fanned block. Wide magazine body + two fanned lower blocks; aims for a stepped belt box. |
| `stock.heavy` | `w_at_sg_shellsaddle_01` | `0x4F6CA2D3BB932971` | `[-0.10, 0.035, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.85` | `[0.25, 0.26, 0.27, 1.0]` | comb/body. Long comb + butt plate + angled arm + cheek/guard rail; aims for a heavy solid stock. |
| `stock.heavy` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[-0.28, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.90` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Long comb + butt plate + angled arm + cheek/guard rail; aims for a heavy solid stock. |
| `stock.heavy` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | `[-0.13, -0.05, 0.0]` | `[0.0, 0.0, -0.1736482, 0.9848078]` | `0.65` | `[0.20, 0.20, 0.21, 1.0]` | lower arm. Long comb + butt plate + angled arm + cheek/guard rail; aims for a heavy solid stock. |
| `stock.heavy` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[-0.285, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.60` | `[0.12, 0.12, 0.13, 1.0]` | butt/cheek rail. Long comb + butt plate + angled arm + cheek/guard rail; aims for a heavy solid stock. |
| `stock.light` | `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` | `[-0.09, 0.045, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.80` | `[0.25, 0.26, 0.27, 1.0]` | slim body. Slim body + butt plate + horizontal arm; aims for a light open stock. |
| `stock.light` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[-0.23, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.70` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Slim body + butt plate + horizontal arm; aims for a light open stock. |
| `stock.light` | `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` | `[-0.13, -0.04, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.55` | `[0.20, 0.20, 0.21, 1.0]` | horizontal arm. Slim body + butt plate + horizontal arm; aims for a light open stock. |
| `stock.folding` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | `[-0.11, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.80` | `[0.25, 0.26, 0.27, 1.0]` | hinge body. Hinge body + butt plate + folded hinge tube; aims for a compact folding stock. |
| `stock.folding` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[-0.24, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.70` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Hinge body + butt plate + folded hinge tube; aims for a compact folding stock. |
| `stock.folding` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[-0.02, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.30` | `[0.18, 0.18, 0.19, 1.0]` | folded hinge tube. Hinge body + butt plate + folded hinge tube; aims for a compact folding stock. |
| `stock.riser` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[-0.10, 0.055, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.90` | `[0.25, 0.26, 0.27, 1.0]` | cheek comb. Raised cheek comb + butt plate + rail spine; aims for an adjustable riser stock. |
| `stock.riser` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[-0.24, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.70` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Raised cheek comb + butt plate + rail spine; aims for an adjustable riser stock. |
| `stock.riser` | `w_at_optic_rail_01` | `0x92D58CEB044949EA` | `[-0.13, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.70` | `[0.20, 0.20, 0.21, 1.0]` | rail spine. Raised cheek comb + butt plate + rail spine; aims for an adjustable riser stock. |
| `stock.skeleton` | `w_at_optic_rail_01` | `0x92D58CEB044949EA` | `[-0.12, 0.045, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.85` | `[0.25, 0.26, 0.27, 1.0]` | upper frame rail. Open rail frame top and bottom + butt plate + front brace; aims for a skeleton stock with open gaps. |
| `stock.skeleton` | `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` | `[-0.12, -0.045, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.75` | `[0.20, 0.20, 0.21, 1.0]` | lower frame rail. Open rail frame top and bottom + butt plate + front brace; aims for a skeleton stock with open gaps. |
| `stock.skeleton` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[-0.27, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.75` | `[0.15, 0.15, 0.16, 1.0]` | butt plate. Open rail frame top and bottom + butt plate + front brace; aims for a skeleton stock with open gaps. |
| `stock.skeleton` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | `[-0.06, 0.0, 0.0]` | `[0.0, 0.0, 0.7071068, 0.7071068]` | `0.25` | `[0.18, 0.18, 0.19, 1.0]` | front brace. Open rail frame top and bottom + butt plate + front brace; aims for a skeleton stock with open gaps. |
| `ammo.ap` | `w_ammo_556mm_01` | `0xE1BF485C64387F8B` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle cartridge; close. |
| `ammo.hollow` | `w_ammo_762mm_01` | `0x9CE1BA39D556F8D4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle cartridge; close. |
| `ammo.tracer` | `w_ammo_556mm_01` | `0xE1BF485C64387F8B` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle cartridge; close. |
| `ammo.rubber` | `w_ammo_12g_01` | `0xAB51288FCABF6BF8` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Shotgun shell; reads as a non-lethal shell; close. |
| `ammo.subsonic` | `w_ammo_762mm_01` | `0x9CE1BA39D556F8D4` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | Rifle cartridge; close. |
| `charm.brass-olive` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.04, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.22` | `[0.72, 0.55, 0.25, 1.0]` | top link. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.brass-olive` | `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` | `[0.0, -0.09, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.18` | `[0.55, 0.42, 0.20, 1.0]` | middle plate. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.brass-olive` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.14, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.16` | `[0.38, 0.42, 0.28, 1.0]` | hanging tag. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.spent-case` | `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` | `[0.0, -0.04, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.20` | `[0.72, 0.55, 0.25, 1.0]` | top link. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.spent-case` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.09, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.16` | `[0.35, 0.32, 0.25, 1.0]` | middle plate. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.spent-case` | `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` | `[0.0, -0.13, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.15` | `[0.42, 0.34, 0.20, 1.0]` | hanging tag. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.paracord` | `w_at_ar_magpull_01` | `0x695D3BFE97784E32` | `[0.0, -0.05, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.30` | `[0.28, 0.32, 0.20, 1.0]` | top link. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.paracord` | `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` | `[0.0, -0.10, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.16` | `[0.32, 0.34, 0.22, 1.0]` | middle plate. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.paracord` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.14, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.14` | `[0.24, 0.26, 0.18, 1.0]` | hanging tag. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.dogtag` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.05, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.25` | `[0.62, 0.64, 0.66, 1.0]` | top link. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.dogtag` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.10, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.18` | `[0.50, 0.52, 0.54, 1.0]` | middle plate. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.dogtag` | `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` | `[0.0, -0.14, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.15` | `[0.38, 0.40, 0.42, 1.0]` | hanging tag. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.medal` | `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` | `[0.0, -0.05, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.22` | `[0.78, 0.64, 0.28, 1.0]` | top link. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.medal` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.10, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.16` | `[0.55, 0.45, 0.20, 1.0]` | middle plate. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.medal` | `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` | `[0.0, -0.14, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.14` | `[0.38, 0.34, 0.22, 1.0]` | hanging tag. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.shell` | `w_ammo_12g_01` | `0xAB51288FCABF6BF8` | `[0.0, -0.06, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.45` | `[0.70, 0.18, 0.14, 1.0]` | top link. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.shell` | `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` | `[0.0, -0.12, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.16` | `[0.62, 0.55, 0.35, 1.0]` | middle plate. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `charm.shell` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | `[0.0, -0.16, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `0.14` | `[0.40, 0.36, 0.24, 1.0]` | hanging tag. A short hanging chain below the mount; aims for a charm that hangs instead of lying flat as one plate. |
| `paint.olive` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.worn` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.ranger` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.desert` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.night` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.rust` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | `[0.0, 0.0, 0.0]` | `[0.0, 0.0, 0.0, 1.0]` | `1.0` | `[1.0, 1.0, 1.0, 1.0]` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
