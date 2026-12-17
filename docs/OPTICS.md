# Bolt-On optics: zoom, sight picture and limits

This page records what was checked for optics, what Bolt-On now changes in
game, and what still needs a real PC test or a future hook.

## What was checked

### 1. Existing weapon fields and public GTA VI 1.0.2.1 research

Bolt-On already reads and writes two verified `CWeaponInfo` blocks:

- accuracy block `[CWeaponInfo + 0x68]`: `+0x24` `AccuracySpread`,
  `+0x50` `RecoilAccuracyMax`, `+0x54` `RecoilErrorTime`,
  `+0x58` `RecoilRecoveryRate`, `+0x5C` bloom per shot;
- weapon data block `[CWeaponInfo + 0x10]`: `+0x0B0` raw damage and
  `+0x0B8` minimum raw damage.

No verified GTA VI 1.0.2.1 `CWeaponInfo` zoom, aimed-FOV, sight-picture or
reticle field was found in:

- Kerosene `research/weapons/NOTES.md` and `src/weaponmods.cpp` (the verified
  getters cover `AccuracySpread`, `RecoilAccuracyMax`, `RecoilErrorTime` and
  `RecoilRecoveryRate` only);
- VISE `inventory-weapons-combat-1.0.2.1.md` and
  `cam-hud-streaming-1.0.2.1.md`;
- the public `GTA6_VIctory_v2.0.CT` table (raw damage chain only);
- web/GitHub searches for GTA VI `CWeaponInfo` zoom/FOV fields.

The GTA V `CWeaponInfo` offsets (`CameraFov 0x2FC`,
`FirstPersonAimFovMin 0x300`, `FirstPersonAimFovMax 0x304`,
`FirstPersonScopeFov 0x308`, `FirstPersonScopeAttachmentFov 0x30C`,
`ZoomFactorForAccurateMode 0x410`) are a different game layout and are not
used.

The menu `zoom` stat (`stats[10]`) is still not written to `CWeaponInfo`; no
verified runtime field for it exists. It is used as the optic's zoom value for
the camera hook below.

### 2. BBC-mods hooks

BBC-mods exposes model, entity and detour calls, not a camera, FOV, render,
Present or DXGI hook. The notes in `docs/CUSTOM-MESH-OPTIONS.md` are correct:
there is no render/Present hook to draw a reticle or lens overlay.

Bolt-On's own detour planner can still place a checked function hook through
the BBC-mods detour call. Public GTA VI 1.0.2.1 research has a verified camera
frame hook:

- LarpCity `crates/larp-hle/src/fov.rs`: viewport call site `0x04A2_4896`
  (`call 0x140874E80`), camera frame vertical FOV at `+0x50`, normal gameplay
  FOV about 50 degrees vertical (third person on foot), first person about 54,
  aiming about 35, scope about 20;
- ReVIctory `crates/victory-loader/src/camera_hook.rs`: camera viewport
  builder at RVA `0x04A2_47E0`, prologue bytes
  `41 56 56 57 53` (`push r14 ; push rsi ; push rdi ; push rbx`), called with
  `(cam_frame, cam_mgr, viewport)`, frame FOV at `+0x50`.

Bolt-On now checks those bytes and hooks the function prologue. The hook
narrows the local camera frame's FOV before the original viewport builder
runs. The title's own camera frame is not written, so the change does not
compound and stock returns as soon as the optic is removed or the mod is off.

### 3. Optic models and sight picture

All 9 add-on optic parts are single-model rows in `config-attachment-models.toml`:

| Part | Game model |
| --- | --- |
| `optic.reddot` | `w_at_optic_dot_01` |
| `optic.holo` | `w_at_optic_holo_01` |
| `optic.prism2x` | `w_at_optic_scope_01` |
| `optic.scope4x` | `w_at_optic_scopeinner_01` |
| `optic.scope8x` | `w_at_optic_scope_02` |
| `optic.thermal` | `w_at_optic_scope_03` |
| `optic.nightvision` | `w_at_optic_scope_04` |
| `optic.canted` | `w_at_optic_dot_02` |
| `optic.micro` | `w_at_optic_dot_03` |

