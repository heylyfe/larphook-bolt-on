# Roadmap and open follow-ups

## Live reticle editor (dropped)

The per-optic reticle choice (`[extras] reticle_choice`, `[reticles]`, the R key
and Reticle button) was dropped. Guns use the game's normal reticle.

A live reticle editor would need:

1. A verified game draw/HUD call or a game-native reticle texture/material
   swap for the supported build, with entry-byte checks and a clean fallback
   when the pattern is missing or differs.
2. A reliable aimed state and fitted add-on optic check, plus the sight centre
   and scale for each optic.
3. Cleanup when the player stops aiming, removes the optic or fits iron sights,
   presses F8 off, reloads with F3, changes gun or shuts down.
4. Tests against a fake game image and a real Windows PC check.
