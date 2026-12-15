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
attachment models: 49 of 51 named game models
model key: w_at_pi_suppressor_01 0x70E99EEAABEE0EC2
model key: w_at_pi_muzzle_01 0x199B965D4F4AFC9F
...
```

The filter keeps names containing `suppressor`, `muzzle`, `brake`, `comp`,
`hider`, `scope`, `optic`, `sight`, `grip`, `mag`, `laser` or `light`. The
catalog has 51 real shared GTA VI attachment names; two `w_at_sg_choke_01` and
`w_at_rail` have no such word and are dropped.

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
nothing. The 52 non-stock parts are below.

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
| `barrel.long` | none - code-shape fallback `tube` | `"barrel.long" = ""` |
| `barrel.short` | none - code-shape fallback `tube` | `"barrel.short" = ""` |
| `barrel.heavy` | none - code-shape fallback `tube` | `"barrel.heavy" = ""` |
| `barrel.light` | none - code-shape fallback `tube` | `"barrel.light" = ""` |
| `barrel.match` | none - code-shape fallback `tube` | `"barrel.match" = ""` |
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
| `underbarrel.bipod` | none - code-shape fallback `stick` | `"underbarrel.bipod" = ""` |
| `underbarrel.laser` | none - code-shape fallback `box` | `"underbarrel.laser" = ""` |
| `underbarrel.flashlight` | `w_at_flashlight_torch_01` (`0xE4D6B17B0C7070F5`) | `"underbarrel.flashlight" = "w_at_flashlight_torch_01"` |
| `underbarrel.sling` | none - code-shape fallback `ring` | `"underbarrel.sling" = ""` |
| `magazine.extended` | `w_at_ar_mag_01a` (`0x53B519C645D811D7`) | `"magazine.extended" = "w_at_ar_mag_01a"` |
| `magazine.drum` | `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) | `"magazine.drum" = "w_at_ar_mag_02a"` |
| `magazine.quickdraw` | `w_at_ar_mag_03a` (`0x4EF25649F81F5A9E`) | `"magazine.quickdraw" = "w_at_ar_mag_03a"` |
| `magazine.taped` | `w_at_ar_mag_01b` (`0x6C17BCE2292B16A6`) | `"magazine.taped" = "w_at_ar_mag_01b"` |
| `magazine.belt` | `w_at_ar_mag_02b` (`0x3E13518796C2DF97`) | `"magazine.belt" = "w_at_ar_mag_02b"` |
| `stock.heavy` | none - code-shape fallback `stick` | `"stock.heavy" = ""` |
| `stock.light` | none - code-shape fallback `stick` | `"stock.light" = ""` |
| `stock.folding` | none - code-shape fallback `stick` | `"stock.folding" = ""` |
| `stock.riser` | none - code-shape fallback `stick` | `"stock.riser" = ""` |
| `stock.skeleton` | none - code-shape fallback `stick` | `"stock.skeleton" = ""` |
| `ammo.ap` | none - code-shape fallback `box` | `"ammo.ap" = ""` |
| `ammo.hollow` | none - code-shape fallback `box` | `"ammo.hollow" = ""` |
| `ammo.tracer` | none - code-shape fallback `box` | `"ammo.tracer" = ""` |
| `ammo.rubber` | none - code-shape fallback `box` | `"ammo.rubber" = ""` |
| `ammo.subsonic` | none - code-shape fallback `box` | `"ammo.subsonic" = ""` |
| `charm.brass-olive` | none - code-shape fallback `ring` | `"charm.brass-olive" = ""` |
| `charm.spent-case` | none - code-shape fallback `ring` | `"charm.spent-case" = ""` |
| `charm.paracord` | none - code-shape fallback `ring` | `"charm.paracord" = ""` |
| `charm.dogtag` | none - code-shape fallback `ring` | `"charm.dogtag" = ""` |
| `charm.medal` | none - code-shape fallback `ring` | `"charm.medal" = ""` |
| `charm.shell` | none - code-shape fallback `ring` | `"charm.shell" = ""` |
| `paint.olive` | none - code-shape fallback `box` | `"paint.olive" = ""` |
| `paint.worn` | none - code-shape fallback `box` | `"paint.worn" = ""` |
| `paint.ranger` | none - code-shape fallback `box` | `"paint.ranger" = ""` |
| `paint.desert` | none - code-shape fallback `box` | `"paint.desert" = ""` |
| `paint.night` | none - code-shape fallback `box` | `"paint.night" = ""` |
| `paint.rust` | none - code-shape fallback `box` | `"paint.rust" = ""` |

## Changing one line

For example, to make the suppressor use `w_at_pi_suppressor_02`, edit the
`muzzle.suppressor` row in `config-attachment-models.toml`:

```toml
"muzzle.suppressor" = "w_at_pi_suppressor_02"
```

Then press **F3** in game (or restart). The plugin reloads the table and logs
`reload: attachment models 52 line(s) from ...`. To go back to automatic
matching use `"auto"`; to force the code-shape fallback use `""`.

## Tests

The fake-host tests in `native/bolt-on-mod/tests/attachments.rs` cover startup
listing once, name matching for suppressor, brake, scope, grip and magazine,
the unknown-part log and fallback, zero-gap placement on two gun boxes, bone
rotation, and editing one table line. No game was booted and no game file was
edited.