No separate lens, sight-window or reticle model name exists in the collected
game model catalog. The game's own reticle and sight picture are not replaced.
The optic housing is the real game model, placed on the top rail from the gun
box when no `attach:optic` node is available.

## What now works in game

When the mod is on, an optic is fitted and the game is aiming down sights, the
camera FOV is narrowed by that optic's zoom value. The game's own aimed FOV is
the trigger: normal hip/cutscene FOV above 42 degrees vertical is left alone,
and the aimed range is 5 to 42 degrees. The zoomed FOV never goes below 6
degrees and is never widened.

The zoom values are editable in `config.toml`:

```toml
[optic_zoom]
"optic.irons" = 1.0
"optic.reddot" = 1.2
"optic.holo" = 1.4
"optic.prism2x" = 2.0
"optic.scope4x" = 4.0
"optic.scope8x" = 8.0
"optic.thermal" = 3.0
"optic.nightvision" = 1.6
"optic.canted" = 1.0
"optic.micro" = 1.1
```

Values are clamped to 1.0 - 8.0. 1.0 leaves the game's FOV unchanged. Edit the
file and press F3 in game (or restart). The same values are in
`tools/bolt-on-gui/catalogue.json` and the generated `catalogue.rs`; the
`[optic_zoom]` table overrides the catalogue for the selected optic.

Example aimed FOV from a 35-degree native aim view:

| Optic | Zoom | Aimed FOV |
| --- | ---: | ---: |
| `optic.irons` | 1.0 | 35.0 |
| `optic.canted` | 1.0 | 35.0 |
| `optic.micro` | 1.1 | 31.8 |
| `optic.reddot` | 1.2 | 29.2 |
| `optic.holo` | 1.4 | 25.0 |
| `optic.nightvision` | 1.6 | 21.9 |
| `optic.prism2x` | 2.0 | 17.5 |
| `optic.thermal` | 3.0 | 11.7 |
| `optic.scope4x` | 4.0 | 8.8 |
| `optic.scope8x` | 8.0 | 6.0 (floor) |

The real native aimed FOV varies by weapon and sight, so the table is an
example, not a fixed value. The hook reads the game's current FOV each frame.
If the game's own aimed FOV is already low (for example a native scope around
20 degrees), the 6-degree floor limits the effective zoom.

Restore behaviour:

- removing the optic or choosing `optic.irons` sets the live zoom to 1.0;
- F8 off, attachments off, gun not allowed, gun change, F3 reload and plugin
  shutdown all set the live zoom to 1.0;
- the hook only changes the per-frame camera frame copy, so the next frame is
  stock even before the worker resets the value.

## Reticle choice

Each add-on optic can have its own reticle choice. The choices are
`crosshair`, `dot`, `holo`, `chevron` and `ring`. The base optic list stays in
`config.toml`; the reticle choice is saved in `settings.ini` under `[reticles]`,
one optic per line:

```ini
[reticles]
optic.reddot = dot
optic.holo = holo
optic.prism2x = chevron
optic.scope4x = crosshair
optic.scope8x = crosshair
optic.thermal = crosshair
optic.nightvision = crosshair
optic.canted = dot
optic.micro = dot
```

Missing optics use their built-in default. Unknown optic ids, non-optic ids and
bad reticle values are ignored with a warning in `logs\bolt-on.log`; a bad
value falls back to that optic's default. The defaults are:

| Optic | Default reticle |
| --- | --- |
| `optic.reddot` | `dot` |
| `optic.holo` | `holo` |
| `optic.prism2x` | `chevron` |
| `optic.scope4x` | `crosshair` |
| `optic.scope8x` | `crosshair` |
| `optic.thermal` | `crosshair` |
| `optic.nightvision` | `crosshair` |
| `optic.canted` | `dot` |
| `optic.micro` | `dot` |

