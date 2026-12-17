# Bolt-On model audit

Audit of all 54 add-on part models against the 49 downloaded Sketchfab sources in `meta.json` / `CREDITS.md` (repo copy: `docs/ASSET-CREDITS.md`). No LarpCity game file was read or changed and the game was not booted.

## Totals

| Item | Count |
| --- | ---: |
| Add-on parts with exactly one model | 54 |
| Third-party Sketchfab-derived GLBs shipped | 48 |
| Paint code-shape GLBs shipped | 6 |
| Downloaded Sketchfab sources | 49 |
| Downloaded sources shipped | 47 |
| Downloaded sources unused (spare alternatives) | 2 |
| Parts with no model / more than one model / unused model | 0 |
| Multi-variant/multi-object source packs reduced to one chosen variant | 16 |
| Single-model rows / composite recipes / recipe models | 33 / 21 / 91 |
| Distinct game models used by recipes | 63 |
| Same-slot shared-key groups / identical key+offset groups / identical recipes | 0 / 0 / 0 |
| Cross-slot shared-key groups (intentional hardware or charm ammo reuse) | 14 |

The two unused downloads are the spare alternatives recorded in `meta.json` / `CREDITS.md`: `charm__dogtag-alt` (K. Piotrowski, CC0) and `stock__skeleton-alt` (HEAVY_PAYLOAD, CC-BY). They are not mapped to a part and are not shipped. Every other downloaded source is shipped as exactly one part GLB; no repo model is absent from `meta.json`.

## Part table

`Runtime game model` is the explicit row in `config-attachment-models.toml`; the native plugin spawns those game model keys and the editor preview/self-check use the same fitted game bounds. **The external GLB is not drawn in game** — it is used by the offline 3D viewer, the icon sheet and this audit. Paint items are repo code shapes, not Sketchfab downloads.

