# Bolt-On attachment model credits

These are the third-party Sketchfab models used for the Bolt-On attachment parts. All 49 source models are listed below with the author, licence, original source file, byte size and Sketchfab source page. The **part id** column shows the Bolt-On `config.toml` part that each model is used for; two rows are spare alternatives that are not shipped as a Bolt-On part.

All 58 add-on parts have exactly one model in `assets/models/<part id>.glb`: 50 are optimised third-party Sketchfab derivatives (transforms flattened, geometry welded/deduplicated and simplified, textures resized and recompressed; two are copies of existing derivatives) and 8 are repo code shapes (`paint.*`, plus `bayonet.blade` and `grenade_launcher.m203`, GPL-3.0-or-later). Credits and licences below apply to the 50 derived files as well. The dedicated laser part `laser.dbla` reuses the same source and derivative as `underbarrel.laser` below; its model is the Steiner DBLA-II Tactical Laser by Igor Pakov, CC-BY, <https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7> (optimised copy `assets/models/laser.dbla.glb`). `bipod.harris` is a copy of the `underbarrel.bipod` derivative and `flashlight.torch` is a copy of the `underbarrel.flashlight` derivative; their credits are below and in the new slot section. See also the root [`CREDITS.md`](../CREDITS.md). Every shipped third-party model is credited to its author. The 50 Sketchfab-derived GLBs and 8 code shapes are used by the offline 3D viewer, the icon sheet and the model audit in [`docs/GUIDE.md`](GUIDE.md#attachment-models-and-recipes); they are not spawned or drawn in game, where the mod spawns the game model keys in `config-attachment-models.toml`.

Sixteen source packs or scenes contained several variants or extra objects. Each shipped GLB keeps exactly one chosen variant/component and removes the others: `muzzle.suppressor` (Ti-Rant45, 1 of 11), `ammo.hollow` (9mmHP, 1 of 11 calibers), `ammo.tracer` (7.62 x 51 NATO.002, 1 of 12 nodes), `ammo.rubber` (Shotgun_Cartridge4, 1 of 4 shell types), `ammo.subsonic` (Casing_300_Blackout4, 1 of 3 copies), `barrel.heavy` (one barrel tube component from the Firearms Kit parts sheet), `barrel.match` (barrel only from the Colt Python revolver model), `muzzle.compensator` (compensator only from the Colt M1911 pistol model), `muzzle.brake` (rifle brake, 1 of 2 brakes), `muzzle.choke` (muzzle/choke group from the low-poly Choke Shotgun scene), `charm.shell` (12 gauge slug, 1 of 2 shells), `charm.paracord` (Sphere_Material_0 variant 1, 1 of 9 tiles), `magazine.quickdraw` (AR_Pmag_30 variant 1, 1 of 2 PMAGs), `optic.scope8x` (PSO-1, 1 of 2 scopes), `optic.reddot` (VZOR-4 sight body + glass, 1 of 3 copies) and `stock.light` (Object_2 variant 1, 1 of 22 stock variants).

**Licence note:** `underbarrel.angled` (Ilnar Akhmetov, source `underbarrel__angled__8952e643ee6542f388b9eee8c37fb74e.glb`) is **CC-BY-SA**. Credit the author and share alike: the optimised `assets/models/underbarrel.angled.glb` derivative is likewise CC-BY-SA. All other shipped models are CC-BY or CC0.

| slot | part | part id | model file | author | licence | bytes | source page |
|---|---|---|---|---|---|---|---|
| ammo | ap | ammo.ap | ammo__ap__31e23f83e6614940ad44e6a3eb1bea13.glb | MaybePush | CC-BY | 3944828 | https://sketchfab.com/models/31e23f83e6614940ad44e6a3eb1bea13 |
| ammo | hollow | ammo.hollow | ammo__hollow__5bbe41ff8c7942899a24a6c8b33590ba.glb | Kai Xiang | CC-BY | 4862528 | https://sketchfab.com/models/5bbe41ff8c7942899a24a6c8b33590ba |
| ammo | rubber | ammo.rubber | ammo__rubber__9c63f84428b54617b5746bf52dfd9731.glb | Daniel.Riches | CC-BY | 2340332 | https://sketchfab.com/models/9c63f84428b54617b5746bf52dfd9731 |
| ammo | subsonic | ammo.subsonic | ammo__subsonic__255e8b7b5cc749178aa63b2aff873123.glb | SpinoCactus | CC-BY | 4612728 | https://sketchfab.com/models/255e8b7b5cc749178aa63b2aff873123 |
| ammo | tracer | ammo.tracer | ammo__tracer__31b78afb6f544b0386d02be2d7aad5d8.glb | Guy in a Poncho | CC-BY | 3357000 | https://sketchfab.com/models/31b78afb6f544b0386d02be2d7aad5d8 |
| barrel | heavy-kit | barrel.heavy | barrel__heavy-kit__c89000ea5b1440ca8baa772b84702fac.glb | britdawgmasterfunk | CC0 | 42659124 | https://sketchfab.com/models/c89000ea5b1440ca8baa772b84702fac |
| barrel | light | barrel.light | barrel__light__7ea2481a99fa49ca89be4439808ce995.glb | Socksthecat | CC-BY | 169220 | https://sketchfab.com/models/7ea2481a99fa49ca89be4439808ce995 |
| barrel | long | barrel.long | barrel__long__d417612ead644424921a1f4744dfb168.glb | royal8488 | CC-BY | 12386028 | https://sketchfab.com/models/d417612ead644424921a1f4744dfb168 |
| barrel | match | barrel.match | barrel__match__4f89cc131a064ca7b649f36acfb03926.glb | drcrazzie | CC-BY | 2356784 | https://sketchfab.com/models/4f89cc131a064ca7b649f36acfb03926 |
| barrel | short | barrel.short | barrel__short__3c08e3949c96463cabcfd26eee2e80fe.glb | Socksthecat | CC-BY | 256104 | https://sketchfab.com/models/3c08e3949c96463cabcfd26eee2e80fe |
| charm | brass-olive | charm.brass-olive | charm__brass-olive__c7ec43410a5e40cfb6451e041b7dee55.glb | The Hunt Museum | CC-BY | 18437804 | https://sketchfab.com/models/c7ec43410a5e40cfb6451e041b7dee55 |
| charm | dogtag | charm.dogtag | charm__dogtag__8a4655db33704db8b87244182f256e37.glb | IU Indianapolis University Library | CC-BY | 4484160 | https://sketchfab.com/models/8a4655db33704db8b87244182f256e37 |
| charm | dogtag-alt | — (spare, not shipped) | charm__dogtag-alt__397e6dd2d78b418db89dd28a2a335d65.glb | K. Piotrowski | CC0 | 2850744 | https://sketchfab.com/models/397e6dd2d78b418db89dd28a2a335d65 |
| charm | medal | charm.medal | charm__medal__bd56afad461c450895a95fb4e03b5e3f.glb | sleepwalker77 | CC-BY | 7492500 | https://sketchfab.com/models/bd56afad461c450895a95fb4e03b5e3f |
| charm | paracord | charm.paracord | charm__paracord__1abe430e5af14a148f0b7b4c685ad860.glb | CATholic | CC-BY | 45294436 | https://sketchfab.com/models/1abe430e5af14a148f0b7b4c685ad860 |
| charm | shell | charm.shell | charm__shell__0b6235942dc94da4bbd296b2fbfea8d4.glb | Lazy Hanby | CC-BY | 2435068 | https://sketchfab.com/models/0b6235942dc94da4bbd296b2fbfea8d4 |
| charm | spent-case | charm.spent-case | charm__spent-case__c5aa3d926ae54388b35c1ba2aa018907.glb | GutGoblin | CC-BY | 3650388 | https://sketchfab.com/models/c5aa3d926ae54388b35c1ba2aa018907 |
| magazine | belt | magazine.belt | magazine__belt__af99dcab269243debdaab9fbdb341f21.glb | David Falke | CC-BY | 6419492 | https://sketchfab.com/models/af99dcab269243debdaab9fbdb341f21 |
| magazine | drum | magazine.drum | magazine__drum__201b4435a16d400fb29a5cf717b3837d.glb | luisbcompany | CC-BY | 19008888 | https://sketchfab.com/models/201b4435a16d400fb29a5cf717b3837d |
| magazine | extended | magazine.extended | magazine__extended__839e69990b794c66a9c0f4ab5fa86953.glb | ReferenceLibrary | CC-BY | 16168536 | https://sketchfab.com/models/839e69990b794c66a9c0f4ab5fa86953 |
| magazine | quickdraw | magazine.quickdraw | magazine__quickdraw__d02cf12ae7ba49f2bda01058ee85c661.glb | Diamonddogkz | CC-BY | 4596896 | https://sketchfab.com/models/d02cf12ae7ba49f2bda01058ee85c661 |
| magazine | taped | magazine.taped | magazine__taped__a180a4cf30ec43f5b8dd08dd2743b710.glb | Diamonddogkz | CC-BY | 4251928 | https://sketchfab.com/models/a180a4cf30ec43f5b8dd08dd2743b710 |
| muzzle | brake | muzzle.brake | muzzle__brake__a87806f980c14687aa5297add55c7aad.glb | TriQMakar | CC-BY | 6162792 | https://sketchfab.com/models/a87806f980c14687aa5297add55c7aad |
| muzzle | choke | muzzle.choke | muzzle__choke__7733ba7d240b4b7c80e595f2404987bb.glb | Treehero | CC0 | 79272 | https://sketchfab.com/models/7733ba7d240b4b7c80e595f2404987bb |
| muzzle | compensator | muzzle.compensator | muzzle__compensator__895e01e4691d4eadb6610ec638de59d2.glb | Coozy | CC-BY | 3717972 | https://sketchfab.com/models/895e01e4691d4eadb6610ec638de59d2 |
| muzzle | flash-hider | muzzle.flashhider | muzzle__flash-hider__7d5636f6a038437fbe6a0a36c82b56d6.glb | andwary | CC-BY | 3143648 | https://sketchfab.com/models/7d5636f6a038437fbe6a0a36c82b56d6 |
| muzzle | oil-can | muzzle.oilcan | muzzle__oil-can__f6d5457cc5f44c229e662574f3a44063.glb | Lassi Kaukonen | CC-BY | 3842924 | https://sketchfab.com/models/f6d5457cc5f44c229e662574f3a44063 |
| muzzle | suppressor | muzzle.suppressor | muzzle__suppressor__3a3c123f94a446589873b1d4df53c83c.glb | The WarVet | CC-BY | 18186304 | https://sketchfab.com/3d-models/suppressors-10-pack-3a3c123f94a446589873b1d4df53c83c |
| optic | canted | optic.canted | optic__canted__6bcc91c1ad4147c493adde066fa247ef.glb | 417000 | CC-BY | 1577464 | https://sketchfab.com/models/6bcc91c1ad4147c493adde066fa247ef |
| optic | holographic | optic.holo | optic__holographic__9067cce773a84154ae7dcd4e09430df5.glb | NIXO | CC-BY | 5372676 | https://sketchfab.com/models/9067cce773a84154ae7dcd4e09430df5 |
| optic | micro | optic.micro | optic__micro__a29f7326e13c454a9de1a027c74dd8ae.glb | Orshia 3D | CC-BY | 6740592 | https://sketchfab.com/models/a29f7326e13c454a9de1a027c74dd8ae |
| optic | night-vision | optic.nightvision | optic__night-vision__39432c67f3a34e1288d11dab55094d8a.glb | Dylusion | CC-BY | 29096876 | https://sketchfab.com/models/39432c67f3a34e1288d11dab55094d8a |
| optic | prism-2x | optic.prism2x | optic__prism-2x__286f48a9123c4f05be81147c85f8d0d7.glb | GC_3D_ART | CC-BY | 3651316 | https://sketchfab.com/models/286f48a9123c4f05be81147c85f8d0d7 |
| optic | red-dot | optic.reddot | optic__red-dot__d1a488b627e846ec8378ee426a670441.glb | suspensy | CC-BY | 26546380 | https://sketchfab.com/models/d1a488b627e846ec8378ee426a670441 |
| optic | scope-4x | optic.scope4x | optic__scope-4x__13ce4a2d4cc0463eb660f82d771f219e.glb | max.zolot | CC-BY | 41950476 | https://sketchfab.com/models/13ce4a2d4cc0463eb660f82d771f219e |
| optic | scope-8x | optic.scope8x | optic__scope-8x__564e3aa6707640baa054083bbcaf8317.glb | SpatialNeglect | CC-BY | 9471484 | https://sketchfab.com/models/564e3aa6707640baa054083bbcaf8317 |
| optic | thermal | optic.thermal | optic__thermal__b215a23238fd48fbbff37cda5f44982e.glb | volckaert.jerke | CC-BY | 5204500 | https://sketchfab.com/models/b215a23238fd48fbbff37cda5f44982e |
| stock | folding | stock.folding | stock__folding__16e6917f36b14412b1244b7846805574.glb | Alpha One | CC-BY | 3752352 | https://sketchfab.com/models/16e6917f36b14412b1244b7846805574 |
| stock | heavy | stock.heavy | stock__heavy__71e7aace224141ada9b33164ad5f2b98.glb | NIXO | CC-BY | 13619892 | https://sketchfab.com/models/71e7aace224141ada9b33164ad5f2b98 |
| stock | light | stock.light | stock__light__74dc05035abd47d49c8fb467f1cb02ab.glb | Nancy/Lanzi Luo | CC-BY | 62068888 | https://sketchfab.com/models/74dc05035abd47d49c8fb467f1cb02ab |
| stock | riser | stock.riser | stock__riser__ddd8d43e21704d049cdea82fa8dd7931.glb | Arven Fox | CC-BY | 745740 | https://sketchfab.com/models/ddd8d43e21704d049cdea82fa8dd7931 |
| stock | skeleton | stock.skeleton | stock__skeleton__7c474e2a346847aa8931065682062491.glb | asdune | CC-BY | 8850328 | https://sketchfab.com/models/7c474e2a346847aa8931065682062491 |
| stock | skeleton-alt | — (spare, not shipped) | stock__skeleton-alt__b5a200a873bd49a7bcf94530976fd8c0.glb | HEAVY_PAYLOAD | CC-BY | 3276532 | https://sketchfab.com/models/b5a200a873bd49a7bcf94530976fd8c0 |
| underbarrel | angled | underbarrel.angled | underbarrel__angled__8952e643ee6542f388b9eee8c37fb74e.glb | Ilnar Akhmetov | CC-BY-SA | 3985508 | https://sketchfab.com/models/8952e643ee6542f388b9eee8c37fb74e |
| underbarrel | bipod | underbarrel.bipod | underbarrel__bipod__a171773a49334034b3cb21adb1f67aed.glb | 417000 | CC-BY | 1836472 | https://sketchfab.com/models/a171773a49334034b3cb21adb1f67aed |
| underbarrel | flashlight | underbarrel.flashlight | underbarrel__flashlight__c04c7a9b2f8346bd90c3938b0af8024a.glb | mbvisuals1 | CC-BY | 4781248 | https://sketchfab.com/models/c04c7a9b2f8346bd90c3938b0af8024a |
| underbarrel | laser | underbarrel.laser | underbarrel__laser__709c964683e64c8ab70d861584edbbf7.glb | Igor Pakov | CC-BY | 7903204 | https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7 |
| underbarrel | sling | underbarrel.sling | underbarrel__sling__0b8525082e4b42a098818c20b2898fb5.glb | SplitCatfish5854 | CC-BY | 138820 | https://sketchfab.com/models/0b8525082e4b42a098818c20b2898fb5 |
| underbarrel | vertical | underbarrel.vertical | underbarrel__vertical__4406a5f0833046aaa5b4568ab523c48f.glb | NIXO | CC-BY | 3480520 | https://sketchfab.com/models/4406a5f0833046aaa5b4568ab523c48f |

Source archive: `bolt-on-sketchfab-models.zip` (49 GLBs, `CREDITS.md` and `meta.json`). All 49 source files started with the GLB magic `glTF`.

The two spare rows (`charm__dogtag-alt` by K. Piotrowski, CC0, and `stock__skeleton-alt` by HEAVY_PAYLOAD, CC-BY) are not mapped to any Bolt-On part id and are not included in the shipped assets. `barrel__heavy-kit` is used for the `barrel.heavy` part id; its source is CC0, and the shipped GLB metadata now says CC0-1.0. The GLB author fields for `muzzle.compensator`, `optic.scope8x`, `optic.nightvision`, `charm.dogtag`, `magazine.belt` and `muzzle.brake` were aligned with this table; the original Sketchfab author URL is kept in `authorUrl`.

## New slot models (1.5 development)

The four new slots add 8 offline GLBs in `assets/models/` and `tools/bolt-on-models/preview/`:

- `bipod.harris.glb` is a copy of the `underbarrel.bipod.glb` derivative from **RECON FLEX KEYMOD BIPOD** by **417000**, **CC-BY**, <https://sketchfab.com/models/a171773a49334034b3cb21adb1f67aed> (source file `underbarrel__bipod__a171773a49334034b3cb21adb1f67aed.glb`). Credit line: "RECON FLEX KEYMOD BIPOD" by 417000, CC-BY, <https://sketchfab.com/models/a171773a49334034b3cb21adb1f67aed>.
- `flashlight.torch.glb` is a copy of the `underbarrel.flashlight.glb` derivative from **SureFire M600DF Game Ready Flashlight** by **mbvisuals1**, **CC-BY**, <https://sketchfab.com/models/c04c7a9b2f8346bd90c3938b0af8024a> (source file `underbarrel__flashlight__c04c7a9b2f8346bd90c3938b0af8024a.glb`). Credit line: "SureFire M600DF Game Ready Flashlight" by mbvisuals1, CC-BY, <https://sketchfab.com/models/c04c7a9b2f8346bd90c3938b0af8024a>.
- `bayonet.blade.glb` and `grenade_launcher.m203.glb` are own procedural code shapes generated by `tools/bolt-on-models/build_parts.py`, **GPL-3.0-or-later**. They are interim shapes until the Sketchfab models below are pulled.
- `bipod.none.glb`, `bayonet.none.glb`, `flashlight.none.glb` and `grenade_launcher.none.glb` are stock default shapes made in the repo, with no third-party source.

Pending Sketchfab picks (all **CC-BY 4.0**; downloading needs a free Sketchfab account, so the files were not pulled here):

| Part | Model | Author | Poly count | Licence | Link |
| --- | --- | --- | ---: | --- | --- |
| `bayonet.blade` | M9 Bayonet | Austin Cain | 9.7k tris | CC-BY 4.0 | <https://sketchfab.com/3d-models/m9-bayonet-6643da2a5e5846d7b939e7f1127c60ec> |
| `grenade_launcher.m203` | Low-Poly M203 Underbarrel Grenade Launcher | notcplkerry | 3.9k tris | CC-BY 4.0 | <https://sketchfab.com/3d-models/low-poly-m203-underbarrel-grenade-launcher-b6e4e48313714a5a85b39b38ea34e165> |
| `flashlight.torch` | Surefire X300U-B Flashlight | eNse7en | 7.6k tris | CC-BY 4.0 | <https://sketchfab.com/3d-models/surefire-x300u-b-flashlight-5268684501b34088a77599dc3d78cb31> |
| `bipod.harris` | Harris Bipod (Low-Poly) | GoldbergR | 4.8k tris | CC-BY 4.0 | <https://sketchfab.com/3d-models/harris-bipod-low-poly-daa7dd1e247e453496974a5d252396f4> |

The `flashlight` and `bipod` picks are optional upgrades; the shipped copies of the existing underbarrel models are usable now. The `bayonet` and `grenade_launcher` picks replace the interim code shapes when Nate pulls them.
