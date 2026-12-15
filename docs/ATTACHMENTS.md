# Bolt-On attachment models

Bolt-On does not ship part models. Each fitted part spawns the game's own
attachment model, picked by model name and the part id in `config.toml`. The
model table is one plain file next to `config.toml`:

```text
<Larp>\mods\BoltOn\config-attachment-models.toml
```

Edit one line and press **F3** in game (or restart) to reload it. No rebuild is
needed. `stand_in_model` in `bolt-on-keys.ini` is only the fallback model key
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
`attachment coverage: 28 of 53 parts have a game model; 25 use code shape
fallback`.

Real game models (28 parts): all 6 muzzle parts, all 9 optic parts,
`underbarrel.angled`/`underbarrel.vertical`/`underbarrel.flashlight`, all 5
magazine parts and all 5 ammo parts. Still code-drawn (25 parts): all barrel and
stock parts, `underbarrel.bipod`/`underbarrel.laser`/`underbarrel.sling`, all
charm parts and all paint parts; no shared mesh with those patterns exists in
the catalog. Their table rows are `"auto"`, so a matching model binds if the
game exposes one.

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
nothing. The 53 non-stock parts are below.

## Missing key behavior

- A part with no matched model logs once:
  `part <name>: no game model` (for example `part charm.paracord: no game model`).
- It then uses the old code-shape fallback and logs which shape was used once:
  `attach: fallback <slot> uses code shape <kind> for <item>` (for example
  `attach: fallback charm uses code shape ring for charm.paracord`).
