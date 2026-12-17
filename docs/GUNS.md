# The gun registry

`assets/guns/guns.json` lists every gun on Nate's list, puts each one in a class,
and says which parts that class takes. The legacy Lua mod (`main.lua`), the
native BBC-mods plugin and the editor (`tools/bolt-on-gui`) read the same
rules, so a part that fits a gun in one fits it in the other. `test-fit.js` and the Rust test
`the_mod_and_the_editor_agree_on_every_gun` check that.

## What is in it

63 guns. The list's heading says 64; the 64th entry has no name, so it is not
here and nothing was made up for it.

Each gun has an id, its name as written on the list (in plain ASCII), a class,
an optional list of parts it refuses on top of its class, and its measured
sound (`docs/GUIDE.md#sounds`), or `null` when neither recording had it.

`generic-pistol`, `generic-assault-rifle` and `generic-shotgun` are the list's
own entries "Pistol", "Assault Rifle" and "Shotgun". They get `generic-` ids so
that no gun id equals a family name (`pistol`, `rifle`, `shotgun`): a call with
a family name must keep answering for the family, exactly as before.

| class | guns | measured |
| --- | --- | --- |
| pistol | 10 | 8 |
| revolver | 5 | 5 |
| smg | 8 | 8 |
| assault-rifle | 12 | 11 |
| shotgun | 12 | 11 |
| sniper | 5 | 5 |
| machine-gun | 2 | 2 |
| launcher | 4 | 3 |
| thrown | 4 | 0 |
| stun | 1 | 1 |

## Which class takes which parts

This table is a judgement about what makes sense on each kind of gun. It is not
a fact read from the game. Two rules were given: a launcher takes no suppressor
and no muzzle part, and a revolver takes no magazine. The rest follows the
existing family rules where a class has a family.

| class | family | slots | refuses | stand-in model | why |
| --- | --- | --- | --- | --- | --- |
| pistol | pistol | muzzle, optic, magazine, ammo, charm, paint | `magazine.belt`, `optic.scope8x` | carbine | No barrel, rail or stock (the pistol family rule). No belt box and no 8x scope on a handgun. |
| revolver | pistol | optic, ammo, charm, paint | `optic.scope8x` | carbine | A cylinder, not a detachable magazine, so no magazine part. The cylinder gap vents gas, so no muzzle device. |
| smg | smg | all ten | `magazine.belt`, `optic.scope8x` | carbine | Every slot. No belt box and no 8x scope on a short pistol-calibre gun. |
| assault-rifle | rifle | all ten | nothing | rifle | Every slot and every part: the parts were designed on this class. |
| shotgun | shotgun | muzzle, optic, ammo, charm, paint | `muzzle.suppressor`, `muzzle.oilcan`, `optic.scope8x` | marksman | The shotgun family rule (no barrel, rail, magazine or stock part). No suppressor on a shot charge, no 8x scope. |
| sniper | sniper | all ten | `magazine.drum`, `magazine.belt` | marksman | Every slot. No drum or belt box on a precision rifle. |
| machine-gun | lmg | all ten | nothing | rifle | Every slot and every part. |
| launcher | none | optic, charm, paint | nothing | marksman | A sight and cosmetics only: no muzzle device, barrel, rail, magazine, stock or cartridge ammo on a launcher. |
| thrown | none | none | nothing | carbine | A grenade takes no parts. |
| stun | none | charm, paint | nothing | carbine | Cosmetics only: no muzzle, barrel, optic, rail, magazine, stock or ammo on a stun gun. |

"All ten" is muzzle, barrel, optic, underbarrel, laser, magazine, stock, ammo, charm
and paint. A class with a family can never take more than that family allows:
the family's own rules (fit lists and conflicts) still apply on top, and
`guns.js` refuses a registry where a class lists a slot its family does not
have.

A part that does not fit a gun is refused with the reason, in the same words in
Lua and JS:

- `muzzle.suppressor does not fit the Hauners H-AT (launcher): no muzzle slot`
- `optic.scope8x does not fit the Girardi ES9 (pistol): refused on this gun`
- or the family's own reason, `<id> does not fit a <family>`, when the family
  rule is the one that refuses.

A call with a family name (`BoltOn.fits(id, "rifle")`, `mod.fits(id, "rifle")`)
answers exactly as before, with the same words. `test-fit.js` checks that for
every part on every family.

## The stand-in models

No new gun models were made. The 3D editor shows the closest existing model
for the class (carbine, rifle or marksman, see the table), and says under the
gun list that it is a stand-in, not a model of that gun.

## Where the classes came from

The list gives names, not classes. The second sound round recorded each gun
with its class. The first round gave only per-class summary numbers, so the
class of each of its 25 guns was inferred: it is the grouping that gives back
round one's per-class medians exactly. The nine guns with no sound were placed
by their names. Any of these can be moved by editing `guns.json`.

## What is not done

- A share code does not carry the gun yet. A pasted build fits its parts to the
  gun family, and the guide says so. A saved build keeps its gun.
- The legacy Lua mod plays the same twelve shot files for every gun; the
  per-gun shot is made only in the editor (`docs/GUIDE.md#sounds`). The BBC-mods
  plugin instead ships recorded attachment variants for every supported gun and
  part, with Rust-filtered recipes only as the fallback when no gun matches.
  There is no shot event in the legacy loader, so `BoltOn.fire` still records
  the request and nothing is heard.
- The plugin matches the held gun at runtime to one of the 59 ids using the
  current weapon entity from `GetCurWpnEnt`, the gun's model key, exact game
  weapon hash or display name. A hand-written `gun = "<id>"` line still works
  as an override. Shared model keys are never guessed; when no match exists the
  mod falls back to the recipe WAVs. All 58 guns that support a sound-changing
  slot have recorded variants for every part in that slot.

## Changing the registry

Edit `assets/guns/guns.json`, then run `node tools/bolt-on-gui/embed.js`. It
checks the file, writes the class sound fallbacks back into it, and writes the
generated copies: the `GUNS` block in the legacy `main.lua` (its Lua has no JSON
reader) and the `#gun-registry` block in `tools/bolt-on-gui/index.html`. Then
run `node tools/bolt-on-gui/test-fit.js --write` to write `fit-fixture.json`
again, and rebuild the pages.
