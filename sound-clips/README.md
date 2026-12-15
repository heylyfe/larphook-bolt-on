# Gun sound clips — reports and recipes

This folder holds the paperwork for the gun sound work. The WAV clips
themselves are **not** in this repo: they are sounds taken from Nate's own
game videos, and the project rule is no game sounds in either repo. The
clips live on the owner PC in `Documents\gun-sound-clips\` (54 shot clips,
53 reloads, and the generated `attachment_sounds\` variants).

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
  They read the local clips folder, so they only run on a PC that has it.

The shipped mod does not use these clips directly. Editor and mod sounds
are synthesised in-page from the measured numbers in
`assets/guns/guns.json` (see `docs/SOUNDS.md` and `docs/GUNS.md`). These
reports are the evidence those numbers came from.