- The fallback object uses `stand_in_model` from `bolt-on-keys.ini` when set,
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
| `barrel.long` | none in catalog - `"auto"` (code-shape fallback `tube`) | `"barrel.long" = "auto"` |
| `barrel.short` | none in catalog - `"auto"` (code-shape fallback `tube`) | `"barrel.short" = "auto"` |
| `barrel.heavy` | none in catalog - `"auto"` (code-shape fallback `tube`) | `"barrel.heavy" = "auto"` |
| `barrel.light` | none in catalog - `"auto"` (code-shape fallback `tube`) | `"barrel.light" = "auto"` |
| `barrel.match` | none in catalog - `"auto"` (code-shape fallback `tube`) | `"barrel.match" = "auto"` |
| `optic.reddot` | `w_at_optic_dot_01` (`0xB4AD11C631C9725E`) | `"optic.reddot" = "w_at_optic_dot_01"` |
| `optic.holo` | `w_at_optic_holo_01` (`0xF77ACA85F18EE28B`) | `"optic.holo" = "w_at_optic_holo_01"` |
| `optic.prism2x` | `w_at_optic_scope_01` (`0xD7B05D6162DE60B4`) | `"optic.prism2x" = "w_at_optic_scope_01"` |
| `optic.scope4x` | `w_at_optic_scope_01` (`0xD7B05D6162DE60B4`) | `"optic.scope4x" = "w_at_optic_scope_01"` |
| `optic.scope8x` | `w_at_optic_scope_02` (`0xF09E8181C4147D97`) | `"optic.scope8x" = "w_at_optic_scope_02"` |
| `optic.thermal` | `w_at_optic_scope_03` (`0x834EF337349FB474`) | `"optic.thermal" = "w_at_optic_scope_03"` |
| `optic.nightvision` | `w_at_optic_scope_04` (`0x753F5191CB07EBD3`) | `"optic.nightvision" = "w_at_optic_scope_04"` |
| `optic.canted` | `w_at_optic_dot_02` (`0x2D48AF9353473C8E`) | `"optic.canted" = "w_at_optic_dot_02"` |
| `optic.micro` | `w_at_optic_dot_03` (`0x6810B273DC2A7CB0`) | `"optic.micro" = "w_at_optic_dot_03"` |
| `underbarrel.angled` | `w_at_angledgrip_01` (`0xA74ECF99A94947BE`) | `"underbarrel.angled" = "w_at_angledgrip_01"` |
| `underbarrel.vertical` | `w_at_vertgrip_01` (`0xFD15F6D15481C907`) | `"underbarrel.vertical" = "w_at_vertgrip_01"` |
| `underbarrel.bipod` | none in catalog - `"auto"` (code-shape fallback `stick`) | `"underbarrel.bipod" = "auto"` |
| `underbarrel.laser` | none in catalog - `"auto"` (code-shape fallback `box`) | `"underbarrel.laser" = "auto"` |
| `underbarrel.flashlight` | `w_at_flashlight_torch_01` (`0xE4D6B17B0C7070F5`) | `"underbarrel.flashlight" = "w_at_flashlight_torch_01"` |
| `underbarrel.sling` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"underbarrel.sling" = "auto"` |
| `magazine.extended` | `w_at_ar_mag_01a` (`0x53B519C645D811D7`) | `"magazine.extended" = "w_at_ar_mag_01a"` |
| `magazine.drum` | `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) | `"magazine.drum" = "w_at_ar_mag_02a"` |
| `magazine.quickdraw` | `w_at_ar_mag_03a` (`0x4EF25649F81F5A9E`) | `"magazine.quickdraw" = "w_at_ar_mag_03a"` |
| `magazine.taped` | `w_at_ar_mag_01b` (`0x6C17BCE2292B16A6`) | `"magazine.taped" = "w_at_ar_mag_01b"` |
| `magazine.belt` | `w_at_ar_mag_02b` (`0x3E13518796C2DF97`) | `"magazine.belt" = "w_at_ar_mag_02b"` |
| `stock.heavy` | none in catalog - `"auto"` (code-shape fallback `stick`) | `"stock.heavy" = "auto"` |
| `stock.light` | none in catalog - `"auto"` (code-shape fallback `stick`) | `"stock.light" = "auto"` |
| `stock.folding` | none in catalog - `"auto"` (code-shape fallback `stick`) | `"stock.folding" = "auto"` |
| `stock.riser` | none in catalog - `"auto"` (code-shape fallback `stick`) | `"stock.riser" = "auto"` |
| `stock.skeleton` | none in catalog - `"auto"` (code-shape fallback `stick`) | `"stock.skeleton" = "auto"` |
| `ammo.ap` | `w_ammo_556mm_01` (`0xE1BF485C64387F8B`) | `"ammo.ap" = "w_ammo_556mm_01"` |
| `ammo.hollow` | `w_ammo_762mm_01` (`0x9CE1BA39D556F8D4`) | `"ammo.hollow" = "w_ammo_762mm_01"` |
| `ammo.tracer` | `w_ammo_556mm_01` (`0xE1BF485C64387F8B`) | `"ammo.tracer" = "w_ammo_556mm_01"` |
| `ammo.rubber` | `w_ammo_12g_01` (`0xAB51288FCABF6BF8`) | `"ammo.rubber" = "w_ammo_12g_01"` |
| `ammo.subsonic` | `w_ammo_762mm_01` (`0x9CE1BA39D556F8D4`) | `"ammo.subsonic" = "w_ammo_762mm_01"` |
| `charm.brass-olive` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"charm.brass-olive" = "auto"` |
| `charm.spent-case` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"charm.spent-case" = "auto"` |
| `charm.paracord` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"charm.paracord" = "auto"` |
| `charm.dogtag` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"charm.dogtag" = "auto"` |
| `charm.medal` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"charm.medal" = "auto"` |
| `charm.shell` | none in catalog - `"auto"` (code-shape fallback `ring`) | `"charm.shell" = "auto"` |
| `paint.olive` | none in catalog - `"auto"` (code-shape fallback `box`) | `"paint.olive" = "auto"` |
| `paint.worn` | none in catalog - `"auto"` (code-shape fallback `box`) | `"paint.worn" = "auto"` |
| `paint.ranger` | none in catalog - `"auto"` (code-shape fallback `box`) | `"paint.ranger" = "auto"` |
| `paint.desert` | none in catalog - `"auto"` (code-shape fallback `box`) | `"paint.desert" = "auto"` |
| `paint.night` | none in catalog - `"auto"` (code-shape fallback `box`) | `"paint.night" = "auto"` |
| `paint.rust` | none in catalog - `"auto"` (code-shape fallback `box`) | `"paint.rust" = "auto"` |

## Changing one line

For example, to make the suppressor use `w_at_pi_suppressor_02`, edit the
`muzzle.suppressor` row in `config-attachment-models.toml`:

```toml
"muzzle.suppressor" = "w_at_pi_suppressor_02"
```

Then press **F3** in game (or restart). The plugin reloads the table and logs
`reload: attachment models 53 line(s) from ...`. To go back to automatic
matching use `"auto"`; to force the code-shape fallback use `""`.

## Tests

The fake-host tests in `native/bolt-on-mod/tests/attachments.rs` cover startup
listing once, name matching for suppressor, brake, scope, grip and magazine,
the unknown-part log and fallback, zero-gap placement on two gun boxes, bone
rotation, and editing one table line. No game was booted and no game file was
edited.
