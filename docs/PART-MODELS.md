# Bolt-On part model catalog and fit review
Checked on 16 December 2026 without the game running. No LarpCity game
file was read or changed.

## Offline model assets

All 54 add-on parts have one model in `assets/models/<part id>.glb`: 48 third-party Sketchfab derivatives and 6 paint code shapes. Each third-party GLB is centred on its attachment origin, oriented to its slot axis and scaled to a realistic size for the slot; multi-variant source packs keep exactly one chosen variant. These GLBs are used by the offline 3D viewer, the icon sheet and `docs/MODEL-AUDIT.md`. They are **not** spawned or drawn in game: the runtime, editor preview and self-check use the game model keys and fitted game model boxes described below. See `docs/MODEL-AUDIT.md` for the per-part table, chosen variants, collision report and audit totals.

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
There are no true barrel, stock, sling, charm, bipod, laser or full-body paint models in the collected set. The mapping below says so and uses composites or the least wrong single model for each such slot instead of pretending it is a match. Of the 121 names, only the 76 spawnable attachment/ammo names can appear in `config-attachment-models.toml`; the 45 weapon root names are whole guns.

## Fit scale limits

Every fitted part uses the same code in the runtime, editor preview and self-check: `shape::fit_part_model_checked` for a single model and `shape::fit_part_recipe_checked` for a recipe. A recipe first combines each model's bounds after its local offset, rotation and scale, then clamps the whole recipe's raw uniform scale to these per-slot limits and places the mounting face so it stays flush:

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

Self-check reports one line per recipe model with its name, key, local offset, final world position and PASS or FAIL, then a summary that counts both parts and recipe models. The `attach: spawned` log line also gives the final clamped scale.

## Tuning a fit offline

The offline viewer doubles as a fitting editor. Open `tools/parts-viewer/out/index.html` by double-clicking it. No server, install or network is needed. Press the **Fit editor** tab, pick a part and a gun family, then drag the offset, rotation and scale controls for each model in its recipe. The preview draws the gun proxy and the part together on one scale in side, top and front views, and the values update while you drag.

- The scale controls use the same per-slot limits as the mod, read from `native/bolt-on-mod/src/fit_limits.rs`. A rotation is always normalised and a recipe is capped at 6 models, so the editor does not write a value the loader rejects.
- A warning appears when two recipe model boxes overlap, when the part stays more than 30 mm from the gun proxy boxes, or when the mod will clamp the fitted scale to the slot limit.
- **Import config-attachment-models.toml** loads a file back into the editor. **Download config-attachment-models.toml** writes the edited table with the same keys and order. If the tuned part is not selected in `config.toml`, the export also downloads a ready `config.toml` with that part selected.
- Put the downloaded `config-attachment-models.toml` (and `config.toml` if you downloaded it) in `<Larp>\mods\BoltOn\`, then restart the game. In game, pressing F3 with keybinds on reads the files again without a restart.

### Auto-fit

The **Auto-fit** button works out the offset, rotation and scale for each model in the chosen recipe. It uses the real model box from the in-game dump when one exists, and a proxy box only when none exists. Each model is turned the way its slot asks for: muzzle on the barrel end, barrel along the bore, optic on the top rail centred in width, underbarrel under the front, magazine under the receiver, stock at the rear, and charm hanging near the sling point. The models are placed in a flush chain from the slot fit point with no gap and no overlap, and every value is kept inside the shared slot clamps.

Auto-fit shows a preview in the side, top and front views with the same overlap and distance warnings before it changes anything. **Keep it** fills the sliders so you can still adjust by hand; **Discard** leaves the recipe unchanged. The readout says plainly when a model uses a proxy box, because that fit is a guess until the dump covers it.

**Auto-fit all parts** runs the same rule for all 54 parts on the chosen gun preview family and shows a table with the part, slot, real or proxy box, any clamp hit and any warning. **Download tuned config-attachment-models.toml** writes the whole table with every tuned recipe.

To use real model boxes:

```powershell
node tools\import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
```

This fills `tools/parts-viewer/model-catalog.json` with the real boxes found in the dump and rebuilds `tools/parts-viewer/out/index.html`. Open that page, press **Fit editor**, choose the gun preview family, then use **Auto-fit** or **Auto-fit all parts**.

## How a recipe row works

`config-attachment-models.toml` holds one row per part id. A single string is a one-row recipe with zero offset, identity rotation, scale 1 and white tint, so all old single-model rows keep working. A recipe is an inline or multiline array of `{ model = "...", offset = [x, y, z], rotation = [x, y, z, w], scale = 1.0, tint = [r, g, b, a] }` entries:

- Offset is in metres in the model's raw local units, relative to the part mount point. Recipe space is **X forward, Y up, Z width**. The whole recipe is fitted together and the mount face stays flush.
- Rotation is a quaternion `[x, y, z, w]`, normalised when parsed.
- Scale is a positive multiplier applied before the whole recipe is fitted; the final per-model scale is the fitted uniform recipe scale times this value.
- Tint is `[r, g, b, a]` from 0 to 1 or `#RRGGBB`. The recipe stores it and the editor preview draws it; the game has no verified tint call yet, so runtime per-model tint is a safe no-op hook for now.
- One part can list at most **6** models (`model_key::MAX_RECIPE_MODELS`); a larger row is rejected to the safe code-shape fallback, and the runtime has a second cap check before spawning.
- Every spawned model is tracked under its part and freed together on part swap, unequip, spawn stop, self-check cleanup and mod shutdown. A failed spawn frees any earlier model in the same recipe.

