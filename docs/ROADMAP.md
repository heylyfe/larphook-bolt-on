# Roadmap and open follow-ups

## Reticle over the live aimed view

Current state: the per-optic reticle choice (`settings.ini` `[reticles]`, on
only while `[extras] reticle_choice = 1`) is drawn only in Bolt-On's editor
views: the F1 preview, side-by-side compare, photo mode, the saved loadout card
and the optic slot card. It is recorded in `logs\bolt-on.log` and the F10
readout. **It is not drawn over the live aimed view.** Optic zoom still works
through the camera FOV hook.

Why there is no live reticle yet:

- LarpCity has no verified reticle, sight-picture, HUD, draw, Present or DXGI
  hook for stock build 1.0.2.1. BBC-mods does not expose one.
- Bolt-On only patches game code with checked RVAs and entry bytes (see
  `native/bolt-on-mod/src/hooks.rs`). A guessed render or HUD patch can crash
  or freeze the game, so none is added.
- The existing camera FOV hook reads the camera frame but does not prove the
  game is aiming or where the sight centre is on screen.

What a safe live reticle needs:

1. A verified game draw/HUD call or a game-native reticle texture/material
   swap for the supported build, with entry-byte checks and a clean fallback
   when the pattern is missing or differs.
2. A reliable aimed state and fitted add-on optic check, plus the sight centre
   and scale for each optic.
3. Cleanup when the player stops aiming, removes the optic or fits iron sights,
   turns `reticle_choice` off, presses F8 off, reloads with F3, changes gun or
   shuts down.
4. Tests against a fake game image and a real Windows PC check.

Until that exists, keep the docs and README wording at "editor views only".
The current reticle code is covered by pure editor/photo PNG tests, an
offscreen screenshot test and fake-host log tests only. No live rendered
reticle has been tested in LarpCity.
