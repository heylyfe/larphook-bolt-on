# Bolt-On credits

Bolt-On is GPL-3.0-or-later. It is not affiliated with LarpCity.

## Laser unit and attachment models

The `laser.dbla` laser unit (offline model `assets/models/laser.dbla.glb`,
and the existing `underbarrel.laser` part it is derived from) is made from:

- **Steiner DBLA-II Tactical Laser** by **Igor Pakov**
- Licence: **CC-BY** (Creative Commons Attribution)
- Source: <https://sketchfab.com/models/709c964683e64c8ab70d861584edbbf7>
- Source file: `underbarrel__laser__709c964683e64c8ab70d861584edbbf7.glb`
- Changes: optimised derivative (transforms flattened, geometry
  welded/deduplicated and simplified, textures resized and recompressed);
  `laser.dbla.glb` is a further budget copy of that derivative. The model is
  the laser unit on the gun. The in-game beam and dot are spawned by the mod
  from game model entities, not from this Sketchfab model.

All 49 source models and 54 add-on parts, with author, licence, byte size,
source page and part mapping, are listed in
[`docs/ASSET-CREDITS.md`](docs/ASSET-CREDITS.md). That file is the full
attribution record for the attachment models; every shipped third-party model
is credited there. The CC-BY-SA `underbarrel.angled` part by Ilnar Akhmetov
remains CC-BY-SA.

## Sounds

Sound clips and filter recipes are credited in
[`docs/GUIDE.md`](docs/GUIDE.md#sounds) and [`sound-clips/SOUND-AUDIT.md`](sound-clips/SOUND-AUDIT.md).

## Software

- **BBC-mods** by fxceless, GPL-3.0-or-later:
  <https://github.com/fxceless/bbc-mods>. Checked RVAs, entry bytes,
  `CBaseModelInfo` layout, `CObject` calls and the WorldProbe constants.
  The release zip bundles the unmodified official loader archive
  `bbc-mods/bbc-mods-universal-0.7.46.zip` (v0.7.46, 35,086,559 bytes, sha256
  `af398e7d2b2f3f896dd21905b2cd726e43c301fc416b56530e9797609bd23f10`), with its
  GPL-3.0 licence text in `bbc-mods/LICENSE` and source note in
  `bbc-mods/NOTE.md`. The same file is uploaded as the separate release asset
  `bbc-mods-universal-0.7.46.zip`. The bundled loader and its mods are not
  modified by Bolt-On; `tools/install-mod.ps1` unpacks them without
  overwriting existing files unless `-ReplaceBbcMods` is passed.
- **RhaiHook** by itimoreo, GPL-3.0-or-later:
  <https://github.com/itimoreo/rhaihook>.
- Rust dependencies are listed in `Cargo.lock`; Node tools use only Node's
  standard library.