## Per-slot distinctness

All 54 parts use explicit game model keys. 21 parts are composite recipes and 33 are single-model rows; 91 recipe models use 63 distinct game models from the 76 spawnable names. After the collision pass every part in a slot has its own set of game model keys: there are **0 same-slot shared-key groups, 0 identical key+offset groups and 0 identical recipes**. The close cousins listed below still share a construction style or model family, but they spawn different keys or different composites.

### Per-slot summary

| Slot | Parts | Parts with a unique model set | Shared-key groups in slot | Close cousins / how they read |
| --- | ---: | ---: | ---: | --- |
| muzzle | 6 | 6/6 | 0 | All 6 use different muzzle models. Brake/flashhider are the closest pair (both rifle muzzle devices); oilcan/suppressor share a family but are different models. |
| barrel | 5 | 5/5 | 0 | No true barrel model; all 5 are three-piece tube + collar + rail composites. `barrel.long`/`barrel.match` are long-tube close cousins; `barrel.short`/`barrel.light` are compact close cousins; `barrel.heavy` is thicker. |
| optic | 9 | 9/9 | 0 | 9 single optics. `optic.prism2x`/`optic.scope4x` are compact scope-tube cousins; `optic.thermal`/`optic.nightvision` are large scope-body cousins; `optic.canted`/`optic.micro` are small-dot cousins. |
| underbarrel | 6 | 6/6 | 0 | Grips, bipod, laser, flashlight and loop sling have distinct model sets. `underbarrel.bipod` is a mirrored pair of `w_at_vertgrip_02`; `underbarrel.sling` has no true sling model and uses the pull loop only. |
| magazine | 5 | 5/5 | 0 | Six magazine models exist for 5 parts; each part has its own key set. `magazine.drum`/`magazine.belt` are stacked-composite cousins; `magazine.extended`/`magazine.taped` are single box-mag cousins. |
| stock | 5 | 5/5 | 0 | No true stock model; all 5 are composites of grip/rail/mount pieces. `stock.heavy`/`stock.light`/`stock.riser` are solid-stock cousins; `stock.folding`/`stock.skeleton` are open-frame cousins. |
| ammo | 5 | 5/5 | 0 | 5 distinct cartridge/shell models. The rifle rounds `ammo.ap`/`ammo.tracer`/`ammo.subsonic` are close cousins; `ammo.hollow` is a pistol round and `ammo.rubber` a 12g shell. |
| charm | 6 | 6/6 | 0 | No true charm model; 6 two-piece chains use distinct key pairs. `charm.brass-olive`/`charm.medal` are disc cousins; `charm.spent-case`/`charm.shell` are ammo cousins; `charm.paracord`/`charm.dogtag` are bar/plate cousins. |
| paint | 6 | 6/6 | 0 | No full-body finish model; 6 single SkinRail panel models, one per part. All six are close cousins as finish panels; colour comes from the part id, not the model. |

### Per-part distinctness

