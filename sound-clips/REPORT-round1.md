# LarpCity game audio
25 distinct caption matches out of 63 listed (heading says 64). 38 missing. All three files are AAC-LC stereo at 44.1 kHz.

- PistolReloads.mp4 — 18.11 s, 128 kb/s. Reload montage only. Klose K17, Duke 1922, Fairview Kalinga .50, Schlamm DRX, Scorpio Nipper .38, Klose K17 MCD, Zhang Wu Type 9, Wortham W-10, Deever Tech DSG.
- S = SideArmSounds.mp4 — 22.71 s, 128 kb/s. All 14 S rows below.
- W = WeaponSounds.mp4 — 295.85 s, 127 kb/s. All 11 W rows plus Scorpio Nipper .38, Klose K17, Duke 1922 and the caption Donnie's H&L .38 (possible Hawk & Little .38 duplicate, excluded from count independently).

## No matching caption
- Pistols — Arras Flasher, Girardi ES18, Pistol
- Revolvers — none missing
- SMGs — AdB PD-90, BZI Vatra, Schlamm DW-9, Vom Feuer VF5, Vom Feuer VF5C
- Assault rifles — AdB FRA, Assault Rifle, Hillinger Heathen, Hillinger M306 TMR, Kozlov Hind, Vom Feuer VF-G1, Wortham W-22
- Shotguns — Girardi AZ1200, Girardi Super400, Girardi Verro, Goodwin Comshot 12, Kozlov KVGA-12, Mason & Keen Longshot, Mason & Keen Shortstraw, Shotgun
- Sniper rifles — Fairview FF-50, Fairview FF-SR, Shrewsbury SM-69, Shrewsbury SMS-01
- Machine guns — AdB M350, Goodwin LMG 6
- Launchers — Arras Bullhead, Deever Tech GLR40, Hauners H-AT, Hillinger Boomer
- Thrown — Flash, Frag, Molotov, Sticky Bomb
- Stun gun — Coil Shocker

## Measurements
Caption samples and waveform peaks, no listening judgement. S preferred for duplicates. First separable attack selected manually, skipping cuts and handling sounds. * indicates a burst excerpt with a truncated tail, not an isolated single. Mixed game ambience remains. WAVs are mono PCM16, 44100 Hz, no gain change. Offsets are seconds from file start. House script uses 5% peak onset inside selected region, 1024-sample Hann FFT, non-DC power percentages and energy centroid. Decay is the first 5 ms block at or below 10% peak after the maximum, timed from clip onset. > means no crossing observed. Peak is digital dBFS.

Source|Caption|Start s|Length ms|−20 ms|Peak dBFS|20–200 Hz %|200–1000 Hz %|1–4 kHz %|4+ kHz %|Centroid Hz
---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:
S|Scorpio Akulus|0.18878|461|334|-6.03|2.18|2.85|7.78|87.19|7520
S|Hawk & Little .38|2.02281|527|354|-2.46|0.31|3.20|15.24|81.24|7069
S|Klose K17|3.48345|387|244|-5.07|71.77|20.31|4.39|3.53|550
S|Hawk & Little Morgan|5.35780|572|344|-6.16|0.06|1.19|12.94|85.80|7309
S|Wortham W-10 *|6.96739|63|>60|-8.42|17.90|68.37|7.94|5.80|856
S|Duke 1922|8.72787|242|>239|-4.88|37.54|39.79|15.68|6.99|1000
S|Fairview Kalinga .50|10.29957|500|274|-4.02|95.86|3.42|0.45|0.27|126
S|Schlamm DRX|11.74980|240|>239|-3.51|15.29|58.29|14.13|12.29|1334
S|Scorpio Nipper .38|13.13839|202|180|-2.32|66.77|23.82|6.88|2.54|497
S|Wortham WCR1|14.39753|552|274|-3.87|4.05|48.48|26.78|20.68|2395
S|Klose K17 MCD *|16.30145|54|>50|-6.87|46.81|33.10|12.33|7.76|1025
S|Zhang Wu Type 9 *|17.85658|75|>75|-3.44|48.23|27.31|11.41|13.04|1372
S|Duke Mustang .357|18.97902|461|329|-4.81|1.01|36.94|35.02|27.04|2893
S|Deever Tech DSG|20.85268|437|229|-3.68|0.24|13.83|47.38|38.56|3889
W|Duke 556 *|3.28116|114|>110|-2.54|29.79|48.51|12.69|9.01|1159
W|Kozlov KZ-59 *|22.70435|141|>140|-1.61|37.24|41.29|14.33|7.14|983
W|Fortune & Son Moreland 850|43.06111|509|374|-3.28|25.73|43.03|22.09|9.15|1272
W|Shrewsbury Drifter|66.13701|533|354|-3.11|51.29|29.85|14.31|4.55|731
W|Fortune & Son Gorse 425|82.36948|521|444|-2.49|27.55|32.15|29.09|11.21|1572
W|Shrewsbury Hobo|100.70662|783|404|-3.14|52.60|26.59|15.20|5.60|787
W|Hawk & Little Mediator|115.10000|740|264|-2.34|10.54|35.72|25.14|28.59|3269
W|Wortham W-14|134.83939|641|135|-2.35|72.27|18.17|7.82|1.73|408
W|Hillinger M306|159.56449|666|284|-2.41|65.32|23.60|6.26|4.83|743
W|Fortune & Son Laird 350|182.79277|757|294|-1.66|72.27|17.73|4.79|5.22|646
W|Girardi ES9|260.30066|739|254|-3.62|8.25|43.78|14.01|33.96|2899

## Attachment comparison
No verified paired captions for a plain and modified version in sampled frames. No defensible numerical deltas. K17 MCD has its own list entry. Differences between compilations cannot isolate an attachment effect.

## Mix recipe
Use the measured opening band shares as approximate EQ targets. Body combines the two bands below 1 kHz, crack combines both above. Tail target is median observed −20 dB crossing, excluding censored clips. Burst cuts limit tail estimates. No evidence for missing classes.

- Revolvers — 5% body, 95% crack, 334 ms decay.
- Pistols — 80% body, 20% crack, 249 ms decay.
- SMGs — 76% body, 24% crack, 229 ms decay.
- Assault rifles — 79% body, 21% crack, 264 ms decay.
- Shotguns — 74% body, 26% crack, 389 ms decay.
- Sniper rifle — 90% body, 10% crack, 294 ms decay.

Creative game mix options only. For a suppressor preset, reduce crack and shorten the reverb send. For a long-barrel preset, retain the base mix pending a labelled comparison.
