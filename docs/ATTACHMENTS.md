# Bolt-On attachment models

Bolt-On does not ship part models. Each fitted part spawns the game's own
attachment model, picked by model name and the part id in `config.toml`. The
model table is one plain file next to `config.toml`:

```text
<Larp>\mods\BoltOn\config-attachment-models.toml
```

Edit one line and press **F3** in game (or restart) to reload it. No rebuild is
needed. `stand_in_model` in `settings.ini` `[keys]` (or fallback `bolt-on-keys.ini`) is only the fallback model key
for unmatched parts; it no longer chooses modeled parts.

## Startup log

At startup the plugin lists every named model key the host exposes, keeps the
names that look like attachments and logs the count and every kept name once:

```text
attachment models: 66 of 76 named game models
model key: w_at_pi_suppressor_01 0x70E99EEAABEE0EC2
model key: w_at_pi_muzzle_01 0x199B965D4F4AFC9F
...
```

The filter keeps names containing `suppressor`, `muzzle`, `brake`, `comp`,
`hider`, `choke`, `scope`, `optic`, `sight`, `grip`, `mag`, `ammo`, `barrel`,
`stock`, `paint`, `skin`, `bipod`, `laser`, `charm`, `sling` or `light`.
The catalog has 76 real GTA VI attachment and ammo names; the 10 rail/follower/
shell-saddle names without one of those words are dropped, while
`w_at_sg_choke_01` and the `w_ammo_*` base models are kept.

The startup log also resolves every non-stock part once and prints
`part model: <slot> <item> -> <model> 0x<key>` or
`part <name>: no game model (code shape <kind>)`, followed by
`attachment coverage: 54 of 54 parts have a game model; 0 use code shape
fallback`.

All 54 parts have explicit rows in `config-attachment-models.toml`: 33
single-model rows and 21 composite recipes, 91 recipe models in total from 63
distinct game models. Every part in a slot uses its own model keys; the
per-slot distinctness table and close-cousin notes are in `docs/PART-MODELS.md`
and the collision report is in `docs/MODEL-AUDIT.md`.

## How matching works

1. A row in `config-attachment-models.toml` wins for that part id.
2. A missing row, or a row set to `"auto"`, uses closest name matching from the
   part's slot and the part id.
3. `"auto"`/missing rows prefer the part name first, then the slot name, then
   the lower model name on a tie. So:
   - `muzzle.suppressor` picks `w_at_pi_suppressor_01`;
   - `muzzle.brake` picks a muzzle model (`w_at_ar_muzzle_01`);
   - `optic.scope4x` picks `w_at_optic_scope_01`;
   - `underbarrel.vertical` picks `w_at_vertgrip_01`;
   - `magazine.extended` picks `w_at_ar_mag_01a`.
4. A row set to `""` means "no game model" and forces the code-shape fallback.
5. A row with a key (`0x...`) or model name is used only if that model is in the
   startup model list. An unknown name or key counts as unmatched.

Each part is scaled from its game model's own bounding box and the gun box
(`m_bbMin`/`m_bbMax` at `CBaseModelInfo +0x30`/`+0x40`). The model face toward
the gun touches the slot bone at local zero on the slot axis and is centred on
the other two axes, so it meets the gun with no gap and no float. The part
rotation follows the slot bone basis, not the world basis.

`<slot>.none`, `<slot>.standard` and `<slot>.irons` are stock choices and spawn
nothing. The 54 non-stock parts are below.

## Missing key behavior

- A part with no matched model logs once:
  `part <name>: no game model` (for example `part charm.paracord: no game model`).
- It then uses the old code-shape fallback and logs which shape was used once:
  `attach: fallback <slot> uses code shape <kind> for <item>` (for example
  `attach: fallback charm uses code shape ring for charm.paracord`).
- The fallback object uses `stand_in_model` from `settings.ini` `[keys]` (or `bolt-on-keys.ini`) when set,
  otherwise the gun's own model key. It is still placed and followed; only the
  visual model is the fallback shape.
- A missing model size logs `part <item>: no model size for <model>; using scale 1.0`
  and keeps unit scale.
- A missing `attach:<slot>` node places a part from the gun bounding-box edge
  and logs `model: no attach node for <slot>=<item>; placed from the <family> bounding box edge`.
