# Game reload audio

53 of 54 names in the parent WAV set. Mono 44,100 Hz, signed 16-bit PCM. FFmpeg stereo downmix, no gain adjustment, normalization, fades or denoising. Each WAV verified against the corresponding decoded samples. Measurements and sampled frames only. No listening assessment. All clips contain the original background mix. Completeness and overlap flags are estimates.

## Missing

- Coil Shocker — sampled gameplay around 737–759 s shows repeated electrical effects and pauses. No separately identifiable reload animation with matching audio. No substitute used.

## Source review

LOOKATTHESEALLWEAPONS.mp4 supplied the selected takes. Captions were checked against parent names and earlier reports. Gameplay frames sampled twice per second. PistolReloads.mp4 shows nine cycles, with hard edits and loud transients close to boundaries. The longer gameplay offers more context for separating the takes. SideArmSounds.mp4 is a rapid shot montage. WeaponSounds.mp4 includes handling but has a higher background level and no clearer missing cycle in sampled frames. LOOK AT THIS_ALLGUNSTATS.mp4 decoded to all zero samples.

## Measurements

T uses a manually selected animation and waveform window. The threshold in PCM units is 2.8 times the 20th percentile of 10 ms absolute peaks, limited to 13–42% of the window peak. Keep up to 80 ms before the first crossing block and 100 ms after the last, bounded by the selected window. First transient is the first sample reaching that threshold relative to the WAV start. It can include background effects. Start is relative to decoded source audio. Peak uses 32768 as full scale.