In the F1 editor, select the Optic slot with an add-on optic fitted and press
**R** or click **Reticle** to cycle the choice. The choice is written to
`settings.ini` at once, keeping comments and other sections. **F3** reloads
edits from `settings.ini`; **F8** off/on and editor saves keep the `[reticles]`
table and its comments. Only while `[extras] reticle_choice = 1`, the chosen
reticle is recorded in the startup/reload log and the **F10** stats readout
(`reticle: dot`, or `reticle: none` when no add-on optic is fitted). With the
extra off, no reticle is drawn, saved, logged or added to F10.

Where the reticle is drawn:

- the F1 editor preview;
- both sides of the side-by-side compare view (the stock side has no reticle);
- photo mode and the saved 1280x720 PNG;
- the exported loadout card PNG;
- the optic slot card in the editor loadout list.

A gun with no add-on optic (or with `optic.irons`) shows no reticle. The
reticle is drawn in the optic's fitted area, with a light colour on dark
backgrounds and a dark colour on light backgrounds, plus a thin halo so it
stays readable over the gun and optic colours. The style is plain and
stock-like: no neon or animated shapes.

**It is shown in the editor views only and is not drawn over the live aimed
view.** The game has no verified reticle, sight-picture, HUD, draw, Present or
DXGI hook, so Bolt-On does not fake one and does not change the game's own
sight picture. Optic zoom keeps working as before. A safe future path needs a
verified render/Present/draw hook or a game-native reticle texture/material
swap; neither is added here. `docs/ROADMAP.md` lists what is needed. The
current reticle drawing code is proved by pure editor/photo PNG tests, an
offscreen screenshot test and fake-host log tests only; no live in-game
reticle has been tested.

## What cannot be done without more hooks

- **Reticle / sight-picture texture or overlay.** There is no verified render,
  HUD, draw, Present or DXGI hook in BBC-mods or Bolt-On, and no separate
  reticle/lens model. The per-optic reticle choice above is saved and drawn
  only in Bolt-On's own editor views (preview, compare, photo mode, loadout
  card and optic slot card); it is not drawn over the live aimed view. Drawing
  it there would need a verified render hook or a game-native reticle
  texture/material swap. Bolt-On does not fake one. See `docs/ROADMAP.md`.
- **Weapon aim cone, sensitivity or bullet direction.** The camera hook changes
  the rendered FOV only. The game's aim cone and look sensitivity still use
  its own values. Changing those would need a verified aim-state or weapon
  zoom field, which was not found.
- **Per-weapon native zoom values.** The game's own aimed FOV is read, not
  written. The optic zoom is an extra multiplier on that view.
- **Cutscene / non-gameplay FOV.** The hook treats any FOV in 5-42 degrees as
  aimed. A cutscene or other low-FOV view with an optic fitted can also be
  narrowed. A future hook should read the player aim state or the camera
  director state to exclude cutscenes.
- **LarpCity FOV setting interaction.** LarpCity's own FOV hook widens the
  viewport call inside the same function. If the player has set a wider
  LarpCity FOV, LarpCity can widen part of Bolt-On's zoomed FOV. With
  LarpCity's default FOV (no widening) the zoom is unchanged.

## What needs a real PC test

- Fit each optic and aim down sights; confirm the view narrows by the expected
  amount and returns to stock on release.
- Confirm hip fire, third-person and vehicle views are unchanged.
- Confirm F8 off, optic removal and F3 reload restore stock immediately.
- Check a cutscene with a weapon and optic fitted for unwanted zoom.
- Check with LarpCity's FOV setting at default and at a wider value.
- Confirm the camera hook log line says `camera=true` and no scan failure is
  logged on build 1.0.2.1.
- Fit each optic, select the Optic slot and press **R** or click **Reticle**;
  confirm the reticle changes in the preview, compare, photo mode, loadout
  card and optic slot card, and that the live aimed view is unchanged.
- Confirm the choice survives **F3** reload and **F8** off/on with comments
  intact, and that **F10** logs the chosen reticle.
