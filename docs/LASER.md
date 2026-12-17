# Bolt-On laser slot and in-game laser

Checked on 16 December 2026. No live LarpCity session was run in this repo;
the live checks below are marked as needing a real PC test.

## Research findings

The mod's existing BBC-mods host path can spawn and move game `CObject`
entities: `strModelRequest::Request` / `CModelRequest::Request` and
`HasLoaded` stage the model, `CObjDataInit`, `CObjCreateSync` and
`CObjAddWorldSync` create and place the entity, and `SetEntityMatrixFast`
updates its matrix. Bolt-On already uses this path for fitted attachment parts
(`attach_spawn`, `attach_update`, `attach_free`) and checks every call.

What was **not** found in the permitted hooks and BBC-mods call table:

- no render, Present, DXGI or camera draw hook to draw a custom mesh or line;
- no verified material, emissive, tint, decal, light or particle call;
- no verified muzzle bone or direct beam primitive.

What **is** available:

- the held gun entity pose can be read (`weapon_pose`, through the current
  weapon entity for the local player ped);
- a synchronous `WorldProbe` raycast exists on 1.0.2.1: constructor
  `0x051A_E520`, get probe `0x04FE_BB80`, set start/end `0x051A_E4B0`, set
  results `0x04F6_5500`, submit `0x0141_ABE0`, flags `0x2084` (map and props)
  and type flags `0x0040_0000`. These constants come from the BBC-mods checked
  table; every call is entry-byte checked and the real-image result still
  needs a live test.

## What the laser does in game

The new `laser` slot fits `smg`, `rifle`, `sniper` and `lmg` guns, with two
items: `laser.none` (stock, no laser) and `laser.dbla` (price 300, effect
spread -5 and move -1, tag `beam`). Its stat mapping is Accuracy +0.6 and
Handling -0.1 bars. It is in `config.toml`, `config-attachment-models.toml`,
the F1 editor, the parts catalogue and the offline viewer.

When `laser.dbla` is fitted and the mod is on:

1. The runtime spawns two real world entities: a thin beam from an elongated
   `w_at_sr_suppressor_01` entity (fallback box 0.205 x 0.042 x 0.042 m,
   scaled to 0.012 m thickness) and a dot from a `w_at_pi_muzzle_03` entity
   (fallback box 0.040 x 0.028 x 0.028 m, scaled to 0.05 m diameter).
2. The beam starts at the held gun pose plus the fitted laser placement anchor
   plus 0.04 m forward. Its direction is the gun pose local right axis (the
   barrel axis used by the other fitted parts).
3. Every tick the entities follow the gun as the player moves and aims. Every
   50 ms, or when the start or direction moves, a `WorldProbe` ray runs from
   the start to 60 m. A finite hit clamps the beam length to 0.2-60 m and puts
   the dot at the hit point. Without a hit, or when the probe call is not
   available, the beam is 25 m long and the dot sits at 25 m. A missing or
   disabled probe logs one warning and stops probing; it never guesses.
4. The laser is freed on laser part removal, gun change, F8 off, spawn-parts
   off, editor fallback/fit failure and mod shutdown. With no laser part
   fitted, nothing is spawned and behaviour is unchanged.

`w_at_sr_suppressor_01` and `w_at_pi_muzzle_03` are existing game models that
the mod already requests and spawns. If a model cannot be loaded, spawning is
retried every 500 ms and the failure is logged; no code-shape fallback is
drawn for the beam or dot.

## Real limits

- The beam and dot are plain spawned game-model entities. There is no
  verified emissive or colour call, so the beam is a very thin dark/grey
  model, not a red glowing light. Tint fields in the model config are stored
  for the editor and are a safe no-op in game.
- There is no light, decal, particle or lens flare. The dot is a small model,
  not a decal projected on the surface, and it only hits map and props at
  most 60 m away (25 m in the fallback case).
- The start point comes from the gun entity matrix and the fitted laser
  placement anchor, not a verified muzzle or laser-unit bone.
- The `WorldProbe` constants are checked against the fake image and copied
  from BBC-mods' table, but a live game call was not available here.

## Real PC test needed

1. Fit `laser.dbla` on an SMG, rifle, sniper or LMG with **Spawn attachment
   objects** on. Confirm a thin beam and dot appear on the gun and follow
   movement and aim.
2. Check the beam length and dot against a wall close by and far away; check
   the log for `laser: beam ... spawned` and `laser: raycast unavailable`
   warnings.
3. Remove the laser part, switch guns, press F8 off, turn spawn parts off and
   close the game. Confirm no beam or dot remains and no extra objects are
   spawned when no laser part is fitted.
4. Check whether the plain game-model beam is visible enough at night and in
   daylight. If it is not, the missing piece is a verified tint/emissive call
   or a custom beam model, not a different spawn path.

## Model credit

`laser.dbla` uses the offline GLB `assets/models/laser.dbla.glb`, an
optimised copy of the `underbarrel.laser.glb` derivative made from **Steiner
DBLA-II Tactical Laser** by **Igor Pakov**, licence **CC-BY**, source
<https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7>. The Sketchfab
model is the laser unit on the gun. The beam and dot are made by the mod from
spawned game models, not by the Sketchfab model. Credits are in
[`CREDITS.md`](../CREDITS.md) and [`ASSET-CREDITS.md`](ASSET-CREDITS.md).