| Part | Slot | Source | Author | Licence | File size (bytes) | Triangles | Chosen variant | Runtime game model | Status |
| --- | --- | --- | --- | --- | ---: | ---: | --- | --- | --- |
| `muzzle.suppressor` | muzzle | [Suppressors 10 Pack](https://sketchfab.com/3d-models/suppressors-10-pack-3a3c123f94a446589873b1d4df53c83c) | The WarVet | CC-BY | 34,488 | 533 | Ti-Rant45 (1 of 11 suppressors in the 10-pack) | `w_at_pi_suppressor_01` (`0x70E99EEAABEE0EC2`); external GLB offline only | OK — variant filtered |
| `muzzle.oilcan` | muzzle | [Oil can](https://sketchfab.com/models/f6d5457cc5f44c229e662574f3a44063) | Lassi Kaukonen | CC-BY | 376,404 | 8,000 | single | `w_at_pi_suppressor_02` (`0x8C6D4D18F1E21EEA`); external GLB offline only | OK — oriented/scaled |
| `muzzle.compensator` | muzzle | [Colt M1911 - Recoil Compensator](https://sketchfab.com/models/895e01e4691d4eadb6610ec638de59d2) | Coozy | CC-BY | 136,728 | 295 | compensator only from the Colt M1911 model (1 of 9 parts; pistol frame, slide, magazine and internals removed) | `w_at_pi_muzzle_01` (`0x199B965D4F4AFC9F`); external GLB offline only | OK — variant filtered; author metadata aligned |
| `muzzle.brake` | muzzle | [Muzzle brakes](https://sketchfab.com/models/a87806f980c14687aa5297add55c7aad) | TriQMakar | CC-BY | 189,852 | 2,322 | rifle muzzle brake (1 of 2 brakes: rifle and pistol) | `w_at_ar_muzzle_01` (`0x5B7377764C2D77FB`); external GLB offline only | OK — variant filtered; author metadata aligned |
| `muzzle.flashhider` | muzzle | [Flash Hider KPV](https://sketchfab.com/models/7d5636f6a038437fbe6a0a36c82b56d6) | andwary | CC-BY | 95,744 | 4,000 | single | `w_at_ar_muzzle_02` (`0x27F7FC5A2DA5BBB5`); external GLB offline only | OK — oriented/scaled |
| `muzzle.choke` | muzzle | [Choke Shotgun](https://sketchfab.com/models/7733ba7d240b4b7c80e595f2404987bb) | Treehero | CC0 | 19,672 | 60 | muzzle/choke group from the low-poly Choke Shotgun scene (5 boxes; gun body, stock, scope and grip removed) | `w_at_sg_choke_01` (`0xA3259A0F13F1EE23`); external GLB offline only | OK — variant filtered |
| `barrel.long` | barrel | [Ruger AR 556 Barrel](https://sketchfab.com/models/d417612ead644424921a1f4744dfb168) | royal8488 | CC-BY | 135,300 | 6,693 | single | `w_at_sr_suppressor_02` (`0x304EA98309C88C16`) + `w_at_sr_muzzle_01` (`0x8046283AB7C785F0`) + `w_at_railcover_01` (`0xD0E5BF5AA7647028`); external GLB offline only | OK — oriented/scaled |
| `barrel.short` | barrel | [Twist Rifle Barrel](https://sketchfab.com/models/3c08e3949c96463cabcfd26eee2e80fe) | Socksthecat | CC-BY | 170,880 | 6,159 | single | `w_at_suppressor_01` (`0xC24135E1915DE3E9`) + `w_at_pi_muzzle_02` (`0x5A4558BA50A037BB`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`); external GLB offline only | OK — oriented/scaled |
| `barrel.heavy` | barrel | [Firearms_Kit_1.0 FBX (CC0)](https://sketchfab.com/models/c89000ea5b1440ca8baa772b84702fac) | britdawgmasterfunk | CC0 | 5,100 | 294 | one barrel tube component from the Firearms Kit parts sheet (node 8, 294 tris) | `w_at_sg_suppressor_01` (`0x85FCDA235B7BAEFC`) + `w_at_ar_muzzle_03` (`0x14D8E6938BDB2FF4`) + `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`); external GLB offline only | OK — variant filtered; CC0 metadata fixed |
| `barrel.light` | barrel | [Twist Rifle Barrel](https://sketchfab.com/models/7ea2481a99fa49ca89be4439808ce995) | Socksthecat | CC-BY | 101,856 | 3,640 | single | `w_at_suppressor_02` (`0x704E832B13D9F9B8`) + `w_at_pi_muzzle_03` (`0x781693403C9B71C6`) + `w_at_rail_side_01` (`0x6BADA6643422BC3F`); external GLB offline only | OK — oriented/scaled |
| `barrel.match` | barrel | [Colt Python 6 in. Barrel](https://sketchfab.com/models/4f89cc131a064ca7b649f36acfb03926) | drcrazzie | CC-BY | 117,684 | 608 | barrel only from the Colt Python model (1 of 12 parts; revolver frame, cylinder, grip and bullets removed) | `w_at_sr_suppressor_01` (`0x50A8424114BF496B`) + `w_at_ar_muzzle_04` (`0x2C4B9924C9726F5B`) + `w_at_optic_rail_01` (`0x92D58CEB044949EA`); external GLB offline only | OK — variant filtered |
| `optic.reddot` | optic | [ZENITCO VZOR-4 red dot sight](https://sketchfab.com/models/d1a488b627e846ec8378ee426a670441) | suspensy | CC-BY | 487,184 | 1,678 | VZOR-4 sight body + glass (1 of 3 copies in source scene; cables and chargers removed) | `w_at_optic_dot_01` (`0xB4AD11C631C9725E`); external GLB offline only | OK — variant filtered |
| `optic.holo` | optic | [( FREE ) EOTECH HWS EXPS3™ Holographic Sight](https://sketchfab.com/models/9067cce773a84154ae7dcd4e09430df5) | NIXO | CC-BY | 557,160 | 9,072 | single | `w_at_optic_holo_01` (`0xF77ACA85F18EE28B`); external GLB offline only | OK — oriented/scaled |
| `optic.prism2x` | optic | [ACOG Scope](https://sketchfab.com/models/286f48a9123c4f05be81147c85f8d0d7) | GC_3D_ART | CC-BY | 360,284 | 7,999 | single | `w_at_optic_scope_01` (`0xD7B05D6162DE60B4`); external GLB offline only | OK — oriented/scaled |
| `optic.scope4x` | optic | [LPVO ORION scope](https://sketchfab.com/models/13ce4a2d4cc0463eb660f82d771f219e) | max.zolot | CC-BY | 3,926,808 | 7,637 | single | `w_at_optic_scopeinner_01` (`0x0637A87ED5714078`); external GLB offline only | OK — oriented/scaled |
| `optic.scope8x` | optic | [PSO-1 Sniper Scope](https://sketchfab.com/models/564e3aa6707640baa054083bbcaf8317) | SpatialNeglect | CC-BY | 572,548 | 3,999 | PSO-1 (1 of 2 scopes; body + reticle) | `w_at_optic_scope_02` (`0xF09E8181C4147D97`); external GLB offline only | OK — variant filtered; author metadata aligned |
| `optic.thermal` | optic | [Apollo PRO-LR Thermal Sight Attachment](https://sketchfab.com/models/b215a23238fd48fbbff37cda5f44982e) | volckaert.jerke | CC-BY | 908,784 | 9,144 | single | `w_at_optic_scope_03` (`0x834EF337349FB474`); external GLB offline only | OK — oriented/scaled |
| `optic.nightvision` | optic | [PVS14 Night-vision scope](https://sketchfab.com/models/39432c67f3a34e1288d11dab55094d8a) | Dylusion | CC-BY | 363,836 | 7,831 | single | `w_at_optic_scope_04` (`0x753F5191CB07EBD3`); external GLB offline only | OK — author metadata aligned |
| `optic.canted` | optic | [XS Sight XTI2 Offset iron sight](https://sketchfab.com/models/6bcc91c1ad4147c493adde066fa247ef) | 417000 | CC-BY | 137,804 | 4,002 | single | `w_at_optic_dot_02` (`0x2D48AF9353473C8E`); external GLB offline only | OK — oriented/scaled |
| `optic.micro` | optic | [Crimson Trace CTS-1550 Red Dot Sight](https://sketchfab.com/models/a29f7326e13c454a9de1a027c74dd8ae) | Orshia 3D | CC-BY | 316,820 | 3,829 | single | `w_at_optic_dot_03` (`0x6810B273DC2A7CB0`); external GLB offline only | OK — oriented/scaled |
| `underbarrel.angled` | underbarrel | [AFG-2 Angled Foregrip | Free](https://sketchfab.com/models/8952e643ee6542f388b9eee8c37fb74e) | Ilnar Akhmetov | CC-BY-SA | 265,720 | 3,996 | single | `w_at_angledgrip_01` (`0xA74ECF99A94947BE`); external GLB offline only | OK — oriented/scaled |
| `underbarrel.vertical` | underbarrel | [( FREE ) DANIEL DEFENCE VERTICAL FOREGRIP COMBO](https://sketchfab.com/models/4406a5f0833046aaa5b4568ab523c48f) | NIXO | CC-BY | 95,028 | 3,014 | single | `w_at_vertgrip_01` (`0xFD15F6D15481C907`); external GLB offline only | OK — oriented/scaled |
| `underbarrel.bipod` | underbarrel | [RECON FLEX KEYMOD BIPOD](https://sketchfab.com/models/a171773a49334034b3cb21adb1f67aed) | 417000 | CC-BY | 258,480 | 7,974 | single | `w_at_vertgrip_02` (`0xBFD9C13CD77036B2`) + `w_at_vertgrip_02` (`0xBFD9C13CD77036B2`); external GLB offline only | OK — oriented/scaled |
| `underbarrel.laser` | underbarrel | [Steiner DBLA-II Tactical Laser](https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7) | Igor Pakov | CC-BY | 534,188 | 8,019 | single | `w_at_pi_flashlight_01` (`0x6D6970233A9F59B6`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`); external GLB offline only | OK — oriented/scaled |
| `underbarrel.flashlight` | underbarrel | [SureFire M600DF Game Ready Flashlight](https://sketchfab.com/models/c04c7a9b2f8346bd90c3938b0af8024a) | mbvisuals1 | CC-BY | 499,316 | 8,001 | single | `w_at_flashlight_torch_01` (`0xE4D6B17B0C7070F5`); external GLB offline only | OK — oriented/scaled |
| `underbarrel.sling` | underbarrel | [Rifle Sling](https://sketchfab.com/models/0b8525082e4b42a098818c20b2898fb5) | SplitCatfish5854 | CC-BY | 99,736 | 1,254 | single | `w_at_ar_magpull_01` (`0x695D3BFE97784E32`); external GLB offline only | OK — oriented/scaled |
| `laser.dbla` | laser | [Steiner DBLA-II Tactical Laser](https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7) | Igor Pakov | CC-BY | 534,188 | 8,019 | single | `w_at_pi_flashlight_02` (`0x8308DB53EE7F1570`) + `w_at_flashlight_mount_02` (`0x0375EBE17329FB24`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`); external GLB offline only | OK — oriented/scaled |
| `magazine.extended` | magazine | [Gen3MagpulPmag](https://sketchfab.com/models/839e69990b794c66a9c0f4ab5fa86953) | ReferenceLibrary | CC-BY | 249,464 | 7,863 | single | `w_at_ar_mag_01a` (`0x53B519C645D811D7`); external GLB offline only | OK — oriented/scaled |
| `magazine.drum` | magazine | [AK-47 Drum magazine](https://sketchfab.com/models/201b4435a16d400fb29a5cf717b3837d) | luisbcompany | CC-BY | 471,900 | 7,925 | single | `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) + `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) + `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`) + `w_at_ar_mag_02a` (`0x8EA95A543D9F3824`); external GLB offline only | OK — oriented/scaled |
| `magazine.quickdraw` | magazine | [Magpul PMAG 30](https://sketchfab.com/models/d02cf12ae7ba49f2bda01058ee85c661) | Diamonddogkz | CC-BY | 195,608 | 1,998 | AR_Pmag_30 variant 1 (1 of 2 PMAGs) | `w_at_ar_mag_03a` (`0x4EF25649F81F5A9E`); external GLB offline only | OK — variant filtered |
| `magazine.taped` | magazine | [AKM Aluminium Double Mag](https://sketchfab.com/models/a180a4cf30ec43f5b8dd08dd2743b710) | Diamonddogkz | CC-BY | 287,080 | 3,999 | single | `w_at_ar_mag_01b` (`0x6C17BCE2292B16A6`); external GLB offline only | OK — oriented/scaled |
| `magazine.belt` | magazine | [VR Ready: MG42 Belt Box - Low Poly](https://sketchfab.com/models/af99dcab269243debdaab9fbdb341f21) | David Falke | CC-BY | 178,096 | 7,681 | single | `w_at_ar_mag_02b` (`0x3E13518796C2DF97`) + `w_at_ar_mag_03b` (`0xF7B20D81ECF736C1`) + `w_at_ar_mag_03b` (`0xF7B20D81ECF736C1`); external GLB offline only | OK — author metadata aligned |
| `stock.heavy` | stock | [( FREE )  DANIEL DEFENSE PISTOL BUTTSTOCK](https://sketchfab.com/models/71e7aace224141ada9b33164ad5f2b98) | NIXO | CC-BY | 263,484 | 8,978 | single | `w_at_sg_shellsaddle_01` (`0x4F6CA2D3BB932971`) + `w_at_pi_railplate_01` (`0x80B85DB478F24734`) + `w_at_angledgrip_02` (`0x170FFA4053F2C32C`) + `w_at_railcover_01` (`0xD0E5BF5AA7647028`); external GLB offline only | OK — oriented/scaled |
| `stock.light` | stock | [Gun Stock / Buttstock](https://sketchfab.com/models/74dc05035abd47d49c8fb467f1cb02ab) | Nancy/Lanzi Luo | CC-BY | 13,932 | 559 | Object_2 variant 1 (1 of 22 stock variants) | `w_at_frontgrip_00` (`0xD4030E3F0D5FDCAE`) + `w_at_rail_side_01` (`0x6BADA6643422BC3F`) + `w_at_sg_rail_01` (`0xE3FE0FF7CC939E05`); external GLB offline only | OK — variant filtered |
| `stock.folding` | stock | [G36C Folded Stock](https://sketchfab.com/models/16e6917f36b14412b1244b7846805574) | Alpha One | CC-BY | 779,040 | 7,997 | single | `w_at_sg_opticmount_01` (`0xC8F8B8A277D027DB`) + `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`) + `w_at_sg_choke_01_d01` (`0xCEA5F0D1FB98FF80`); external GLB offline only | OK — oriented/scaled |
| `stock.riser` | stock | [Umarex Strikepoint Detachable Stock (WIP)](https://sketchfab.com/models/ddd8d43e21704d049cdea82fa8dd7931) | Arven Fox | CC-BY | 221,184 | 8,000 | single | `w_at_optic_riser_01` (`0xFB6C4BE3FB351B14`) + `w_at_rail_side_02` (`0x40DE05266089B360`) + `w_at_optic_rail_01` (`0x92D58CEB044949EA`); external GLB offline only | OK — oriented/scaled |
| `stock.skeleton` | stock | [Skeletonized polymer rifle stock](https://sketchfab.com/models/7c474e2a346847aa8931065682062491) | asdune | CC-BY | 540,776 | 7,999 | single | `w_at_optic_riser_02` (`0xECAA3DDD938E3DA1`) + `w_at_rail_bottom_02` (`0xC8E8D89D2330BC63`) + `w_at_sg_flashlight_mount_01` (`0x32EFFDE7555ABF8F`) + `w_at_flashlight_mount_01` (`0xEF883DDC1A7FCF8F`); external GLB offline only | OK — oriented/scaled |
| `ammo.ap` | ammo | [Ammo 5.56 X 45mm  bullet](https://sketchfab.com/models/31e23f83e6614940ad44e6a3eb1bea13) | MaybePush | CC-BY | 200,352 | 4,000 | single | `w_ammo_50cal_rifle_01` (`0x12C072AD09F1662E`); external GLB offline only | OK — oriented/scaled |
| `ammo.hollow` | ammo | [Assorted cartridges](https://sketchfab.com/models/5bbe41ff8c7942899a24a6c8b33590ba) | Kai Xiang | CC-BY | 52,356 | 368 | 9mmHP (1 of 11 calibers) | `w_ammo_50cal_pistol_01` (`0xE6E415CA374CB017`); external GLB offline only | OK — variant filtered |
| `ammo.tracer` | ammo | [Ammo Set](https://sketchfab.com/models/31b78afb6f544b0386d02be2d7aad5d8) | Guy in a Poncho | CC-BY | 52,164 | 240 | 7.62 x 51 NATO.002 (1 of 12 nodes / 6 calibers) | `w_ammo_556mm_01` (`0xE1BF485C64387F8B`); external GLB offline only | OK — variant filtered |
| `ammo.rubber` | ammo | [Pistol / Rifle / Shotgun Ammo](https://sketchfab.com/models/9c63f84428b54617b5746bf52dfd9731) | Daniel.Riches | CC-BY | 10,856 | 535 | Shotgun_Cartridge4 (1 of 4 shell types; 3 component meshes) | `w_ammo_12g_01` (`0xAB51288FCABF6BF8`); external GLB offline only | OK — variant filtered |
| `ammo.subsonic` | ammo | [7.62 x 35 Blackout](https://sketchfab.com/models/255e8b7b5cc749178aa63b2aff873123) | SpinoCactus | CC-BY | 117,196 | 1,330 | Casing_300_Blackout4 (1 of 3 copies; 3 component meshes) | `w_ammo_762mm_01` (`0x9CE1BA39D556F8D4`); external GLB offline only | OK — variant filtered |
| `charm.brass-olive` | charm | [Ceremonial Charm](https://sketchfab.com/models/c7ec43410a5e40cfb6451e041b7dee55) | The Hunt Museum | CC-BY | 74,364 | 3,792 | single | `w_at_sg_follower_01` (`0x69D60C543D0FFCCE`) + `w_at_ar_mag_01a_follower_01` (`0x7822842C7EC8B269`); external GLB offline only | OK — oriented/scaled |
| `charm.spent-case` | charm | [Spent 30-30 Casing](https://sketchfab.com/models/c5aa3d926ae54388b35c1ba2aa018907) | GutGoblin | CC-BY | 122,652 | 4,000 | single | `w_at_ar_magpull_01` (`0x695D3BFE97784E32`) + `w_ammo_50cal_pistol_01` (`0xE6E415CA374CB017`); external GLB offline only | OK — oriented/scaled |
| `charm.paracord` | charm | [Paracord | Tile Texture](https://sketchfab.com/models/1abe430e5af14a148f0b7b4c685ad860) | CATholic | CC-BY | 166,604 | 450 | Sphere_Material_0 variant 1 (1 of 9 paracord tiles) | `w_at_rail_side_01` (`0x6BADA6643422BC3F`) + `w_at_sg_rail_01` (`0xE3FE0FF7CC939E05`); external GLB offline only | OK — variant filtered |
| `charm.dogtag` | charm | [Dog Tag](https://sketchfab.com/models/8a4655db33704db8b87244182f256e37) | IU Indianapolis University Library | CC-BY | 152,864 | 3,966 | single | `w_at_rail_bottom_02` (`0xC8E8D89D2330BC63`) + `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`); external GLB offline only | OK — author metadata aligned |
| `charm.medal` | charm | [Medallion](https://sketchfab.com/models/bd56afad461c450895a95fb4e03b5e3f) | sleepwalker77 | CC-BY | 68,028 | 3,828 | single | `w_at_optic_riser_02` (`0xECAA3DDD938E3DA1`) + `w_at_pi_muzzle_03` (`0x781693403C9B71C6`); external GLB offline only | OK — oriented/scaled |
| `charm.shell` | charm | [Shotgun Shells ( 12 gauge slug and buckshot )](https://sketchfab.com/models/0b6235942dc94da4bbd296b2fbfea8d4) | Lazy Hanby | CC-BY | 75,048 | 2,117 | 12 gauge slug shell (1 of 2 shells: slug and buckshot) | `w_at_sg_choke_01_d01` (`0xCEA5F0D1FB98FF80`) + `w_ammo_12g_01` (`0xAB51288FCABF6BF8`); external GLB offline only | OK — variant filtered |
| `paint.olive` | paint | repo code shape (`tools/bolt-on-models/build_parts.py`) | LarpHook project | GPL-3.0-or-later | 5,640 | 36 | code shape | `w_at_railcover_01` (`0xD0E5BF5AA7647028`); external GLB offline only | OK — code shape centred |
| `paint.worn` | paint | repo code shape (`tools/bolt-on-models/build_parts.py`) | LarpHook project | GPL-3.0-or-later | 9,008 | 84 | code shape | `w_at_rail_side_01` (`0x6BADA6643422BC3F`); external GLB offline only | OK — code shape centred |
| `paint.ranger` | paint | repo code shape (`tools/bolt-on-models/build_parts.py`) | LarpHook project | GPL-3.0-or-later | 4,240 | 48 | code shape | `w_at_rail_side_02` (`0x40DE05266089B360`); external GLB offline only | OK — code shape centred |
| `paint.desert` | paint | repo code shape (`tools/bolt-on-models/build_parts.py`) | LarpHook project | GPL-3.0-or-later | 3,588 | 36 | code shape | `w_at_rail_bottom_01` (`0xBDC7B93724BCB29D`); external GLB offline only | OK — code shape centred |
| `paint.night` | paint | repo code shape (`tools/bolt-on-models/build_parts.py`) | LarpHook project | GPL-3.0-or-later | 4,232 | 48 | code shape | `w_at_rail_bottom_02` (`0xC8E8D89D2330BC63`); external GLB offline only | OK — code shape centred |
| `paint.rust` | paint | repo code shape (`tools/bolt-on-models/build_parts.py`) | LarpHook project | GPL-3.0-or-later | 4,880 | 60 | code shape | `w_at_sg_rail_01` (`0xE3FE0FF7CC939E05`); external GLB offline only | OK — code shape centred |

## Collision report and distinctness pass

The collision report grouped all 54 parts by the game model keys their recipes spawn in each slot. **Before the fix** it found 17 same-slot shared-key groups covering 32 parts, including 8 groups with an identical model key and offset and 4 exact duplicate recipe groups (12 lookalike parts). It also found 13 cross-slot shared-key groups, of which 9 made a part look wrong (stocks built from magazine models, barrels built from muzzle models, and a stock built from a bipod grip). All 17 same-slot groups and all 9 wrong cross-slot groups were fixed.

### Same-slot shared-key groups found before the fix (17)

| Slot | Game model key | Parts sharing the key | Collision severity |
| --- | --- | --- | --- |
| barrel | `w_at_pi_muzzle_01` | `barrel.light`, `barrel.long`, `barrel.short` | identical key and offset [0.0, 0.0, 0.0] |
| barrel | `w_at_railcover_01` | `barrel.heavy`, `barrel.long`, `barrel.match` | shared rail piece, different offsets |
| barrel | `w_at_pi_railplate_01` | `barrel.light`, `barrel.short` | shared plate, different offsets |
| optic | `w_at_optic_scope_01` | `optic.prism2x`, `optic.scope4x` | identical full recipe |
| magazine | `w_at_ar_mag_01b` | `magazine.drum`, `magazine.taped` | shared magazine, different offsets |
| magazine | `w_at_ar_mag_03a` | `magazine.belt`, `magazine.drum`, `magazine.quickdraw` | shared magazine, different offsets |
| stock | `w_at_pi_railplate_01` | `stock.folding`, `stock.heavy`, `stock.light`, `stock.riser`, `stock.skeleton` | shared butt plate; folding/riser also share offset [-0.24, 0.0, 0.0] |
| stock | `w_at_railcover_01` | `stock.heavy`, `stock.riser` | shared rail cover, different offsets |
| stock | `w_at_ar_mag_03b` | `stock.light`, `stock.skeleton` | shared magazine model, different offsets |
| stock | `w_at_pi_muzzle_01` | `stock.folding`, `stock.skeleton` | shared muzzle model, different offsets |
| stock | `w_at_optic_rail_01` | `stock.riser`, `stock.skeleton` | shared optic rail, different offsets |
| ammo | `w_ammo_556mm_01` | `ammo.ap`, `ammo.tracer` | identical full recipe |
| ammo | `w_ammo_762mm_01` | `ammo.hollow`, `ammo.subsonic` | identical full recipe |
| charm | `w_at_pi_railplate_01` | `charm.brass-olive`, `charm.dogtag`, `charm.medal`, `charm.paracord`, `charm.shell`, `charm.spent-case` | shared plate; brass-olive/paracord share offset [0.0, -0.14, 0.0] and dogtag/medal share offset [0.0, -0.10, 0.0] |
| charm | `w_at_ar_mag_01a_follower_01` | `charm.brass-olive`, `charm.medal`, `charm.paracord`, `charm.spent-case` | shared follower, different offsets |
| charm | `w_at_sg_follower_01` | `charm.dogtag`, `charm.medal`, `charm.shell`, `charm.spent-case` | shared follower, different offsets |
| paint | `w_at_railcover_01` | `paint.desert`, `paint.night`, `paint.olive`, `paint.ranger`, `paint.rust`, `paint.worn` | identical full recipe and identical key and offset |

### Cross-slot shared-key groups that looked wrong before the fix (9)

| Game model key | Parts in different slots | Why it looked wrong |
| --- | --- | --- |
| `w_at_ar_mag_02a` | `stock.heavy`, `magazine.drum` | stock looked like a drum magazine |
| `w_at_ar_mag_03a` | `stock.folding`, `magazine.belt`, `magazine.drum`, `magazine.quickdraw` | stock looked like a magazine |
| `w_at_ar_mag_03b` | `stock.light`, `stock.skeleton`, `magazine.belt` | stock looked like a magazine |
| `w_at_ar_muzzle_01` | `barrel.heavy`, `muzzle.brake` | barrel borrowed the muzzle brake model |
| `w_at_ar_muzzle_02` | `barrel.match`, `muzzle.flashhider` | barrel borrowed the flash hider model |
| `w_at_pi_muzzle_01` | `barrel.light`, `barrel.long`, `barrel.short`, `stock.folding`, `stock.skeleton`, `muzzle.compensator` | barrel and stock borrowed the compensator model |
| `w_at_pi_suppressor_01` | `barrel.short`, `muzzle.suppressor` | barrel borrowed the suppressor model |
| `w_at_pi_suppressor_02` | `barrel.light`, `muzzle.oilcan` | barrel borrowed the oil-can suppressor model |
| `w_at_vertgrip_02` | `stock.light`, `underbarrel.bipod` | stock borrowed the bipod grip model |

### After the fix

Same-slot shared-key groups: **0**; identical key+offset groups: **0**; identical recipes: **0**. Every one of the 54 parts has its own set of game model keys inside its slot. The fix uses alternatives from the 76 spawnable names in the 121-name catalogue (the 45 weapon root names are whole guns, not attachment models) and composites inside the existing per-slot scale clamps. The default loadout still spawns 12 recipe models (4 stock, 3 barrel, 1 each in the other five slots).

14 cross-slot shared-key groups remain; all are generic rail/hardware pieces or ammunition models used as tiny charm pendants at a different slot scale/mount, and none makes two parts in one slot look alike:

| Game model key | Slots and parts | Why it is not a collision |
| --- | --- | --- |
| `w_ammo_12g_01` | `ammo.rubber` (ammo), `charm.shell` (charm) | Ammo `ammo.rubber` and tiny `charm.shell` pendant; literal shell charm reuse. |
| `w_ammo_50cal_pistol_01` | `ammo.hollow` (ammo), `charm.spent-case` (charm) | Ammo `ammo.hollow` and tiny `charm.spent-case` pendant; literal cartridge charm reuse. |
| `w_at_ar_magpull_01` | `charm.spent-case` (charm), `underbarrel.sling` (underbarrel) | Underbarrel sling loop and tiny spent-case ring; loop hardware at different scale/mount. |
| `w_at_optic_rail_01` | `barrel.match` (barrel), `stock.riser` (stock) | Barrel top rail and stock spine; generic rail strip. |
| `w_at_optic_riser_02` | `charm.medal` (charm), `stock.skeleton` (stock) | Stock upper frame and tiny medal ribbon; generic riser block. |
| `w_at_pi_muzzle_03` | `barrel.light` (barrel), `charm.medal` (charm) | Barrel light collar and tiny medal disc; round cap at different scale. |
| `w_at_pi_railplate_01` | `barrel.short` (barrel), `laser.dbla` (laser), `stock.heavy` (stock), `underbarrel.laser` (underbarrel) | Barrel rail plate, stock butt plate and laser lens block; generic flat plate. |
| `w_at_rail_bottom_01` | `barrel.heavy` (barrel), `charm.dogtag` (charm), `paint.desert` (paint), `stock.folding` (stock) | Barrel rail, stock butt, dog-tag plate and paint panel; generic rail strip. |
| `w_at_rail_bottom_02` | `charm.dogtag` (charm), `paint.night` (paint), `stock.skeleton` (stock) | Stock lower frame, dog-tag chain and paint panel; generic rail strip. |
| `w_at_rail_side_01` | `barrel.light` (barrel), `charm.paracord` (charm), `paint.worn` (paint), `stock.light` (stock) | Barrel rail, stock butt, charm cord tail and paint panel; generic side rail. |
| `w_at_rail_side_02` | `paint.ranger` (paint), `stock.riser` (stock) | Stock butt and paint panel; generic side rail. |
| `w_at_railcover_01` | `barrel.long` (barrel), `paint.olive` (paint), `stock.heavy` (stock) | Barrel rail cover, stock butt/cheek rail and paint panel; generic panel. |
| `w_at_sg_choke_01_d01` | `charm.shell` (charm), `stock.folding` (stock) | Stock hinge tube and tiny shell ring; generic short cylinder. |
| `w_at_sg_rail_01` | `charm.paracord` (charm), `paint.rust` (paint), `stock.light` (stock) | Stock arm, charm knot and paint panel; generic rail strip. |

## Per-slot distinctness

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

## What was wrong and what was fixed

1. **Multi-variant and multi-object source packs shipped every variant or the whole scene.** `muzzle.suppressor` held all 11 suppressors; `ammo.hollow` 11 calibers; `ammo.tracer` 6 calibers × 2 copies; `ammo.rubber` 31 bullet/shell meshes; `ammo.subsonic` 3 copies of the 300 Blackout cartridge; `charm.shell` both slug and buckshot shells; `charm.paracord` 9 paracord tiles; `magazine.quickdraw` 2 PMAGs; `optic.scope8x` 2 scopes; `stock.light` 22 stock variants; `barrel.heavy` the whole Firearms Kit parts sheet; `barrel.match` the whole Colt Python revolver; `muzzle.compensator` the whole Colt M1911 pistol; `muzzle.brake` both the rifle and pistol brakes; `muzzle.choke` the whole low-poly Choke Shotgun scene; and `optic.reddot` the whole VZOR-4 scene with 3 sight copies, cables and chargers. Each file now contains exactly the one chosen variant listed in the table; the others were removed.
2. **Wrong licence metadata.** `barrel.heavy.glb` said `CC-BY-4.0` while `meta.json` / `CREDITS.md` record the Firearms Kit as **CC0**. The GLB metadata now says CC0-1.0.
3. **Author metadata did not match the download record.** `muzzle.compensator` (Coozy), `optic.scope8x` (SpatialNeglect), `optic.nightvision` (Dylusion), `charm.dogtag` (IU Indianapolis University Library), `magazine.belt` (David Falke) and `muzzle.brake` (TriQMakar) now carry the `meta.json` / `CREDITS.md` author names; the original Sketchfab author URL is kept in `authorUrl`.
4. **Models were unit-normalised to 1 m with arbitrary axes.** All 48 third-party GLBs had a longest span of 1.0 m and mixed forward/up axes. Each is now centred on its attachment origin, rotated to its slot axis (X for muzzle/barrel/stock/optic/angled/bipod/flashlight/laser; Y for ammo/charm/magazine/vertical/sling) and scaled to a realistic size for its slot (for example 0.20 m suppressor, 0.41 m heavy barrel, 0.152 m Colt Python barrel, 0.045 m compensator, 0.057 m 5.56 cartridge, 0.06 m charm).
5. **Offline 3D viewer used old preview code shapes.** `tools/bolt-on-gui/build-3d.js` and `test-models.js` read `tools/bolt-on-models/preview/*.glb` instead of the shipped `assets/models/*.glb`. They now read `assets/models`, and the viewer seats each centred model at its slot mounting face. The built `bolt-on-3d.html` and `bolt-on-editor.html` were rebuilt.
6. **Docs overstated in-game GLB use.** `docs/GUIDE.md#what-is-missing-and-legacy`, `docs/PART-MODELS.md` and `docs/ASSET-CREDITS.md` now state plainly that the 48 Sketchfab GLBs are offline-only (viewer, icons, audit); the game spawns the game model keys in `config-attachment-models.toml` and the editor preview/self-check use those fitted game bounds.
7. **Runtime game model keys collided.** Different parts in the same slot spawned the same model key (and some at the same offset), and stocks/barrels borrowed magazine/muzzle/bipod models across slots. The 17 same-slot shared-key groups and 9 wrong cross-slot groups are fixed; the table above lists all of them, the remaining intentional cross-slot hardware/ammo reuse, and every part's distinct key set and close cousins.

## Runtime reachability

For every one of the 54 add-on parts, `config-attachment-models.toml` has an explicit row (33 single-model rows and 21 composite recipes, 91 recipe models total, 63 distinct game models). Every recipe model name is in the 76-name `GAME_MODEL_NAMES` catalog and resolves to a non-zero 64-bit key. The native tests `every_shipped_part_resolves_to_a_renderable_game_model`, `every_shipped_part_recipe_passes_the_clamps_on_every_compatible_family`, `editor_preview_uses_the_same_game_fitted_bounds_as_the_runtime`, `shipped_part_glbs_never_override_the_game_model_preview` and `no_two_parts_in_a_slot_share_a_model_key_and_offset` prove that the config resolves each part, the editor preview draws the fitted game model bounds, the self-check lists the game model name/key, and no two parts in one slot can have the same model key at the same offset or an identical recipe. The engine has no verified call to inject an arbitrary GLB mesh, so the external GLB is not spawned or drawn in game; the runtime spawns the game model keys listed per part in the table above.

## Verification

`python3 tools/model_audit.py check` validates all 62 GLBs (54 add-on + 8 stock defaults), the catalogue/index mapping, the 49-source cross-check, chosen-variant metadata, bounds, centring, slot scale and orientation, every recipe row, and that no two parts in a slot share a model key at the same offset or have an identical recipe. The full test pass also runs root and native Rust suites, fmt, clippy, sound audit, pack, verify-pack and the pack-size limit.