| Slot | Part | Runtime game model(s) | Shared with another part in slot | Distinct silhouette / close-cousin note |
| --- | --- | --- | --- | --- |
| muzzle | `muzzle.brake` | `w_at_ar_muzzle_01` | none | Rifle muzzle brake; close cousin of flash hider. |
| muzzle | `muzzle.choke` | `w_at_sg_choke_01` | none | Shotgun choke; narrow ring; distinct. |
| muzzle | `muzzle.compensator` | `w_at_pi_muzzle_01` | none | Pistol compensator; close cousin of suppressor in size but not shape. |
| muzzle | `muzzle.flashhider` | `w_at_ar_muzzle_02` | none | Rifle flash hider; close cousin of brake. |
| muzzle | `muzzle.oilcan` | `w_at_pi_suppressor_02` | none | Fat pistol suppressor; reads as an oil-can; close cousin of suppressor (same family, different model). |
| muzzle | `muzzle.suppressor` | `w_at_pi_suppressor_01` | none | Exact pistol suppressor. |
| barrel | `barrel.heavy` | `w_at_sg_suppressor_01` + `w_at_ar_muzzle_03` + `w_at_rail_bottom_01` | none | Thick large-bore tube + heavy rifle collar + wide bottom rail; heaviest barrel. |
| barrel | `barrel.light` | `w_at_suppressor_02` + `w_at_pi_muzzle_03` + `w_at_rail_side_01` | none | Slim compact tube + round pistol cap + short side rail; close cousin of `barrel.short`. |
| barrel | `barrel.long` | `w_at_sr_suppressor_02` + `w_at_sr_muzzle_01` + `w_at_railcover_01` | none | Long suppressor tube + sniper collar (`w_at_sr_muzzle_01`) + flat rail cover; close cousin of `barrel.match`. |
| barrel | `barrel.match` | `w_at_sr_suppressor_01` + `w_at_ar_muzzle_04` + `w_at_optic_rail_01` | none | Long thin sniper tube + long rifle collar + optic rail; close cousin of `barrel.long`. |
| barrel | `barrel.short` | `w_at_suppressor_01` + `w_at_pi_muzzle_02` + `w_at_pi_railplate_01` | none | Compact tube + compact pistol collar + small rail plate; close cousin of `barrel.light`. |
| optic | `optic.canted` | `w_at_optic_dot_02` | none | Small canted dot; close cousin of `optic.micro`. |
| optic | `optic.holo` | `w_at_optic_holo_01` | none | Holographic sight; distinct optic model. |
| optic | `optic.micro` | `w_at_optic_dot_03` | none | Micro dot; close cousin of `optic.canted`. |
| optic | `optic.nightvision` | `w_at_optic_scope_04` | none | Large night-vision scope body; close cousin of `optic.thermal`. |
| optic | `optic.prism2x` | `w_at_optic_scope_01` | none | Compact prism scope body; close cousin of `optic.scope4x`. |
| optic | `optic.reddot` | `w_at_optic_dot_01` | none | Compact reflex dot; distinct optic model. |
| optic | `optic.scope4x` | `w_at_optic_scopeinner_01` | none | Compact inner scope tube; close cousin of `optic.prism2x` (different model). |
| optic | `optic.scope8x` | `w_at_optic_scope_02` | none | Long 8x scope tube; distinct. |
| optic | `optic.thermal` | `w_at_optic_scope_03` | none | Large thermal scope body; close cousin of `optic.nightvision`. |
| underbarrel | `underbarrel.angled` | `w_at_angledgrip_01` | none | Exact angled foregrip. |
| underbarrel | `underbarrel.bipod` | `w_at_vertgrip_02` + `w_at_vertgrip_02` | none | Two mirrored short vertical grips tilted outward; close cousin of vertical grip. |
| underbarrel | `underbarrel.flashlight` | `w_at_flashlight_torch_01` | none | Exact rail flashlight body; distinct from laser (no red lens piece). |
| underbarrel | `underbarrel.laser` | `w_at_pi_flashlight_01` + `w_at_pi_railplate_01` | none | Pistol light body + red lens rail plate; generic lens/plate reuse only. |
| underbarrel | `underbarrel.sling` | `w_at_ar_magpull_01` | none | Single magazine pull loop as sling loop; no true sling model; loop reuse is intentional. |
| underbarrel | `underbarrel.vertical` | `w_at_vertgrip_01` | none | Exact vertical foregrip. |
| magazine | `magazine.belt` | `w_at_ar_mag_02b` + `w_at_ar_mag_03b` + `w_at_ar_mag_03b` | none | Wide box magazine + two fanned slim blocks; own key set; close cousin of `magazine.drum`. |
| magazine | `magazine.drum` | `w_at_ar_mag_02a` + `w_at_ar_mag_02a` + `w_at_ar_mag_02a` + `w_at_ar_mag_02a` | none | Four copies of wide quad-stack magazine stacked side/low; own key set; close cousin of `magazine.belt`. |
| magazine | `magazine.extended` | `w_at_ar_mag_01a` | none | Standard box magazine; distinct model. |
| magazine | `magazine.quickdraw` | `w_at_ar_mag_03a` | none | Slim box magazine; distinct model. |
| magazine | `magazine.taped` | `w_at_ar_mag_01b` | none | Long box magazine; close cousin of `magazine.extended` (different model). |
| stock | `stock.folding` | `w_at_sg_opticmount_01` + `w_at_rail_bottom_01` + `w_at_sg_choke_01_d01` | none | Shotgun optic-mount hinge + bottom-rail butt + choke-tube hinge; compact folding stock; no shared keys. |
| stock | `stock.heavy` | `w_at_sg_shellsaddle_01` + `w_at_pi_railplate_01` + `w_at_angledgrip_02` + `w_at_railcover_01` | none | Shell-saddle comb + rail-plate butt + angled-grip arm + rail cover; close cousin of `stock.light` and `stock.riser` (solid stocks). |
| stock | `stock.light` | `w_at_frontgrip_00` + `w_at_rail_side_01` + `w_at_sg_rail_01` | none | Front-grip body + side-rail butt + shotgun-rail arm; slim open stock; close cousin of `stock.heavy`. |
| stock | `stock.riser` | `w_at_optic_riser_01` + `w_at_rail_side_02` + `w_at_optic_rail_01` | none | Optic-riser cheek comb + side-rail butt + optic rail spine; close cousin of `stock.heavy` (raised comb). |
| stock | `stock.skeleton` | `w_at_optic_riser_02` + `w_at_rail_bottom_02` + `w_at_sg_flashlight_mount_01` + `w_at_flashlight_mount_01` | none | Optic-riser top frame + bottom-rail lower frame + light-mount butt + light-mount brace; open skeleton frame. |
| ammo | `ammo.ap` | `w_ammo_50cal_rifle_01` | none | Heavy .50 rifle cartridge; close cousin of tracer/subsonic (rifle rounds, different models). |
| ammo | `ammo.hollow` | `w_ammo_50cal_pistol_01` | none | Heavy pistol cartridge; distinct; shares model with tiny spent-case charm. |
| ammo | `ammo.rubber` | `w_ammo_12g_01` | none | 12g shell; shares shell model with tiny shell charm; distinct in ammo slot. |
| ammo | `ammo.subsonic` | `w_ammo_762mm_01` | none | 7.62 rifle cartridge; close cousin of ap/tracer; distinct model. |
| ammo | `ammo.tracer` | `w_ammo_556mm_01` | none | 5.56 rifle cartridge; close cousin of ap/subsonic. |
| charm | `charm.brass-olive` | `w_at_sg_follower_01` + `w_at_ar_mag_01a_follower_01` | none | Shotgun-follower link + magazine-follower olive disc; close cousin of `charm.medal` (round discs). |
| charm | `charm.dogtag` | `w_at_rail_bottom_02` + `w_at_rail_bottom_01` | none | Long bottom-rail chain bar + bottom-rail tag plate; flat tag; unique pair. |
| charm | `charm.medal` | `w_at_optic_riser_02` + `w_at_pi_muzzle_03` | none | Optic-riser ribbon bar + round muzzle cap as medal disc; close cousin of `charm.brass-olive`. |
| charm | `charm.paracord` | `w_at_rail_side_01` + `w_at_sg_rail_01` | none | Short side-rail tail + shotgun-rail wrapped bar; abstract cord; no true paracord charm model. |
| charm | `charm.shell` | `w_at_sg_choke_01_d01` + `w_ammo_12g_01` | none | Choke-tube ring + 12g shell; close cousin of `charm.spent-case`; shares 12g with `ammo.rubber`. |
| charm | `charm.spent-case` | `w_at_ar_magpull_01` + `w_ammo_50cal_pistol_01` | none | Pull-loop ring + heavy pistol cartridge as spent case; close cousin of `charm.shell` (ammo charms). |
| paint | `paint.desert` | `w_at_rail_bottom_01` | none | Single bottom-rail panel; close cousin of the other paint panels. |
| paint | `paint.night` | `w_at_rail_bottom_02` | none | Single long bottom-rail panel; close cousin of the other paint panels. |
| paint | `paint.olive` | `w_at_railcover_01` | none | Single flat rail-cover panel; close cousin of the other five paint panels (no full-body finish model). |
| paint | `paint.ranger` | `w_at_rail_side_02` | none | Single long side-rail panel; close cousin of the other paint panels. |
| paint | `paint.rust` | `w_at_sg_rail_01` | none | Single shotgun-rail panel; close cousin of the other paint panels. |
| paint | `paint.worn` | `w_at_rail_side_01` | none | Single short side-rail panel; close cousin of the other paint panels. |