- A missing or unreadable `config-attachment-models.toml` is not fatal: every
  part uses name matching. A bad line logs a readable warning and is ignored.

## Part to game model table

The right column is the exact line to change in `config-attachment-models.toml`.
Change only the value after `=`; use a model name from the startup log, a
`0x...` key, `"auto"` for name matching, or `""` for the code-shape fallback.

| Part id | Game model (key) or fallback | Line to edit |
| --- | --- | --- |
| `muzzle.suppressor` | `w_at_pi_suppressor_01` (`0x70E99EEAABEE0EC2`) | `"muzzle.suppressor" = "w_at_pi_suppressor_01"` |
| `muzzle.oilcan` | `w_at_pi_suppressor_02` (`0x8C6D4D18F1E21EEA`) | `"muzzle.oilcan" = "w_at_pi_suppressor_02"` |
| `muzzle.compensator` | `w_at_pi_muzzle_01` (`0x199B965D4F4AFC9F`) | `"muzzle.compensator" = "w_at_pi_muzzle_01"` |
| `muzzle.brake` | `w_at_ar_muzzle_01` (`0x5B7377764C2D77FB`) | `"muzzle.brake" = "w_at_ar_muzzle_01"` |
| `muzzle.flashhider` | `w_at_ar_muzzle_02` (`0x27F7FC5A2DA5BBB5`) | `"muzzle.flashhider" = "w_at_ar_muzzle_02"` |
| `muzzle.choke` | `w_at_sg_choke_01` (`0xA3259A0F13F1EE23`) | `"muzzle.choke" = "w_at_sg_choke_01"` |
| `barrel.long` | `w_at_sr_suppressor_02` (`0x304EA98309C88C16`) + `w_at_sr_muzzle_01` (`0x8046283AB7C785F0`) + `w_at_railcover_01` (`0xD0E5BF5AA7647028`) | `"barrel.long" = [recipe of 3 models]` |
| `barrel.short` | `w_at_suppressor_01` (`0xC24135E1915DE3E9`) + `w_at_pi_muzzle_02` (`0x5A4558BA50A037BB`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`) | `"barrel.short" = [recipe of 3 models]` |
| `barrel.heavy` | `w_at_sg_suppressor_01` (`0x85FCDA235B7BAEFC`) + `w_at_ar_muzzle_03` (`0x14D8E6938BDB2FF4`) + `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`) | `"barrel.heavy" = [recipe of 3 models]` |
| `barrel.light` | `w_at_suppressor_02` (`0x704E832B13D9F9B8`) + `w_at_pi_muzzle_03` (`0x781693403C9B71C6`) + `w_at_rail_side_01` (`0x6BADA6643422BC3F`) | `"barrel.light" = [recipe of 3 models]` |
| `barrel.match` | `w_at_sr_suppressor_01` (`0x50A8424114BF496B`) + `w_at_ar_muzzle_04` (`0x2C4B9924C9726F5B`) + `w_at_optic_rail_01` (`0x92D58CEB044949EA`) | `"barrel.match" = [recipe of 3 models]` |
| `optic.reddot` | `w_at_optic_dot_01` (`0xB4AD11C631C9725E`) | `"optic.reddot" = "w_at_optic_dot_01"` |
| `optic.holo` | `w_at_optic_holo_01` (`0xF77ACA85F18EE28B`) | `"optic.holo" = "w_at_optic_holo_01"` |
| `optic.prism2x` | `w_at_optic_scope_01` (`0xD7B05D6162DE60B4`) | `"optic.prism2x" = "w_at_optic_scope_01"` |
| `optic.scope4x` | `w_at_optic_scopeinner_01` (`0x0637A87ED5714078`) | `"optic.scope4x" = "w_at_optic_scopeinner_01"` |
| `optic.scope8x` | `w_at_optic_scope_02` (`0xF09E8181C4147D97`) | `"optic.scope8x" = "w_at_optic_scope_02"` |
| `optic.thermal` | `w_at_optic_scope_03` (`0x834EF337349FB474`) | `"optic.thermal" = "w_at_optic_scope_03"` |
| `optic.nightvision` | `w_at_optic_scope_04` (`0x753F5191CB07EBD3`) | `"optic.nightvision" = "w_at_optic_scope_04"` |
| `optic.canted` | `w_at_optic_dot_02` (`0x2D48AF9353473C8E`) | `"optic.canted" = "w_at_optic_dot_02"` |
| `optic.micro` | `w_at_optic_dot_03` (`0x6810B273DC2A7CB0`) | `"optic.micro" = "w_at_optic_dot_03"` |
| `underbarrel.angled` | `w_at_angledgrip_01` (`0xA74ECF99A94947BE`) | `"underbarrel.angled" = "w_at_angledgrip_01"` |
| `underbarrel.vertical` | `w_at_vertgrip_01` (`0xFD15F6D15481C907`) | `"underbarrel.vertical" = "w_at_vertgrip_01"` |
| `underbarrel.bipod` | `w_at_vertgrip_02` (`0xBFD9C13CD77036B2`) + `w_at_vertgrip_02` (`0xBFD9C13CD77036B2`) | `"underbarrel.bipod" = [recipe of 2 models]` |
| `underbarrel.laser` | `w_at_pi_flashlight_01` (`0x6D6970233A9F59B6`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`) | `"underbarrel.laser" = [recipe of 2 models]` |
| `underbarrel.flashlight` | `w_at_flashlight_torch_01` (`0xE4D6B17B0C7070F5`) | `"underbarrel.flashlight" = "w_at_flashlight_torch_01"` |
| `underbarrel.sling` | `w_at_ar_magpull_01` (`0x695D3BFE97784E32`) | `"underbarrel.sling" = "w_at_ar_magpull_01"` |
| `laser.dbla` | `w_at_pi_flashlight_02` (`0x8308DB53EE7F1570`) + `w_at_flashlight_mount_02` (`0x0375EBE17329FB24`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`) | `"laser.dbla" = [recipe of 3 models]` |
| `magazine.extended` | `w_at_ar_mag_01a` (`0x53B519C645D811D7`) | `"magazine.extended" = "w_at_ar_mag_01a"` |
| `magazine.drum` | `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) + `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) + `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) + `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) | `"magazine.drum" = [recipe of 4 models]` |
| `magazine.quickdraw` | `w_at_ar_mag_03a` (`0x4EF25649F81F5A9E`) | `"magazine.quickdraw" = "w_at_ar_mag_03a"` |
| `magazine.taped` | `w_at_ar_mag_01b` (`0x6C17BCE2292B16A6`) | `"magazine.taped" = "w_at_ar_mag_01b"` |
| `magazine.belt` | `w_at_ar_mag_02b` (`0x3E13518796C2DF97`) + `w_at_ar_mag_03b` (`0xF7B20D81ECF736C1`) + `w_at_ar_mag_03b` (`0xF7B20D81ECF736C1`) | `"magazine.belt" = [recipe of 3 models]` |
| `stock.heavy` | `w_at_sg_shellsaddle_01` (`0x4F6CA2D3BB932971`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`) + `w_at_angledgrip_02` (`0x170FFA4053F2C32C`) + `w_at_railcover_01` (`0xD0E5BF5AA7647028`) | `"stock.heavy" = [recipe of 4 models]` |
| `stock.light` | `w_at_frontgrip_00` (`0xD4030E3F0D5FDCAE`) + `w_at_rail_side_01` (`0x6BADA6643422BC3F`) + `w_at_sg_rail_01` (`0xE3FE0FF7CC939E05`) | `"stock.light" = [recipe of 3 models]` |
| `stock.folding` | `w_at_sg_opticmount_01` (`0xC8F8B8A277D027DB`) + `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`) + `w_at_sg_choke_01_d01` (`0xCEA5F0D1FB98FF80`) | `"stock.folding" = [recipe of 3 models]` |
| `stock.riser` | `w_at_optic_riser_01` (`0xFB6C4BE3FB351B14`) + `w_at_rail_side_02` (`0x40DE05266089B360`) + `w_at_optic_rail_01` (`0x92D58CEB044949EA`) | `"stock.riser" = [recipe of 3 models]` |
| `stock.skeleton` | `w_at_optic_riser_02` (`0xECAA3DDD938E3DA1`) + `w_at_rail_bottom_02` (`0xC8E8D89D2330BC63`) + `w_at_sg_flashlight_mount_01` (`0x32EFFDE7555ABF8F`) + `w_at_flashlight_mount_01` (`0xEF883DDC1A7FCF8F`) | `"stock.skeleton" = [recipe of 4 models]` |
| `ammo.ap` | `w_ammo_50cal_rifle_01` (`0x12C072AD09F1662E`) | `"ammo.ap" = "w_ammo_50cal_rifle_01"` |
| `ammo.hollow` | `w_ammo_50cal_pistol_01` (`0xE6E415CA374CB017`) | `"ammo.hollow" = "w_ammo_50cal_pistol_01"` |
| `ammo.tracer` | `w_ammo_556mm_01` (`0xE1BF485C64387F8B`) | `"ammo.tracer" = "w_ammo_556mm_01"` |
| `ammo.rubber` | `w_ammo_12g_01` (`0xAB51288FCABF6BF8`) | `"ammo.rubber" = "w_ammo_12g_01"` |
| `ammo.subsonic` | `w_ammo_762mm_01` (`0x9CE1BA39D556F8D4`) | `"ammo.subsonic" = "w_ammo_762mm_01"` |
| `charm.brass-olive` | `w_at_sg_follower_01` (`0x69D60C543D0FFCCE`) + `w_at_ar_mag_01a_follower_01` (`0x7822842C7EC8B269`) | `"charm.brass-olive" = [recipe of 2 models]` |
| `charm.spent-case` | `w_at_ar_magpull_01` (`0x695D3BFE97784E32`) + `w_ammo_50cal_pistol_01` (`0xE6E415CA374CB017`) | `"charm.spent-case" = [recipe of 2 models]` |
| `charm.paracord` | `w_at_rail_side_01` (`0x6BADA6643422BC3F`) + `w_at_sg_rail_01` (`0xE3FE0FF7CC939E05`) | `"charm.paracord" = [recipe of 2 models]` |
| `charm.dogtag` | `w_at_rail_bottom_02` (`0xC8E8D89D2330BC63`) + `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`) | `"charm.dogtag" = [recipe of 2 models]` |
| `charm.medal` | `w_at_optic_riser_02` (`0xECAA3DDD938E3DA1`) + `w_at_pi_muzzle_03` (`0x781693403C9B71C6`) | `"charm.medal" = [recipe of 2 models]` |
| `charm.shell` | `w_at_sg_choke_01_d01` (`0xCEA5F0D1FB98FF80`) + `w_ammo_12g_01` (`0xAB51288FCABF6BF8`) | `"charm.shell" = [recipe of 2 models]` |
| `paint.olive` | `w_at_railcover_01` (`0xD0E5BF5AA7647028`) | `"paint.olive" = "w_at_railcover_01"` |
| `paint.worn` | `w_at_rail_side_01` (`0x6BADA6643422BC3F`) | `"paint.worn" = "w_at_rail_side_01"` |
| `paint.ranger` | `w_at_rail_side_02` (`0x40DE05266089B360`) | `"paint.ranger" = "w_at_rail_side_02"` |
| `paint.desert` | `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`) | `"paint.desert" = "w_at_rail_bottom_01"` |
| `paint.night` | `w_at_rail_bottom_02` (`0xC8E8D89D2330BC63`) | `"paint.night" = "w_at_rail_bottom_02"` |
| `paint.rust` | `w_at_sg_rail_01` (`0xE3FE0FF7CC939E05`) | `"paint.rust" = "w_at_sg_rail_01"` |

## Changing one line

For example, to make the suppressor use `w_at_pi_suppressor_02`, edit the
`muzzle.suppressor` row in `config-attachment-models.toml`:

```toml
"muzzle.suppressor" = "w_at_pi_suppressor_02"
```

Then press **F3** in game (or restart). The plugin reloads the table and logs
`reload: attachment models 54 line(s) from ...`. To go back to automatic
matching use `"auto"`; to force the code-shape fallback use `""`.

## Tests

The fake-host tests in `native/bolt-on-mod/tests/attachments.rs` cover startup
listing once, name matching for suppressor, brake, scope, grip and magazine,
the unknown-part log and fallback, zero-gap placement on two gun boxes, bone
rotation, and editing one table line. No game was booted and no game file was
edited.
