# Shot sounds

`BoltOn.fire` asks `Larp.Audio` for one shot sound, chosen by the fitted muzzle
and barrel parts. `assets/sounds/index.json` lists the files and this table
says why each part picks its sound.

Nothing plays until the game gives the loader an audio hook: the loader's only
audio backend records the request and plays nothing, and the mod does not
pretend otherwise.

## Which sound a part picks

| Fitted part | Sound | Why |
|---|---|---|
| no muzzle part, `muzzle.none` | `shot.plain` | A bare barrel: the full report, with no part in the way. |
| `muzzle.flashhider` | `shot.plain` | A flash hider only moves the flash. It changes no gas, so the report stays plain. |
| `muzzle.suppressor` | `shot.suppressed` | The can holds the gas and lets it out slowly, so the report is duller and the room rings for longer. |
| `muzzle.oilcan` | `shot.suppressed` | A home-made can works the same way: the gas is held, so the shot is duller with a longer tail. |
| `muzzle.compensator` | `shot.compensated` | The ports throw gas up and sideways, so the report is sharper and dies away fast. |
| `muzzle.brake` | `shot.compensated` | A brake does the same with larger ports: a sharper crack and a short tail. |
| `barrel.long` (no muzzle part above it) | `shot.long-barrel` | A longer barrel burns more powder inside it and lets the gas out later, so the shot is deeper. |
| `barrel.short`, `barrel.heavy`, `barrel.light`, `barrel.none` | `shot.plain` | The index gives these barrels no sound of their own, so the plain shot stays. |

A muzzle part wins over the barrel. With a suppressor and a long barrel fitted
together, the shot is suppressed, because the can changes the report more than
the barrel does. The order is: suppressor or oil can, then compensator or brake,
then a long barrel, then plain.

## The files

Each case has three variants, and each shot asks for the next one, so a burst
of fire does not sound identical:

| Case | Files | Seconds | Shape |
|---|---|---|---|
| plain | `shot.plain.1.wav` to `shot.plain.3.wav` | 0.62 | the base report |
| suppressed | `shot.suppressed.1.wav` to `shot.suppressed.3.wav` | 0.95 | duller, longer tail |
| compensated | `shot.compensated.1.wav` to `shot.compensated.3.wav` | 0.50 | sharper, shorter tail |
| long barrel | `shot.long-barrel.1.wav` to `shot.long-barrel.3.wav` | 0.80 | deeper |

Every shot is three layers added together: a short mechanical click, a body of
filtered noise with a fast attack and a low thump, and a quiet room tail. Every
file is 44.1 kHz mono 16-bit PCM under 200 KB and ends on a fade.

`py -3 tools/make_sounds.py` writes the twelve files and `index.json`. The seeds
are fixed, so the same script gives the same bytes on every run.
`tests/sounds.rs` checks each file: a valid WAV, the listed size and length, the
three variants of a case differ, and the variants of a case have the same
length. It also measures the zero-crossing rate, so a duller, sharper or deeper
sound is measured and not just claimed.