## Composite recipes and what they try to look like

21 of the 54 non-stock parts are composite recipes; the other 33 stay single-model rows. All 91 recipe models come from the 76-name catalog (63 distinct game models).

| Part | Models | What the recipe tries to look like |
| --- | ---: | --- |
| `barrel.long` | 3 | Long sniper-suppressor tube + sniper muzzle collar + flat rail cover; aims for a long rifle barrel with a front collar and top rail. |
| `barrel.short` | 3 | Compact rifle suppressor tube + compact pistol collar + small rail plate; aims for a short carbine barrel. |
| `barrel.heavy` | 3 | Large-bore suppressor tube + heavy rifle collar + wide bottom rail; aims for a thick heavy-profile barrel. |
| `barrel.light` | 3 | Compact suppressor tube + round pistol cap + short side rail; aims for a light slim barrel. |
| `barrel.match` | 3 | Long sniper-suppressor tube + long rifle collar + optic rail; aims for a clean match barrel. |
| `stock.heavy` | 4 | Shell saddle comb + rail-plate butt + angled-grip lower arm + rail cover cheek piece; aims for a heavy solid stock. |
| `stock.light` | 3 | Front-grip body + side-rail butt + shotgun-rail horizontal arm; aims for a light open stock. |
| `stock.folding` | 3 | Shotgun optic-mount hinge body + bottom-rail butt + small choke-tube hinge; aims for a compact folding stock. |
| `stock.riser` | 3 | Raised optic-riser cheek comb + side-rail butt + optic rail spine; aims for an adjustable riser stock. |
| `stock.skeleton` | 4 | Optic-riser upper frame + bottom-rail lower frame + light-mount butt + light-mount front brace; aims for an open skeleton stock. |
| `underbarrel.bipod` | 2 | Two mirrored short vertical grips tilted outward at the mount; aims for two bipod legs. |
| `underbarrel.laser` | 2 | Pistol light body + small red-tinted rail-plate lens; aims for a laser module with a visible lens. |
| `laser.dbla` | 3 | Flashlight body + rail mount + small red-tinted rail-plate lens; dedicated rail laser unit for the laser beam slot. |
| `magazine.drum` | 4 | Wide quad-stack magazine body + two side stacks + lower step, all from `w_at_ar_mag_02a`; aims for a wide stepped drum. |
| `magazine.belt` | 3 | Wide box magazine + two fanned lower slim-magazine blocks; aims for a stepped belt box. |
| `charm.brass-olive` | 2 | Shotgun-follower link + magazine-follower olive disc; aims for a small two-piece brass/olive charm. |
| `charm.spent-case` | 2 | Pull-loop ring + heavy pistol cartridge; aims for a spent-casing charm on a loop. |
| `charm.paracord` | 2 | Short side-rail tail + shotgun-rail wrapped bar; aims for a short wrapped-cord charm. |
| `charm.dogtag` | 2 | Bottom-rail chain bar + bottom-rail plate; aims for a hanging flat dog-tag charm. |
| `charm.medal` | 2 | Optic-riser ribbon bar + round muzzle cap as a disc; aims for a ribboned medal charm. |
| `charm.shell` | 2 | Choke-tube ring + 12g shell; aims for a shell pendant charm. |

## Every shipped part row (one row per recipe model)

The key is the 64-bit MurmurHash3_x64_128 low half of the model name. Paint rows stay single-model rows with no tint change. Every row uses a model name from the 76-name catalog.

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
