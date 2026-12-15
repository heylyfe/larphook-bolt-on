# Gun sound clips — reports and recipes

This folder holds the gun sound work: the WAV clips and the paperwork.

On this branch (`shot-sound`) the WAVs are included at Nate's request so
the clips can be wired into the mod correctly. Layout matches the owner
PC folder `Documents\gun-sound-clips\` exactly:

- `*.wav` — 54 shot clips, one per real gun.
- `reloads\` — 53 reload clips (Coil Shocker has none) plus its report.
- `attachment_sounds\` — 428 generated variants (352 shot variants for
  44 guns, 76 magazine variants for 38 guns) plus its reports/scripts.

What is here:

- `REPORT-round1.md` — first Astra round: 25 guns measured from
  `SideArmSounds.mp4`, `WeaponSounds.mp4`, `PistolReloads.mp4`.
- `REPORT-round2.md` — second round: 29 more guns from the all-weapons
  video, plus shop stat cards transcribed from the stats video.
- `reloads-REPORT.md` — reload extraction: 53 of 54 guns, Coil Shocker
  has no distinct reload in the videos, 15 takes flagged partial/noisy.
- `attachment-sounds-REPORT.md` — layered variant measurements:
  44 guns x 8 shot variants (352 files), 10 guns skipped for poor bases.
- `extended-mag-REPORT.md` — magazine variants from the reload clips:
  38 extended-mag and 38 drum files, 15 poor reload takes skipped.
- `attachment-sounds-README.md` — the per-part recipes in simple words.
- `make-all-variants.ps1` and `magazines.py` — the regeneration scripts.
  They read a clips folder with this same layout (shot clips at the root,
  `reloads\` and `attachment_sounds\` beside them).

The BBC-mods plugin indexes these clips by gun id without reading their WAV
bytes at startup. When a fitted muzzle, barrel or magazine part changes the
sound, it plays the matching variant clip lazily and caches the bytes. A gun
with no fitted sound-changing part plays no mod sound; a gun or part with no
clip falls back to the recipe WAVs. The package and `tools/install-mod.ps1`
install these clips under `assets/` in this same layout. See
`docs/SOUNDS.md` for the fallback recipes and `docs/GUNS.md` for gun ids.
These reports remain the evidence for the measured numbers.
