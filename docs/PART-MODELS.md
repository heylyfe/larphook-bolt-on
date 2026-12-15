# Bolt-On part model catalog and fit review
Checked on 15 December 2026 without the game running. No LarpCity game
file was read or changed.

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
Every fitted part uses the same code in the runtime and editor
(`shape::fit_part_model_checked`). The raw uniform scale is clamped to these
per-slot limits, then the mounting face is placed so it stays flush:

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
The self-check log and the normal `attach: spawned` log line now include the
model name and the final clamped scale for each part.

## All 53 non-stock parts
Every row in `config-attachment-models.toml` is explicit; no row says `auto`.
The key is the 64-bit MurmurHash3_x64_128 low half of the model name.

| Part | Model | Game model key | How close it looks |
| --- | --- | --- | --- |
| `muzzle.suppressor` | `w_at_pi_suppressor_01` | `0x70E99EEAABEE0EC2` | Exact pistol suppressor; good shape. |
| `muzzle.oilcan` | `w_at_pi_suppressor_02` | `0x8C6D4D18F1E21EEA` | Suppressor tube; reads as a fat oil-can muzzle device; close. |
| `muzzle.compensator` | `w_at_pi_muzzle_01` | `0x199B965D4F4AFC9F` | Pistol compensator; close. |
| `muzzle.brake` | `w_at_ar_muzzle_01` | `0x5B7377764C2D77FB` | Rifle muzzle brake; close. |
| `muzzle.flashhider` | `w_at_ar_muzzle_02` | `0x27F7FC5A2DA5BBB5` | Rifle flash hider; close. |
| `muzzle.choke` | `w_at_sg_choke_01` | `0xA3259A0F13F1EE23` | Shotgun choke; exact. |
| `barrel.long` | `w_at_sr_suppressor_02` | `0x304EA98309C88C16` | No barrel model; long suppressor tube is the least wrong; still looks like a suppressor. |
| `barrel.short` | `w_at_pi_suppressor_01` | `0x70E99EEAABEE0EC2` | No barrel model; short suppressor tube; still looks like a suppressor. |
| `barrel.heavy` | `w_at_sg_suppressor_01` | `0x85FCDA235B7BAEFC` | No barrel model; thick shotgun suppressor tube; still looks like a suppressor. |
| `barrel.light` | `w_at_pi_suppressor_02` | `0x8C6D4D18F1E21EEA` | No barrel model; short slim suppressor tube; still looks like a suppressor. |
| `barrel.match` | `w_at_sr_suppressor_01` | `0x50A8424114BF496B` | No barrel model; long rifle suppressor tube; still looks like a suppressor. |
| `optic.reddot` | `w_at_optic_dot_01` | `0xB4AD11C631C9725E` | Red dot sight; good. |
| `optic.holo` | `w_at_optic_holo_01` | `0xF77ACA85F18EE28B` | Holographic sight; good. |
| `optic.prism2x` | `w_at_optic_scope_01` | `0xD7B05D6162DE60B4` | Scope tube; reads as a compact prism scope; close. |
| `optic.scope4x` | `w_at_optic_scope_01` | `0xD7B05D6162DE60B4` | Scope tube; close. |
| `optic.scope8x` | `w_at_optic_scope_02` | `0xF09E8181C4147D97` | Larger scope tube; close. |
| `optic.thermal` | `w_at_optic_scope_03` | `0x834EF337349FB474` | Scope housing; no thermal lens detail; close enough. |
| `optic.nightvision` | `w_at_optic_scope_04` | `0x753F5191CB07EBD3` | Scope housing; no night-vision tube detail; close enough. |
| `optic.canted` | `w_at_optic_dot_02` | `0x2D48AF9353473C8E` | Small red dot; reads as a canted sight; close. |
| `optic.micro` | `w_at_optic_dot_03` | `0x6810B273DC2A7CB0` | Small red dot; close. |
| `underbarrel.angled` | `w_at_angledgrip_01` | `0xA74ECF99A94947BE` | Angled grip; good. |
| `underbarrel.vertical` | `w_at_vertgrip_01` | `0xFD15F6D15481C907` | Vertical grip; good. |
| `underbarrel.bipod` | `w_at_vertgrip_02` | `0xBFD9C13CD77036B2` | No bipod; vertical grip post is grip-shaped but one leg; still wrong. |
| `underbarrel.laser` | `w_at_pi_flashlight_01` | `0x6D6970233A9F59B6` | No laser; compact pistol light box; looks like a light, not a laser. |
| `underbarrel.flashlight` | `w_at_flashlight_torch_01` | `0xE4D6B17B0C7070F5` | Flashlight; good. |
| `underbarrel.sling` | `w_at_ar_magpull_01` | `0x695D3BFE97784E32` | No sling; strap-like magazine pull loop; small and loop-shaped, not a full sling. |
| `magazine.extended` | `w_at_ar_mag_01a` | `0x53B519C645D811D7` | Box magazine; close. |
| `magazine.drum` | `w_at_ar_mag_02a` | `0x8EA95A543D9F3824` | No drum model; box magazine; still wrong. |
| `magazine.quickdraw` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | Slim box magazine; close. |
| `magazine.taped` | `w_at_ar_mag_01b` | `0x6C17BCE2292B16A6` | Box magazine; close. |
| `magazine.belt` | `w_at_ar_mag_02b` | `0x3E13518796C2DF97` | No belt model; box magazine; still wrong. |
| `stock.heavy` | `w_at_sg_shellsaddle_01` | `0x4F6CA2D3BB932971` | No stock model; shell-saddle plate is long and flat, not a stock. |
| `stock.light` | `w_at_ar_mag_03b` | `0xF7B20D81ECF736C1` | No stock model; slim magazine block; still looks like a magazine. |
| `stock.folding` | `w_at_ar_mag_03a` | `0x4EF25649F81F5A9E` | No stock model; slim magazine block; still looks like a magazine. |
| `stock.riser` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No stock model; flat rail cover panel reads as a cheek riser; fair. |
| `stock.skeleton` | `w_at_optic_rail_01` | `0x92D58CEB044949EA` | No stock model; skeletonised optic rail is long and open; fair. |
| `ammo.ap` | `w_ammo_556mm_01` | `0xE1BF485C64387F8B` | Rifle cartridge; close. |
| `ammo.hollow` | `w_ammo_762mm_01` | `0x9CE1BA39D556F8D4` | Rifle cartridge; close. |
| `ammo.tracer` | `w_ammo_556mm_01` | `0xE1BF485C64387F8B` | Rifle cartridge; close. |
| `ammo.rubber` | `w_ammo_12g_01` | `0xAB51288FCABF6BF8` | Shotgun shell; reads as a non-lethal shell; close. |
| `ammo.subsonic` | `w_ammo_762mm_01` | `0x9CE1BA39D556F8D4` | Rifle cartridge; close. |
| `charm.brass-olive` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | No charm model; small flat rail plate; reads as a tag, not brass. |
| `charm.spent-case` | `w_at_ar_mag_01a_follower_01` | `0x7822842C7EC8B269` | No charm model; small follower plate; not a case. |
| `charm.paracord` | `w_at_ar_magpull_01` | `0x695D3BFE97784E32` | No charm model; small mag pull loop; closest to a hanging loop. |
| `charm.dogtag` | `w_at_pi_railplate_01` | `0x80B85DB478F24734` | No charm model; small flat rail plate; reads as a tag; fair. |
| `charm.medal` | `w_at_sg_follower_01` | `0x69D60C543D0FFCCE` | No charm model; small flat follower; reads as a disk; fair. |
| `charm.shell` | `w_ammo_12g_01` | `0xAB51288FCABF6BF8` | Shotgun shell; reads as a shell charm; good. |
| `paint.olive` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.worn` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.ranger` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.desert` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.night` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
| `paint.rust` | `w_at_railcover_01` | `0xD0E5BF5AA7647028` | No full-body finish mesh; flat rail cover panel reads as a finish panel; color comes from the part id, not the model. |