Gun|Source|Start s|Length ms|Peak dBFS|First transient ms|Method / threshold|Notes
---|---|---:|---:|---:|---:|---|---
AdB FRA|LOOKATTHESEALLWEAPONS.mp4|109.770|2040|-5.35|84.5|T / 2301|Appears complete in sampled frames
AdB M350|LOOKATTHESEALLWEAPONS.mp4|1787.750|5070|-5.81|89.6|T / 2182|dirty, sustained background rises during cycle
AdB PD-90|LOOKATTHESEALLWEAPONS.mp4|292.640|2140|-4.66|84.4|T / 2492|Appears complete in sampled frames
BZI Vatra|LOOKATTHESEALLWEAPONS.mp4|231.950|1970|-5.76|86.6|T / 2196|Appears complete in sampled frames
Deever Tech DSG|LOOKATTHESEALLWEAPONS.mp4|357.880|1980|-7.22|87.8|T / 1854|Appears complete in sampled frames
Deever Tech GLR40|LOOKATTHESEALLWEAPONS.mp4|665.350|7170|-4.06|82.4|T / 2670|dirty, residual effect at start and nearby next event
Duke 1922|LOOKATTHESEALLWEAPONS.mp4|793.120|1620|-9.00|86.6|T / 2232|partial, final decay close to next event
Duke 556|LOOKATTHESEALLWEAPONS.mp4|44.690|2370|-6.25|45.9|T / 2075|Appears complete in sampled frames
Duke Mustang .357|LOOKATTHESEALLWEAPONS.mp4|1087.000|2580|-5.26|82.7|T / 2325|Appears complete in sampled frames
Fairview FF-50|LOOKATTHESEALLWEAPONS.mp4|1577.640|2740|-5.81|84.1|T / 2183|Appears complete in sampled frames
Fairview FF-SR|LOOKATTHESEALLWEAPONS.mp4|1522.290|1200|-7.76|89.0|T / 1744|Appears complete in sampled frames
Fairview Kalinga .50|LOOKATTHESEALLWEAPONS.mp4|907.590|1970|-8.73|80.5|T / 1560|partial, next event limits tail
Fortune & Son Gorse 425|LOOKATTHESEALLWEAPONS.mp4|1210.310|3240|-5.42|80.9|T / 2283|dirty, prior effect tail near start
Fortune & Son Laird 350|LOOKATTHESEALLWEAPONS.mp4|1630.690|4330|-5.02|84.0|T / 2389|dirty, repeated sounds and handling overlap
Fortune & Son Moreland 850|LOOKATTHESEALLWEAPONS.mp4|1154.960|2040|-7.95|80.2|T / 1707|Appears complete in sampled frames
Girardi AZ1200|LOOKATTHESEALLWEAPONS.mp4|1397.240|3550|-4.66|86.1|T / 2491|Appears complete in sampled frames
Girardi ES18|LOOKATTHESEALLWEAPONS.mp4|958.780|2200|-9.17|81.1|T / 1482|Appears complete in sampled frames
Girardi ES9|LOOKATTHESEALLWEAPONS.mp4|866.890|1920|-7.82|2.0|T / 1730|partial, early movement difficult to separate from previous burst
Girardi Super400|LOOKATTHESEALLWEAPONS.mp4|1264.620|4460|-6.49|87.8|T / 2968|dirty, raised background under repeated sounds
Girardi Verro|LOOKATTHESEALLWEAPONS.mp4|1496.140|3570|-7.15|81.2|T / 2218|Appears complete in sampled frames
Goodwin Comshot 12|LOOKATTHESEALLWEAPONS.mp4|1334.680|4830|-7.16|82.4|T / 2708|dirty, sustained noise obscures final decay
Goodwin LMG 6|LOOKATTHESEALLWEAPONS.mp4|1733.950|4970|-4.77|88.1|T / 2461|Appears complete in sampled frames
Hauners H-AT|LOOKATTHESEALLWEAPONS.mp4|646.340|2050|-7.21|87.3|T / 1858|partial/dirty, effect tail masks early movement
Hawk & Little .38|LOOKATTHESEALLWEAPONS.mp4|1026.900|1470|-4.98|87.5|T / 2800|Appears complete in sampled frames
Hawk & Little Mediator|LOOKATTHESEALLWEAPONS.mp4|521.360|2130|-6.84|20.4|T / 1938|Appears complete in sampled frames
Hawk & Little Morgan|LOOKATTHESEALLWEAPONS.mp4|1117.790|3470|-5.13|84.1|T / 2360|Appears complete in sampled frames
Hillinger Boomer|LOOKATTHESEALLWEAPONS.mp4|709.970|2310|-10.68|3.7|T / 1812|partial/dirty, overlapping impact masks start
Hillinger Heathen|LOOKATTHESEALLWEAPONS.mp4|78.790|2370|-4.57|88.3|T / 2516|Appears complete in sampled frames
Hillinger M306 TMR|LOOKATTHESEALLWEAPONS.mp4|482.370|1580|-4.90|81.0|T / 2422|Appears complete in sampled frames
Hillinger M306|LOOKATTHESEALLWEAPONS.mp4|615.440|1420|-4.26|85.0|T / 2609|Appears complete in sampled frames
Klose K17 MCD|LOOKATTHESEALLWEAPONS.mp4|933.950|1780|-9.59|86.3|T / 1462|Appears complete in sampled frames
Klose K17|LOOKATTHESEALLWEAPONS.mp4|812.110|1750|-6.18|5.9|T / 2091|dirty, nearby opening transient
Kozlov Hind|LOOKATTHESEALLWEAPONS.mp4|140.980|1730|-6.85|82.1|T / 1937|Appears complete in sampled frames
Kozlov KVGA-12|LOOKATTHESEALLWEAPONS.mp4|1362.680|1080|-6.80|88.1|T / 1948|Appears complete in sampled frames
Kozlov KZ-59|LOOKATTHESEALLWEAPONS.mp4|13.350|1650|-4.68|81.6|T / 2487|Appears complete in sampled frames
Mason & Keen Longshot|LOOKATTHESEALLWEAPONS.mp4|1295.140|1960|-7.66|84.1|T / 1764|Appears complete in sampled frames
Mason & Keen Shortstraw|LOOKATTHESEALLWEAPONS.mp4|1453.870|1980|-7.33|80.4|T / 1833|Appears complete in sampled frames
Schlamm DRX|LOOKATTHESEALLWEAPONS.mp4|875.880|2320|-7.77|35.3|T / 2233|partial, next event limits tail
Schlamm DW-9|LOOKATTHESEALLWEAPONS.mp4|203.970|1780|-4.42|81.5|T / 2562|Appears complete in sampled frames
Scorpio Akulus|LOOKATTHESEALLWEAPONS.mp4|1056.570|2570|-6.10|82.2|T / 2110|Appears complete in sampled frames
Scorpio Nipper .38|LOOKATTHESEALLWEAPONS.mp4|766.900|2620|-7.54|81.6|T / 1789|Appears complete in sampled frames
Shrewsbury Drifter|LOOKATTHESEALLWEAPONS.mp4|1220.260|1970|-7.23|87.1|T / 1853|Appears complete in sampled frames
Shrewsbury Hobo|LOOKATTHESEALLWEAPONS.mp4|1421.290|2360|-7.46|86.6|T / 1804|Appears complete in sampled frames
Shrewsbury SM-69|LOOKATTHESEALLWEAPONS.mp4|1601.870|3140|-6.73|19.6|T / 1964|Appears complete in sampled frames
Shrewsbury SMS-01|LOOKATTHESEALLWEAPONS.mp4|1680.940|2090|-6.38|83.1|T / 2043|partial, weak opening movement
Vom Feuer VF-G1|LOOKATTHESEALLWEAPONS.mp4|172.760|2040|-7.03|85.5|T / 1897|Appears complete in sampled frames
Vom Feuer VF5C|LOOKATTHESEALLWEAPONS.mp4|324.520|2430|-5.61|82.7|T / 2232|Appears complete in sampled frames
Vom Feuer VF5|LOOKATTHESEALLWEAPONS.mp4|260.910|1690|-6.38|87.7|T / 2043|Appears complete in sampled frames
Wortham W-10|LOOKATTHESEALLWEAPONS.mp4|414.480|2010|-6.54|85.9|T / 2007|Appears complete in sampled frames
Wortham W-14|LOOKATTHESEALLWEAPONS.mp4|558.750|1550|-5.76|82.9|T / 2196|Appears complete in sampled frames
Wortham W-22|LOOKATTHESEALLWEAPONS.mp4|445.020|1630|-6.12|89.3|T / 2105|Appears complete in sampled frames
Wortham WCR1|LOOKATTHESEALLWEAPONS.mp4|996.410|2460|-9.48|82.4|T / 1783|dirty, faint first movement against background
Zhang Wu Type 9|LOOKATTHESEALLWEAPONS.mp4|385.710|1780|-4.67|85.9|T / 2487|Appears complete in sampled frames
