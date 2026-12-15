# Bolt-On audio measurements

54 original sizes and modification times unchanged. 10 excluded. 352 variants. No listening test.
{'base': 44, 'suppressor': 44, 'oilcan': 44, 'brake': 44, 'compensator': 44, 'flashhider': 44, 'long-barrel': 44, 'short-barrel': 44, 'match-barrel': 44}

See EXTENDED-MAG-REPORT.md for separate reload measurements.

Suppressor **muffled**, oilcan **tinny**, flashhider **bright**. Median centroids and corresponding median share above 4.5 kHz follow.
- suppressor 198 Hz, 0.12%
- oilcan 456 Hz, 0.08%
- flashhider 1065 Hz, 7.87%

Maximum absolute output mean 8.37e-06. D95 is time to 95% cumulative energy. FFmpeg EBU R128 uses trailing silence to 400 ms for short measurements only. Peak and true peak in dBFS and dBTP.

## Input audit
Last 20 ms RMS relative to peak. Reject above -16 dB, runs of three rail samples, centroid below 350 Hz or flagged isolation/cut problems. These are noise and muffling proxies. Round-two replacements used for Duke 556 and Kozlov KZ-59.

Source | Hz | End dB | Decision
---|---|---|---
AdB FRA | 1636 | -49.2 | pass
AdB M350 | 1088 | -48.1 | pass
AdB PD-90 | 1964 | -47.2 | pass
BZI Vatra | 1829 | -41.3 | pass
Coil Shocker | 7136 | -35.4 | uncertain effect isolation (round two)
Deever Tech DSG | 1753 | -38.8 | pass
Deever Tech GLR40 | 1418 | -24.4 | uncertain effect isolation (round two)
Duke 1922 | 582 | -20.7 | censored decay at cut
Duke 556 | 829 | -48.4 | pass
Duke Mustang .357 | 824 | -12.7 | high residual tail
Fairview FF-50 | 676 | -34.0 | pass
Fairview FF-SR | 548 | -37.1 | pass
Fairview Kalinga .50 | 542 | -38.1 | pass
Fortune & Son Gorse 425 | 949 | -29.5 | pass
Fortune & Son Laird 350 | 786 | -35.2 | pass
Fortune & Son Moreland 850 | 1062 | -27.1 | pass
Girardi AZ1200 | 468 | -40.2 | pass
Girardi ES18 | 1103 | -41.7 | pass
Girardi ES9 | 750 | -32.7 | pass
Girardi Super400 | 600 | -33.1 | pass
Girardi Verro | 568 | -29.3 | pass
Goodwin Comshot 12 | 561 | -37.8 | pass
Goodwin LMG 6 | 1260 | -43.6 | pass
Hauners H-AT | 1415 | -38.1 | uncertain effect isolation (round two)
Hawk & Little .38 | 785 | -32.9 | pass
Hawk & Little Mediator | 1312 | -33.9 | pass
Hawk & Little Morgan | 630 | -40.0 | pass
Hillinger Boomer | 1333 | -43.2 | uncertain effect isolation (round two)
Hillinger Heathen | 1370 | -38.2 | pass
Hillinger M306 TMR | 981 | -40.5 | pass
Hillinger M306 | 874 | -29.5 | pass
Klose K17 MCD | 1345 | -15.4 | truncated burst, high residual tail
Klose K17 | 661 | -37.1 | pass
Kozlov Hind | 1344 | -45.3 | pass
Kozlov KVGA-12 | 528 | -41.9 | pass
Kozlov KZ-59 | 1429 | -42.7 | pass
Mason & Keen Longshot | 678 | -41.8 | pass
Mason & Keen Shortstraw | 667 | -43.0 | pass
Schlamm DRX | 647 | -25.5 | censored decay at cut
Schlamm DW-9 | 1444 | -40.1 | pass
Scorpio Akulus | 589 | -32.7 | pass
Scorpio Nipper .38 | 520 | -30.5 | pass
Shrewsbury Drifter | 736 | -28.2 | pass
Shrewsbury Hobo | 650 | -28.4 | pass
Shrewsbury SM-69 | 1349 | -37.4 | pass
Shrewsbury SMS-01 | 1329 | -28.9 | pass
Vom Feuer VF-G1 | 996 | -43.6 | pass
Vom Feuer VF5 | 1901 | -46.8 | pass
Vom Feuer VF5C | 2171 | -46.2 | pass
Wortham W-10 | 1113 | -17.2 | truncated burst
Wortham W-14 | 640 | -37.9 | pass
Wortham W-22 | 917 | -34.2 | pass
Wortham WCR1 | 899 | -38.9 | pass
Zhang Wu Type 9 | 2062 | -16.8 | truncated burst

## Strongest separation
- Mason & Keen Longshot / compensator (19.19 times threshold). Check crack duration in a listening pass.
- Scorpio Akulus / compensator (16.88 times threshold). Check crack duration in a listening pass.
- Girardi ES9 / compensator (15.57 times threshold). Check crack duration in a listening pass.
- Hawk & Little Mediator / compensator (15.51 times threshold). Check crack duration in a listening pass.
- Girardi Super400 / compensator (15.28 times threshold). Check crack duration in a listening pass.

## Weakest separation
- Scorpio Akulus / suppressor (1.13 times threshold). Check tick balance in a listening pass.
- Scorpio Akulus / oilcan (1.13 times threshold). Check ring decay in a listening pass.
- Scorpio Akulus / long-barrel (1.13 times threshold). Check bass sustain in a listening pass.

## Dropped renders
None

## Measurements

Source | Part | Frames / ms | Peak | True peak | LUFS | Hz | Absolute mean | D95 ms | Python chain
---|---|---|---|---|---|---|---|---|---
AdB FRA | base | 27838 / 579.96 | -2.29 | -2.2 | -24.3 | 1636.2 | 3.35e-04 | 109.2 | resampled reference
AdB FRA | suppressor | 27838 / 579.96 | -12.64 | -12.6 | -33.3 | 253.3 | 2.63e-06 | 100.0 | 700 Hz lowpass + tick + hiss
AdB FRA | oilcan | 27838 / 579.96 | -8.54 | -8.5 | -30.3 | 720.6 | 8.55e-08 | 116.0 | lowpass + tick + 1260 Hz ring + taps
AdB FRA | brake | 27838 / 579.96 | -1.34 | -1.3 | -19.8 | 2455.4 | 1.69e-06 | 110.9 | 120 Hz highpass + tick + crack + slap
AdB FRA | compensator | 27838 / 579.96 | -1.16 | -0.7 | -22.0 | 3338.4 | 4.25e-06 | 35.7 | 200 Hz highpass + tick + short crack
AdB FRA | flashhider | 27838 / 579.96 | -2.14 | -1.7 | -24.3 | 1923.6 | 6.80e-08 | 108.6 | treble lift + tick + air
AdB FRA | long-barrel | 27838 / 579.96 | -1.16 | -1.2 | -22.7 | 296.3 | 8.77e-09 | 137.6 | 96% pitch + tick + bass echo
AdB FRA | short-barrel | 27838 / 579.96 | -1.54 | -0.8 | -20.9 | 2683.0 | 3.24e-06 | 78.9 | low trim + tick + snap
AdB FRA | match-barrel | 27838 / 579.96 | -2.24 | -2.2 | -24.3 | 1745.3 | 8.15e-07 | 107.4 | early fade + tick + shelf
AdB M350 | base | 23106 / 481.38 | -2.38 | -2.4 | -21.1 | 1088.0 | 2.34e-04 | 140.9 | resampled reference
AdB M350 | suppressor | 23106 / 481.38 | -11.33 | -11.3 | -30.1 | 220.5 | 3.80e-07 | 128.1 | 700 Hz lowpass + tick + hiss
AdB M350 | oilcan | 23106 / 481.38 | -9.13 | -9.1 | -27.1 | 503.8 | 3.30e-08 | 140.3 | lowpass + tick + 1260 Hz ring + taps
AdB M350 | brake | 23106 / 481.38 | -1.16 | -1.1 | -16.6 | 1821.5 | 5.44e-07 | 155.1 | 120 Hz highpass + tick + crack + slap
AdB M350 | compensator | 23106 / 481.38 | -1.56 | -0.6 | -18.7 | 3062.7 | 6.43e-06 | 39.7 | 200 Hz highpass + tick + short crack
AdB M350 | flashhider | 23106 / 481.38 | -2.64 | -2.3 | -21.1 | 1339.4 | 5.28e-09 | 139.4 | treble lift + tick + air
AdB M350 | long-barrel | 23106 / 481.38 | -2.13 | -2.1 | -19.4 | 254.0 | 6.60e-08 | 170.9 | 96% pitch + tick + bass echo
AdB M350 | short-barrel | 23106 / 481.38 | -1.56 | -0.9 | -17.8 | 1864.7 | 1.22e-06 | 100.0 | low trim + tick + snap
AdB M350 | match-barrel | 23106 / 481.38 | -2.54 | -2.4 | -21.1 | 1156.3 | 5.90e-07 | 134.9 | early fade + tick + shelf
AdB PD-90 | base | 28866 / 601.38 | -1.98 | -2.0 | -25.0 | 1964.2 | 3.01e-05 | 107.4 | resampled reference
AdB PD-90 | suppressor | 28866 / 601.38 | -13.44 | -13.4 | -34.0 | 224.8 | 2.08e-06 | 108.3 | 700 Hz lowpass + tick + hiss
AdB PD-90 | oilcan | 28866 / 601.38 | -11.04 | -11.0 | -31.0 | 495.3 | 6.89e-07 | 111.4 | lowpass + tick + 1260 Hz ring + taps
AdB PD-90 | brake | 28866 / 601.38 | -1.16 | -1.0 | -20.5 | 2773.0 | 5.07e-07 | 110.7 | 120 Hz highpass + tick + crack + slap
AdB PD-90 | compensator | 28866 / 601.38 | -1.16 | -1.1 | -22.6 | 3536.7 | 7.16e-07 | 37.5 | 200 Hz highpass + tick + short crack
AdB PD-90 | flashhider | 28866 / 601.38 | -1.64 | -1.6 | -25.0 | 2237.3 | 2.22e-08 | 107.1 | treble lift + tick + air
AdB PD-90 | long-barrel | 28866 / 601.38 | -1.16 | -1.1 | -23.3 | 316.7 | 3.70e-08 | 156.4 | 96% pitch + tick + bass echo
AdB PD-90 | short-barrel | 28866 / 601.38 | -1.16 | -0.9 | -21.6 | 3385.2 | 2.65e-06 | 71.8 | low trim + tick + snap
AdB PD-90 | match-barrel | 28866 / 601.38 | -1.94 | -1.9 | -24.9 | 2069.7 | 3.09e-06 | 106.2 | early fade + tick + shelf
BZI Vatra | base | 28753 / 599.02 | -5.05 | -4.9 | -25.0 | 1829.3 | 1.07e-04 | 143.7 | resampled reference
BZI Vatra | suppressor | 28753 / 599.02 | -10.84 | -10.8 | -34.0 | 225.1 | 2.50e-06 | 122.1 | 700 Hz lowpass + tick + hiss
BZI Vatra | oilcan | 28753 / 599.02 | -9.54 | -9.5 | -31.0 | 642.0 | 9.99e-07 | 128.3 | lowpass + tick + 1260 Hz ring + taps
BZI Vatra | brake | 28753 / 599.02 | -2.74 | -2.4 | -20.5 | 2463.8 | 2.46e-06 | 160.1 | 120 Hz highpass + tick + crack + slap
BZI Vatra | compensator | 28753 / 599.02 | -1.16 | -0.6 | -22.6 | 2937.1 | 4.57e-06 | 41.1 | 200 Hz highpass + tick + short crack
BZI Vatra | flashhider | 28753 / 599.02 | -4.34 | -3.9 | -25.0 | 2100.9 | 1.03e-07 | 148.4 | treble lift + tick + air
BZI Vatra | long-barrel | 28753 / 599.02 | -2.84 | -2.8 | -23.3 | 439.4 | 8.49e-09 | 142.5 | 96% pitch + tick + bass echo
BZI Vatra | short-barrel | 28753 / 599.02 | -1.94 | -1.3 | -21.7 | 2271.7 | 6.64e-07 | 95.1 | low trim + tick + snap
BZI Vatra | match-barrel | 28753 / 599.02 | -4.34 | -3.8 | -25.0 | 1929.7 | 1.23e-06 | 137.5 | early fade + tick + shelf
Deever Tech DSG | base | 20992 / 437.33 | -3.58 | -3.6 | -20.6 | 1753.2 | 9.56e-04 | 189.2 | resampled reference
Deever Tech DSG | suppressor | 20992 / 437.33 | -10.35 | -10.4 | -29.6 | 232.3 | 6.95e-07 | 156.8 | 700 Hz lowpass + tick + hiss
Deever Tech DSG | oilcan | 20992 / 437.33 | -9.15 | -9.2 | -26.6 | 568.4 | 5.23e-08 | 174.0 | lowpass + tick + 1260 Hz ring + taps
Deever Tech DSG | brake | 20992 / 437.33 | -2.44 | -2.4 | -16.1 | 2653.6 | 1.74e-06 | 188.9 | 120 Hz highpass + tick + crack + slap
Deever Tech DSG | compensator | 20992 / 437.33 | -1.16 | -0.6 | -18.2 | 3541.6 | 2.58e-06 | 51.0 | 200 Hz highpass + tick + short crack
Deever Tech DSG | flashhider | 20992 / 437.33 | -3.35 | -3.3 | -20.6 | 2025.4 | 4.94e-08 | 189.6 | treble lift + tick + air
Deever Tech DSG | long-barrel | 20992 / 437.33 | -1.57 | -1.6 | -18.9 | 372.8 | 3.49e-08 | 191.4 | 96% pitch + tick + bass echo
Deever Tech DSG | short-barrel | 20992 / 437.33 | -1.16 | -0.7 | -17.3 | 2472.4 | 5.13e-07 | 140.8 | low trim + tick + snap
Deever Tech DSG | match-barrel | 20992 / 437.33 | -3.35 | -3.3 | -20.6 | 1844.9 | 2.50e-06 | 181.5 | early fade + tick + shelf
Duke 556 | base | 27505 / 573.02 | -2.35 | -2.1 | -25.5 | 828.9 | 1.81e-04 | 108.5 | resampled reference
Duke 556 | suppressor | 27505 / 573.02 | -13.14 | -13.1 | -34.5 | 143.4 | 4.32e-06 | 95.6 | 700 Hz lowpass + tick + hiss
Duke 556 | oilcan | 27505 / 573.02 | -11.24 | -11.2 | -31.5 | 429.4 | 1.22e-06 | 117.8 | lowpass + tick + 1260 Hz ring + taps
Duke 556 | brake | 27505 / 573.02 | -1.16 | -1.1 | -21.0 | 1989.7 | 2.29e-06 | 133.0 | 120 Hz highpass + tick + crack + slap
Duke 556 | compensator | 27505 / 573.02 | -1.16 | -1.1 | -23.1 | 3227.1 | 4.68e-07 | 25.2 | 200 Hz highpass + tick + short crack
Duke 556 | flashhider | 27505 / 573.02 | -2.74 | -2.5 | -25.5 | 1049.0 | 2.44e-08 | 107.5 | treble lift + tick + air
Duke 556 | long-barrel | 27505 / 573.02 | -1.94 | -1.9 | -23.7 | 157.3 | 6.66e-08 | 126.8 | 96% pitch + tick + bass echo
Duke 556 | short-barrel | 27505 / 573.02 | -1.16 | -0.7 | -22.1 | 1881.9 | 3.23e-06 | 72.0 | low trim + tick + snap
Duke 556 | match-barrel | 27505 / 573.02 | -3.04 | -2.8 | -25.5 | 877.0 | 4.06e-06 | 101.8 | early fade + tick + shelf
Fairview FF-50 | base | 28589 / 595.60 | -1.03 | -1.0 | -19.7 | 676.2 | 7.02e-04 | 331.5 | resampled reference
Fairview FF-50 | suppressor | 28589 / 595.60 | -10.53 | -10.5 | -28.7 | 187.5 | 4.18e-06 | 200.9 | 700 Hz lowpass + tick + hiss
Fairview FF-50 | oilcan | 28589 / 595.60 | -7.33 | -7.3 | -25.7 | 387.1 | 2.13e-09 | 282.4 | lowpass + tick + 1260 Hz ring + taps
Fairview FF-50 | brake | 28589 / 595.60 | -1.16 | -0.8 | -15.2 | 1297.8 | 1.60e-06 | 281.4 | 120 Hz highpass + tick + crack + slap
Fairview FF-50 | compensator | 28589 / 595.60 | -1.46 | -0.9 | -17.4 | 2251.6 | 2.95e-06 | 54.6 | 200 Hz highpass + tick + short crack
Fairview FF-50 | flashhider | 28589 / 595.60 | -1.16 | -0.8 | -19.7 | 917.3 | 5.66e-08 | 330.1 | treble lift + tick + air
Fairview FF-50 | long-barrel | 28589 / 595.60 | -1.95 | -2.0 | -17.9 | 202.1 | 8.54e-09 | 377.5 | 96% pitch + tick + bass echo
Fairview FF-50 | short-barrel | 28589 / 595.60 | -2.56 | -0.7 | -16.3 | 1590.1 | 8.58e-07 | 161.7 | low trim + tick + snap
Fairview FF-50 | match-barrel | 28589 / 595.60 | -1.16 | -1.0 | -19.7 | 729.3 | 3.03e-06 | 242.5 | early fade + tick + shelf
Fairview FF-SR | base | 34066 / 709.71 | -2.90 | -2.9 | -25.6 | 547.8 | 1.06e-03 | 286.8 | resampled reference
Fairview FF-SR | suppressor | 34066 / 709.71 | -13.15 | -13.1 | -34.6 | 213.2 | 2.91e-06 | 149.0 | 700 Hz lowpass + tick + hiss
Fairview FF-SR | oilcan | 34066 / 709.71 | -9.65 | -9.6 | -31.6 | 532.7 | 5.68e-07 | 215.4 | lowpass + tick + 1260 Hz ring + taps
Fairview FF-SR | brake | 34066 / 709.71 | -1.43 | -1.4 | -21.1 | 1169.3 | 2.74e-06 | 270.9 | 120 Hz highpass + tick + crack + slap
Fairview FF-SR | compensator | 34066 / 709.71 | -1.16 | -1.0 | -23.2 | 2746.3 | 2.31e-07 | 43.5 | 200 Hz highpass + tick + short crack
Fairview FF-SR | flashhider | 34066 / 709.71 | -2.85 | -2.8 | -25.6 | 723.5 | 9.59e-08 | 285.5 | treble lift + tick + air
Fairview FF-SR | long-barrel | 34066 / 709.71 | -2.71 | -2.7 | -23.9 | 202.8 | 1.10e-07 | 269.4 | 96% pitch + tick + bass echo
Fairview FF-SR | short-barrel | 34066 / 709.71 | -1.16 | -1.0 | -22.2 | 1777.2 | 1.23e-06 | 106.3 | low trim + tick + snap
Fairview FF-SR | match-barrel | 34066 / 709.71 | -3.45 | -3.4 | -25.6 | 561.3 | 3.64e-06 | 217.0 | early fade + tick + shelf
Fairview Kalinga .50 | base | 24021 / 500.44 | -4.03 | -4.0 | -21.5 | 541.9 | 1.30e-03 | 178.1 | resampled reference
Fairview Kalinga .50 | suppressor | 24021 / 500.44 | -10.75 | -10.7 | -30.5 | 164.4 | 2.26e-06 | 148.8 | 700 Hz lowpass + tick + hiss
Fairview Kalinga .50 | oilcan | 24021 / 500.44 | -7.16 | -7.2 | -27.5 | 416.9 | 9.78e-08 | 167.9 | lowpass + tick + 1260 Hz ring + taps
Fairview Kalinga .50 | brake | 24021 / 500.44 | -1.43 | -1.3 | -17.0 | 1293.8 | 1.88e-06 | 210.1 | 120 Hz highpass + tick + crack + slap
Fairview Kalinga .50 | compensator | 24021 / 500.44 | -1.46 | -0.9 | -19.2 | 2309.9 | 3.39e-06 | 70.8 | 200 Hz highpass + tick + short crack
Fairview Kalinga .50 | flashhider | 24021 / 500.44 | -3.42 | -3.4 | -21.5 | 730.0 | 6.35e-09 | 176.5 | treble lift + tick + air
Fairview Kalinga .50 | long-barrel | 24021 / 500.44 | -2.11 | -2.1 | -19.8 | 178.8 | 5.34e-08 | 174.1 | 96% pitch + tick + bass echo
Fairview Kalinga .50 | short-barrel | 24021 / 500.44 | -1.76 | -1.0 | -18.1 | 1188.9 | 6.38e-07 | 136.5 | low trim + tick + snap
Fairview Kalinga .50 | match-barrel | 24021 / 500.44 | -3.55 | -3.6 | -21.5 | 565.9 | 3.00e-06 | 166.0 | early fade + tick + shelf
Fortune & Son Gorse 425 | base | 24985 / 520.52 | -2.33 | -2.3 | -18.8 | 949.2 | 1.06e-03 | 312.0 | resampled reference
Fortune & Son Gorse 425 | suppressor | 24985 / 520.52 | -9.92 | -9.9 | -27.8 | 176.4 | 1.54e-06 | 208.7 | 700 Hz lowpass + tick + hiss
Fortune & Son Gorse 425 | oilcan | 24985 / 520.52 | -7.72 | -7.7 | -24.8 | 344.7 | 4.52e-08 | 236.0 | lowpass + tick + 1260 Hz ring + taps
Fortune & Son Gorse 425 | brake | 24985 / 520.52 | -1.16 | -1.0 | -14.3 | 1336.1 | 2.59e-06 | 264.7 | 120 Hz highpass + tick + crack + slap
Fortune & Son Gorse 425 | compensator | 24985 / 520.52 | -2.66 | -0.7 | -16.5 | 2218.8 | 3.19e-06 | 41.4 | 200 Hz highpass + tick + short crack
Fortune & Son Gorse 425 | flashhider | 24985 / 520.52 | -3.03 | -3.0 | -18.8 | 1055.4 | 2.20e-08 | 312.8 | treble lift + tick + air
Fortune & Son Gorse 425 | long-barrel | 24985 / 520.52 | -1.16 | -1.1 | -17.1 | 269.7 | 2.69e-08 | 263.9 | 96% pitch + tick + bass echo
Fortune & Son Gorse 425 | short-barrel | 24985 / 520.52 | -3.26 | -0.6 | -15.5 | 1245.2 | 1.71e-06 | 193.9 | low trim + tick + snap
Fortune & Son Gorse 425 | match-barrel | 24985 / 520.52 | -1.65 | -1.6 | -18.8 | 725.5 | 2.78e-06 | 216.6 | early fade + tick + shelf
Fortune & Son Laird 350 | base | 36347 / 757.23 | -1.74 | -1.7 | -22.5 | 785.5 | 4.97e-04 | 278.1 | resampled reference
Fortune & Son Laird 350 | suppressor | 36347 / 757.23 | -8.54 | -8.5 | -31.5 | 192.1 | 4.81e-07 | 171.7 | 700 Hz lowpass + tick + hiss
Fortune & Son Laird 350 | oilcan | 36347 / 757.23 | -7.04 | -7.0 | -28.5 | 482.8 | 1.00e-06 | 223.5 | lowpass + tick + 1260 Hz ring + taps
Fortune & Son Laird 350 | brake | 36347 / 757.23 | -2.46 | -0.8 | -18.0 | 1423.8 | 1.09e-07 | 303.6 | 120 Hz highpass + tick + crack + slap
Fortune & Son Laird 350 | compensator | 36347 / 757.23 | -1.46 | -0.7 | -20.2 | 2736.1 | 5.20e-06 | 69.1 | 200 Hz highpass + tick + short crack
Fortune & Son Laird 350 | flashhider | 36347 / 757.23 | -1.73 | -1.7 | -22.5 | 1005.8 | 8.73e-08 | 272.6 | treble lift + tick + air
Fortune & Son Laird 350 | long-barrel | 36347 / 757.23 | -1.16 | -1.2 | -20.8 | 265.0 | 3.02e-08 | 272.9 | 96% pitch + tick + bass echo
Fortune & Son Laird 350 | short-barrel | 36347 / 757.23 | -4.16 | -0.7 | -19.2 | 1321.3 | 2.17e-06 | 144.8 | low trim + tick + snap
Fortune & Son Laird 350 | match-barrel | 36347 / 757.23 | -2.73 | -2.6 | -22.5 | 824.2 | 1.22e-06 | 242.3 | early fade + tick + shelf
Fortune & Son Moreland 850 | base | 24427 / 508.90 | -3.47 | -3.3 | -20.6 | 1061.6 | 1.34e-04 | 385.7 | resampled reference
Fortune & Son Moreland 850 | suppressor | 24427 / 508.90 | -9.04 | -9.0 | -29.6 | 183.0 | 2.48e-06 | 185.2 | 700 Hz lowpass + tick + hiss
Fortune & Son Moreland 850 | oilcan | 24427 / 508.90 | -7.34 | -7.3 | -26.6 | 452.3 | 3.75e-08 | 229.0 | lowpass + tick + 1260 Hz ring + taps
Fortune & Son Moreland 850 | brake | 24427 / 508.90 | -1.16 | -1.2 | -16.1 | 1550.5 | 1.88e-06 | 245.5 | 120 Hz highpass + tick + crack + slap
Fortune & Son Moreland 850 | compensator | 24427 / 508.90 | -1.56 | -0.9 | -18.3 | 2368.1 | 4.18e-06 | 34.0 | 200 Hz highpass + tick + short crack
Fortune & Son Moreland 850 | flashhider | 24427 / 508.90 | -3.34 | -3.3 | -20.6 | 1183.0 | 8.75e-09 | 385.8 | treble lift + tick + air
Fortune & Son Moreland 850 | long-barrel | 24427 / 508.90 | -1.16 | -1.1 | -18.9 | 293.9 | 3.75e-08 | 270.5 | 96% pitch + tick + bass echo
Fortune & Son Moreland 850 | short-barrel | 24427 / 508.90 | -1.56 | -0.6 | -17.3 | 1313.6 | 1.01e-06 | 151.6 | low trim + tick + snap
Fortune & Son Moreland 850 | match-barrel | 24427 / 508.90 | -2.34 | -2.3 | -20.6 | 867.2 | 3.26e-06 | 207.6 | early fade + tick + shelf
Girardi AZ1200 | base | 36127 / 752.65 | -2.72 | -2.7 | -23.3 | 468.3 | 1.75e-04 | 241.2 | resampled reference
Girardi AZ1200 | suppressor | 36127 / 752.65 | -12.14 | -12.1 | -32.3 | 170.6 | 8.46e-07 | 161.4 | 700 Hz lowpass + tick + hiss
Girardi AZ1200 | oilcan | 36127 / 752.65 | -7.54 | -7.5 | -29.3 | 433.8 | 1.47e-06 | 196.0 | lowpass + tick + 1260 Hz ring + taps
Girardi AZ1200 | brake | 36127 / 752.65 | -1.94 | -1.9 | -18.7 | 937.2 | 1.40e-06 | 271.6 | 120 Hz highpass + tick + crack + slap
Girardi AZ1200 | compensator | 36127 / 752.65 | -1.16 | -0.9 | -21.0 | 1956.6 | 5.75e-07 | 49.5 | 200 Hz highpass + tick + short crack
Girardi AZ1200 | flashhider | 36127 / 752.65 | -2.24 | -2.2 | -23.3 | 649.8 | 1.69e-09 | 237.3 | treble lift + tick + air
Girardi AZ1200 | long-barrel | 36127 / 752.65 | -1.24 | -1.2 | -21.6 | 222.0 | 4.48e-08 | 236.2 | 96% pitch + tick + bass echo
Girardi AZ1200 | short-barrel | 36127 / 752.65 | -1.16 | -0.8 | -20.0 | 869.1 | 5.82e-07 | 143.0 | low trim + tick + snap
Girardi AZ1200 | match-barrel | 36127 / 752.65 | -3.24 | -3.2 | -23.3 | 480.0 | 1.57e-06 | 225.1 | early fade + tick + shelf
Girardi ES18 | base | 31008 / 646.00 | -4.28 | -4.2 | -23.4 | 1103.0 | 2.78e-04 | 187.0 | resampled reference
Girardi ES18 | suppressor | 31008 / 646.00 | -11.63 | -11.6 | -32.4 | 199.3 | 2.86e-06 | 172.7 | 700 Hz lowpass + tick + hiss
Girardi ES18 | oilcan | 31008 / 646.00 | -9.54 | -9.5 | -29.4 | 478.3 | 8.07e-07 | 182.8 | lowpass + tick + 1260 Hz ring + taps
Girardi ES18 | brake | 31008 / 646.00 | -2.14 | -2.1 | -18.9 | 1922.3 | 2.41e-06 | 189.3 | 120 Hz highpass + tick + crack + slap
Girardi ES18 | compensator | 31008 / 646.00 | -1.56 | -0.7 | -21.0 | 3204.9 | 4.00e-06 | 57.7 | 200 Hz highpass + tick + short crack
Girardi ES18 | flashhider | 31008 / 646.00 | -3.93 | -3.9 | -23.4 | 1383.9 | 6.69e-08 | 185.8 | treble lift + tick + air
Girardi ES18 | long-barrel | 31008 / 646.00 | -2.33 | -2.3 | -21.7 | 223.8 | 6.00e-08 | 197.8 | 96% pitch + tick + bass echo
Girardi ES18 | short-barrel | 31008 / 646.00 | -1.66 | -0.9 | -20.1 | 1821.4 | 1.82e-07 | 128.2 | low trim + tick + snap
Girardi ES18 | match-barrel | 31008 / 646.00 | -4.24 | -4.2 | -23.4 | 1204.8 | 1.17e-06 | 182.0 | early fade + tick + shelf
Girardi ES9 | base | 35488 / 739.33 | -3.64 | -3.6 | -24.8 | 750.3 | 2.91e-04 | 233.5 | resampled reference
Girardi ES9 | suppressor | 35488 / 739.33 | -12.74 | -12.7 | -33.8 | 212.9 | 5.61e-06 | 196.2 | 700 Hz lowpass + tick + hiss
Girardi ES9 | oilcan | 35488 / 739.33 | -9.44 | -9.4 | -30.8 | 529.2 | 1.77e-06 | 207.1 | lowpass + tick + 1260 Hz ring + taps
Girardi ES9 | brake | 35488 / 739.33 | -1.64 | -1.6 | -20.3 | 1527.7 | 2.12e-06 | 239.1 | 120 Hz highpass + tick + crack + slap
Girardi ES9 | compensator | 35488 / 739.33 | -2.44 | -2.4 | -22.4 | 3396.4 | 2.49e-08 | 54.2 | 200 Hz highpass + tick + short crack
Girardi ES9 | flashhider | 35488 / 739.33 | -3.34 | -3.3 | -24.8 | 973.2 | 1.98e-08 | 232.9 | treble lift + tick + air
Girardi ES9 | long-barrel | 35488 / 739.33 | -1.94 | -1.9 | -23.2 | 216.1 | 1.12e-08 | 246.9 | 96% pitch + tick + bass echo
Girardi ES9 | short-barrel | 35488 / 739.33 | -1.46 | -0.7 | -21.4 | 1394.8 | 4.07e-06 | 145.0 | low trim + tick + snap
Girardi ES9 | match-barrel | 35488 / 739.33 | -3.04 | -3.0 | -24.8 | 806.0 | 8.01e-07 | 219.2 | early fade + tick + shelf
Girardi Super400 | base | 30620 / 637.92 | -4.70 | -4.7 | -22.4 | 599.6 | 2.41e-04 | 290.9 | resampled reference
Girardi Super400 | suppressor | 30620 / 637.92 | -12.14 | -12.1 | -31.4 | 141.5 | 1.44e-06 | 190.2 | 700 Hz lowpass + tick + hiss
Girardi Super400 | oilcan | 30620 / 637.92 | -9.14 | -9.1 | -28.4 | 360.3 | 1.66e-06 | 230.1 | lowpass + tick + 1260 Hz ring + taps
Girardi Super400 | brake | 30620 / 637.92 | -2.74 | -2.7 | -17.9 | 1213.9 | 8.59e-07 | 289.3 | 120 Hz highpass + tick + crack + slap
Girardi Super400 | compensator | 30620 / 637.92 | -1.16 | -0.8 | -20.1 | 3098.3 | 5.71e-06 | 54.9 | 200 Hz highpass + tick + short crack
Girardi Super400 | flashhider | 30620 / 637.92 | -4.44 | -4.4 | -22.4 | 788.4 | 6.48e-08 | 288.2 | treble lift + tick + air
Girardi Super400 | long-barrel | 30620 / 637.92 | -2.24 | -2.2 | -20.7 | 223.7 | 1.10e-07 | 300.2 | 96% pitch + tick + bass echo
Girardi Super400 | short-barrel | 30620 / 637.92 | -1.46 | -0.8 | -19.0 | 1264.8 | 4.16e-06 | 149.9 | low trim + tick + snap
Girardi Super400 | match-barrel | 30620 / 637.92 | -4.24 | -4.2 | -22.4 | 613.2 | 3.23e-07 | 237.4 | early fade + tick + shelf
Girardi Verro | base | 46920 / 977.50 | -3.93 | -3.9 | -22.3 | 568.1 | 7.42e-05 | 299.9 | resampled reference
Girardi Verro | suppressor | 46920 / 977.50 | -10.34 | -10.3 | -31.3 | 202.4 | 2.74e-06 | 184.0 | 700 Hz lowpass + tick + hiss
Girardi Verro | oilcan | 46920 / 977.50 | -8.84 | -8.8 | -28.3 | 458.2 | 4.71e-07 | 242.0 | lowpass + tick + 1260 Hz ring + taps
Girardi Verro | brake | 46920 / 977.50 | -1.44 | -1.4 | -17.8 | 915.9 | 2.90e-07 | 310.1 | 120 Hz highpass + tick + crack + slap
Girardi Verro | compensator | 46920 / 977.50 | -1.16 | -0.7 | -20.0 | 1378.2 | 5.64e-06 | 38.7 | 200 Hz highpass + tick + short crack
Girardi Verro | flashhider | 46920 / 977.50 | -3.34 | -3.2 | -22.3 | 733.2 | 0.00e+00 | 297.2 | treble lift + tick + air
Girardi Verro | long-barrel | 46920 / 977.50 | -1.64 | -1.6 | -20.6 | 282.1 | 3.45e-08 | 292.1 | 96% pitch + tick + bass echo
Girardi Verro | short-barrel | 46920 / 977.50 | -1.96 | -0.6 | -19.0 | 900.7 | 2.37e-07 | 166.5 | low trim + tick + snap
Girardi Verro | match-barrel | 46920 / 977.50 | -4.24 | -4.2 | -22.3 | 562.7 | 4.41e-07 | 268.2 | early fade + tick + shelf
Goodwin Comshot 12 | base | 37217 / 775.35 | -3.75 | -3.7 | -23.6 | 561.4 | 1.45e-04 | 299.0 | resampled reference
Goodwin Comshot 12 | suppressor | 37217 / 775.35 | -13.64 | -13.6 | -32.6 | 149.2 | 5.98e-06 | 188.9 | 700 Hz lowpass + tick + hiss
Goodwin Comshot 12 | oilcan | 37217 / 775.35 | -11.43 | -11.4 | -29.6 | 295.7 | 3.28e-06 | 254.9 | lowpass + tick + 1260 Hz ring + taps
Goodwin Comshot 12 | brake | 37217 / 775.35 | -2.24 | -2.0 | -19.1 | 1198.2 | 2.42e-06 | 305.5 | 120 Hz highpass + tick + crack + slap
Goodwin Comshot 12 | compensator | 37217 / 775.35 | -1.16 | -0.9 | -21.2 | 2737.2 | 2.85e-06 | 53.2 | 200 Hz highpass + tick + short crack
Goodwin Comshot 12 | flashhider | 37217 / 775.35 | -3.44 | -3.0 | -23.6 | 754.0 | 1.17e-07 | 295.4 | treble lift + tick + air
Goodwin Comshot 12 | long-barrel | 37217 / 775.35 | -3.43 | -3.4 | -21.9 | 191.8 | 3.85e-08 | 305.6 | 96% pitch + tick + bass echo
Goodwin Comshot 12 | short-barrel | 37217 / 775.35 | -1.16 | -1.0 | -20.2 | 1227.5 | 3.01e-06 | 154.3 | low trim + tick + snap
Goodwin Comshot 12 | match-barrel | 37217 / 775.35 | -4.44 | -4.3 | -23.6 | 586.3 | 2.29e-06 | 258.4 | early fade + tick + shelf
Goodwin LMG 6 | base | 27753 / 578.19 | -4.40 | -4.4 | -21.2 | 1260.2 | 2.51e-04 | 301.5 | resampled reference
Goodwin LMG 6 | suppressor | 27753 / 578.19 | -10.94 | -10.9 | -30.2 | 257.5 | 2.99e-06 | 246.3 | 700 Hz lowpass + tick + hiss
Goodwin LMG 6 | oilcan | 27753 / 578.19 | -10.25 | -10.2 | -27.2 | 500.8 | 1.33e-06 | 293.8 | lowpass + tick + 1260 Hz ring + taps
Goodwin LMG 6 | brake | 27753 / 578.19 | -1.54 | -1.5 | -16.7 | 1877.0 | 6.14e-07 | 292.4 | 120 Hz highpass + tick + crack + slap
Goodwin LMG 6 | compensator | 27753 / 578.19 | -1.16 | -0.8 | -18.9 | 2138.0 | 5.60e-06 | 22.9 | 200 Hz highpass + tick + short crack
Goodwin LMG 6 | flashhider | 27753 / 578.19 | -4.53 | -4.5 | -21.2 | 1449.6 | 3.96e-08 | 300.9 | treble lift + tick + air
Goodwin LMG 6 | long-barrel | 27753 / 578.19 | -2.23 | -2.2 | -19.5 | 449.4 | 5.83e-08 | 321.8 | 96% pitch + tick + bass echo
Goodwin LMG 6 | short-barrel | 27753 / 578.19 | -1.96 | -0.6 | -17.9 | 2063.7 | 1.93e-06 | 203.8 | low trim + tick + snap
Goodwin LMG 6 | match-barrel | 27753 / 578.19 | -4.14 | -4.1 | -21.2 | 1276.1 | 2.50e-06 | 246.7 | early fade + tick + shelf
Hawk & Little .38 | base | 25305 / 527.19 | -2.44 | -2.4 | -21.0 | 784.8 | 6.22e-04 | 278.3 | resampled reference
Hawk & Little .38 | suppressor | 25305 / 527.19 | -8.45 | -8.4 | -30.0 | 198.4 | 2.10e-06 | 193.1 | 700 Hz lowpass + tick + hiss
Hawk & Little .38 | oilcan | 25305 / 527.19 | -8.15 | -8.1 | -27.0 | 456.0 | 9.41e-08 | 219.8 | lowpass + tick + 1260 Hz ring + taps
Hawk & Little .38 | brake | 25305 / 527.19 | -1.16 | -1.1 | -16.5 | 1382.8 | 1.14e-06 | 263.5 | 120 Hz highpass + tick + crack + slap
Hawk & Little .38 | compensator | 25305 / 527.19 | -1.46 | -0.8 | -18.7 | 3064.0 | 3.94e-06 | 70.8 | 200 Hz highpass + tick + short crack
Hawk & Little .38 | flashhider | 25305 / 527.19 | -1.94 | -1.9 | -21.0 | 965.5 | 3.74e-08 | 273.9 | treble lift + tick + air
Hawk & Little .38 | long-barrel | 25305 / 527.19 | -1.25 | -1.2 | -19.3 | 305.6 | 8.20e-08 | 273.4 | 96% pitch + tick + bass echo
Hawk & Little .38 | short-barrel | 25305 / 527.19 | -2.26 | -0.9 | -17.6 | 1818.0 | 4.09e-06 | 174.9 | low trim + tick + snap
Hawk & Little .38 | match-barrel | 25305 / 527.19 | -1.95 | -1.9 | -21.1 | 793.1 | 1.46e-07 | 207.0 | early fade + tick + shelf
Hawk & Little Mediator | base | 35520 / 740.00 | -2.12 | -2.1 | -23.9 | 1311.5 | 5.47e-06 | 232.9 | resampled reference
Hawk & Little Mediator | suppressor | 35520 / 740.00 | -13.74 | -13.7 | -32.9 | 129.1 | 5.84e-06 | 159.9 | 700 Hz lowpass + tick + hiss
Hawk & Little Mediator | oilcan | 35520 / 740.00 | -9.44 | -9.4 | -29.9 | 296.6 | 3.43e-06 | 176.8 | lowpass + tick + 1260 Hz ring + taps
Hawk & Little Mediator | brake | 35520 / 740.00 | -1.24 | -1.2 | -19.4 | 2452.2 | 2.15e-06 | 245.8 | 120 Hz highpass + tick + crack + slap
Hawk & Little Mediator | compensator | 35520 / 740.00 | -1.16 | -1.0 | -21.6 | 4333.7 | 2.69e-06 | 43.7 | 200 Hz highpass + tick + short crack
Hawk & Little Mediator | flashhider | 35520 / 740.00 | -3.14 | -2.6 | -23.9 | 1610.3 | 1.12e-08 | 226.3 | treble lift + tick + air
Hawk & Little Mediator | long-barrel | 35520 / 740.00 | -2.44 | -2.4 | -22.2 | 202.3 | 6.70e-08 | 236.1 | 96% pitch + tick + bass echo
Hawk & Little Mediator | short-barrel | 35520 / 740.00 | -2.06 | -0.7 | -20.5 | 2472.2 | 1.88e-06 | 128.4 | low trim + tick + snap
Hawk & Little Mediator | match-barrel | 35520 / 740.00 | -3.24 | -2.9 | -23.9 | 1443.2 | 4.14e-06 | 202.4 | early fade + tick + shelf
Hawk & Little Morgan | base | 27466 / 572.21 | -6.10 | -6.1 | -21.9 | 629.9 | 1.97e-03 | 233.7 | resampled reference
Hawk & Little Morgan | suppressor | 27466 / 572.21 | -12.31 | -12.3 | -30.9 | 137.9 | 3.06e-06 | 157.1 | 700 Hz lowpass + tick + hiss
Hawk & Little Morgan | oilcan | 27466 / 572.21 | -10.58 | -10.6 | -27.9 | 322.9 | 7.18e-07 | 215.5 | lowpass + tick + 1260 Hz ring + taps
Hawk & Little Morgan | brake | 27466 / 572.21 | -3.83 | -3.8 | -17.4 | 1421.9 | 2.03e-06 | 259.4 | 120 Hz highpass + tick + crack + slap
Hawk & Little Morgan | compensator | 27466 / 572.21 | -1.16 | -0.6 | -19.5 | 3424.8 | 5.41e-06 | 68.4 | 200 Hz highpass + tick + short crack
Hawk & Little Morgan | flashhider | 27466 / 572.21 | -6.17 | -6.1 | -21.9 | 815.5 | 1.67e-08 | 231.9 | treble lift + tick + air
Hawk & Little Morgan | long-barrel | 27466 / 572.21 | -3.29 | -3.3 | -20.2 | 243.1 | 1.44e-08 | 223.1 | 96% pitch + tick + bass echo
Hawk & Little Morgan | short-barrel | 27466 / 572.21 | -1.66 | -0.8 | -18.5 | 1606.8 | 6.11e-08 | 152.8 | low trim + tick + snap
Hawk & Little Morgan | match-barrel | 27466 / 572.21 | -5.97 | -5.9 | -21.9 | 639.3 | 8.26e-07 | 197.2 | early fade + tick + shelf
Hillinger Heathen | base | 33162 / 690.88 | -4.84 | -4.8 | -23.5 | 1369.7 | 8.78e-05 | 204.8 | resampled reference
Hillinger Heathen | suppressor | 33162 / 690.88 | -12.04 | -12.0 | -32.5 | 260.2 | 1.30e-06 | 170.7 | 700 Hz lowpass + tick + hiss
Hillinger Heathen | oilcan | 33162 / 690.88 | -9.24 | -9.2 | -29.5 | 557.5 | 2.84e-06 | 187.2 | lowpass + tick + 1260 Hz ring + taps
Hillinger Heathen | brake | 33162 / 690.88 | -2.94 | -2.9 | -19.0 | 1863.2 | 2.67e-06 | 206.2 | 120 Hz highpass + tick + crack + slap
Hillinger Heathen | compensator | 33162 / 690.88 | -1.16 | -0.8 | -21.2 | 2011.9 | 6.78e-06 | 60.7 | 200 Hz highpass + tick + short crack
Hillinger Heathen | flashhider | 33162 / 690.88 | -3.74 | -3.7 | -23.5 | 1599.6 | 6.44e-08 | 204.7 | treble lift + tick + air
Hillinger Heathen | long-barrel | 33162 / 690.88 | -1.74 | -1.7 | -21.8 | 430.9 | 1.75e-08 | 215.0 | 96% pitch + tick + bass echo
Hillinger Heathen | short-barrel | 33162 / 690.88 | -1.16 | -0.7 | -20.1 | 1804.7 | 4.02e-06 | 128.4 | low trim + tick + snap
Hillinger Heathen | match-barrel | 33162 / 690.88 | -4.54 | -4.5 | -23.5 | 1428.1 | 3.20e-06 | 201.0 | early fade + tick + shelf
Hillinger M306 TMR | base | 28036 / 584.08 | -3.87 | -3.8 | -22.2 | 981.2 | 5.06e-04 | 221.4 | resampled reference
Hillinger M306 TMR | suppressor | 28036 / 584.08 | -12.53 | -12.5 | -31.2 | 199.7 | 3.48e-06 | 177.7 | 700 Hz lowpass + tick + hiss
Hillinger M306 TMR | oilcan | 28036 / 584.08 | -8.74 | -8.7 | -28.2 | 391.8 | 6.38e-07 | 211.2 | lowpass + tick + 1260 Hz ring + taps
Hillinger M306 TMR | brake | 28036 / 584.08 | -1.64 | -1.6 | -17.7 | 1522.2 | 9.19e-07 | 211.0 | 120 Hz highpass + tick + crack + slap
Hillinger M306 TMR | compensator | 28036 / 584.08 | -1.16 | -0.8 | -19.9 | 2836.7 | 4.49e-06 | 55.6 | 200 Hz highpass + tick + short crack
Hillinger M306 TMR | flashhider | 28036 / 584.08 | -2.83 | -2.8 | -22.2 | 1208.8 | 6.97e-08 | 220.1 | treble lift + tick + air
Hillinger M306 TMR | long-barrel | 28036 / 584.08 | -1.65 | -1.6 | -20.5 | 259.1 | 1.06e-07 | 239.1 | 96% pitch + tick + bass echo
Hillinger M306 TMR | short-barrel | 28036 / 584.08 | -1.86 | -0.8 | -18.9 | 1884.7 | 3.53e-06 | 119.5 | low trim + tick + snap
Hillinger M306 TMR | match-barrel | 28036 / 584.08 | -3.75 | -3.5 | -22.2 | 1030.8 | 1.07e-06 | 198.6 | early fade + tick + shelf
Hillinger M306 | base | 31944 / 665.50 | -2.44 | -2.3 | -22.8 | 873.8 | 5.51e-04 | 414.2 | resampled reference
Hillinger M306 | suppressor | 31944 / 665.50 | -12.75 | -12.7 | -31.8 | 215.0 | 4.11e-06 | 181.0 | 700 Hz lowpass + tick + hiss
Hillinger M306 | oilcan | 31944 / 665.50 | -9.55 | -9.5 | -28.8 | 439.3 | 2.86e-06 | 205.2 | lowpass + tick + 1260 Hz ring + taps
Hillinger M306 | brake | 31944 / 665.50 | -1.16 | -1.1 | -18.3 | 1372.2 | 2.74e-06 | 208.9 | 120 Hz highpass + tick + crack + slap
Hillinger M306 | compensator | 31944 / 665.50 | -1.16 | -0.9 | -20.4 | 2619.5 | 5.44e-06 | 47.3 | 200 Hz highpass + tick + short crack
Hillinger M306 | flashhider | 31944 / 665.50 | -1.93 | -1.8 | -22.9 | 1074.8 | 3.82e-09 | 388.1 | treble lift + tick + air
Hillinger M306 | long-barrel | 31944 / 665.50 | -1.16 | -1.1 | -21.1 | 300.1 | 5.83e-08 | 283.5 | 96% pitch + tick + bass echo
Hillinger M306 | short-barrel | 31944 / 665.50 | -1.56 | -0.8 | -19.5 | 1638.2 | 2.18e-06 | 113.9 | low trim + tick + snap
Hillinger M306 | match-barrel | 31944 / 665.50 | -3.03 | -3.0 | -22.8 | 911.1 | 3.23e-06 | 197.3 | early fade + tick + shelf
Klose K17 | base | 18555 / 386.56 | -5.33 | -5.1 | -21.4 | 660.7 | 6.05e-05 | 150.1 | resampled reference
Klose K17 | suppressor | 18555 / 386.56 | -14.24 | -14.2 | -30.4 | 144.0 | 1.64e-09 | 128.6 | 700 Hz lowpass + tick + hiss
Klose K17 | oilcan | 18555 / 386.56 | -10.94 | -10.9 | -27.4 | 341.1 | 1.81e-08 | 137.1 | lowpass + tick + 1260 Hz ring + taps
Klose K17 | brake | 18555 / 386.56 | -2.64 | -2.6 | -16.9 | 1589.5 | 9.00e-07 | 171.2 | 120 Hz highpass + tick + crack + slap
Klose K17 | compensator | 18555 / 386.56 | -1.76 | -0.6 | -19.1 | 2752.9 | 4.14e-06 | 61.3 | 200 Hz highpass + tick + short crack
Klose K17 | flashhider | 18555 / 386.56 | -4.24 | -4.0 | -21.4 | 826.8 | 4.44e-08 | 148.2 | treble lift + tick + air
Klose K17 | long-barrel | 18555 / 386.56 | -3.53 | -3.5 | -19.7 | 165.0 | 9.54e-08 | 151.4 | 96% pitch + tick + bass echo
Klose K17 | short-barrel | 18555 / 386.56 | -1.16 | -0.9 | -18.1 | 1121.1 | 2.76e-06 | 103.4 | low trim + tick + snap
Klose K17 | match-barrel | 18555 / 386.56 | -5.04 | -4.6 | -21.4 | 665.3 | 3.88e-06 | 128.8 | early fade + tick + shelf
Kozlov Hind | base | 28257 / 588.69 | -3.44 | -3.4 | -25.0 | 1344.0 | 2.93e-04 | 134.5 | resampled reference
Kozlov Hind | suppressor | 28257 / 588.69 | -10.34 | -10.3 | -34.0 | 278.9 | 3.10e-06 | 120.5 | 700 Hz lowpass + tick + hiss
Kozlov Hind | oilcan | 28257 / 588.69 | -10.33 | -10.3 | -31.0 | 721.1 | 1.56e-07 | 133.2 | lowpass + tick + 1260 Hz ring + taps
Kozlov Hind | brake | 28257 / 588.69 | -2.54 | -2.5 | -20.5 | 1983.1 | 2.06e-06 | 129.0 | 120 Hz highpass + tick + crack + slap
Kozlov Hind | compensator | 28257 / 588.69 | -1.16 | -1.1 | -22.6 | 2715.3 | 2.69e-07 | 36.7 | 200 Hz highpass + tick + short crack
Kozlov Hind | flashhider | 28257 / 588.69 | -3.94 | -3.9 | -25.0 | 1585.2 | 4.75e-08 | 132.6 | treble lift + tick + air
Kozlov Hind | long-barrel | 28257 / 588.69 | -1.16 | -1.2 | -23.3 | 313.4 | 3.89e-08 | 143.8 | 96% pitch + tick + bass echo
Kozlov Hind | short-barrel | 28257 / 588.69 | -1.94 | -1.6 | -21.5 | 2022.2 | 8.56e-07 | 74.9 | low trim + tick + snap
Kozlov Hind | match-barrel | 28257 / 588.69 | -3.14 | -3.0 | -25.0 | 1412.9 | 3.55e-06 | 127.0 | early fade + tick + shelf
Kozlov KVGA-12 | base | 31118 / 648.29 | -2.75 | -2.7 | -23.2 | 527.8 | 2.63e-04 | 175.5 | resampled reference
Kozlov KVGA-12 | suppressor | 31118 / 648.29 | -10.84 | -10.8 | -32.2 | 159.9 | 6.13e-07 | 149.5 | 700 Hz lowpass + tick + hiss
Kozlov KVGA-12 | oilcan | 31118 / 648.29 | -9.03 | -9.0 | -29.2 | 451.8 | 9.64e-07 | 159.7 | lowpass + tick + 1260 Hz ring + taps
Kozlov KVGA-12 | brake | 31118 / 648.29 | -1.16 | -1.1 | -18.7 | 1359.9 | 1.68e-06 | 188.2 | 120 Hz highpass + tick + crack + slap
Kozlov KVGA-12 | compensator | 31118 / 648.29 | -1.16 | -0.8 | -20.9 | 2775.9 | 5.88e-06 | 37.8 | 200 Hz highpass + tick + short crack
Kozlov KVGA-12 | flashhider | 31118 / 648.29 | -2.94 | -2.9 | -23.2 | 733.4 | 1.37e-08 | 174.8 | treble lift + tick + air
Kozlov KVGA-12 | long-barrel | 31118 / 648.29 | -2.73 | -2.7 | -21.5 | 186.3 | 4.90e-08 | 177.5 | 96% pitch + tick + bass echo
Kozlov KVGA-12 | short-barrel | 31118 / 648.29 | -1.46 | -0.7 | -19.9 | 1446.3 | 4.26e-06 | 102.5 | low trim + tick + snap
Kozlov KVGA-12 | match-barrel | 31118 / 648.29 | -2.64 | -2.5 | -23.2 | 553.5 | 1.23e-06 | 171.6 | early fade + tick + shelf
Kozlov KZ-59 | base | 26872 / 559.83 | -3.21 | -3.1 | -25.4 | 1429.4 | 1.50e-04 | 124.8 | resampled reference
Kozlov KZ-59 | suppressor | 26872 / 559.83 | -10.43 | -10.4 | -34.4 | 284.9 | 1.18e-06 | 116.4 | 700 Hz lowpass + tick + hiss
Kozlov KZ-59 | oilcan | 26872 / 559.83 | -9.83 | -9.8 | -31.4 | 731.4 | 4.07e-07 | 125.5 | lowpass + tick + 1260 Hz ring + taps
Kozlov KZ-59 | brake | 26872 / 559.83 | -1.16 | -1.2 | -20.9 | 2046.9 | 1.79e-06 | 121.1 | 120 Hz highpass + tick + crack + slap
Kozlov KZ-59 | compensator | 26872 / 559.83 | -1.16 | -1.0 | -23.0 | 2783.2 | 2.79e-06 | 30.7 | 200 Hz highpass + tick + short crack
Kozlov KZ-59 | flashhider | 26872 / 559.83 | -3.24 | -3.2 | -25.4 | 1675.3 | 1.14e-09 | 124.7 | treble lift + tick + air
Kozlov KZ-59 | long-barrel | 26872 / 559.83 | -1.53 | -1.5 | -23.7 | 354.0 | 8.86e-08 | 149.9 | 96% pitch + tick + bass echo
Kozlov KZ-59 | short-barrel | 26872 / 559.83 | -1.16 | -1.0 | -22.0 | 2416.0 | 2.42e-06 | 68.3 | low trim + tick + snap
Kozlov KZ-59 | match-barrel | 26872 / 559.83 | -3.34 | -3.2 | -25.4 | 1492.2 | 3.99e-06 | 122.2 | early fade + tick + shelf
Mason & Keen Longshot | base | 45782 / 953.79 | -3.14 | -2.8 | -23.3 | 677.6 | 7.61e-05 | 274.9 | resampled reference
Mason & Keen Longshot | suppressor | 45782 / 953.79 | -10.84 | -10.8 | -32.3 | 142.2 | 6.20e-06 | 170.1 | 700 Hz lowpass + tick + hiss
Mason & Keen Longshot | oilcan | 45782 / 953.79 | -10.64 | -10.6 | -29.3 | 390.7 | 5.45e-06 | 226.5 | lowpass + tick + 1260 Hz ring + taps
Mason & Keen Longshot | brake | 45782 / 953.79 | -1.16 | -1.1 | -18.8 | 1392.7 | 2.14e-06 | 319.9 | 120 Hz highpass + tick + crack + slap
Mason & Keen Longshot | compensator | 45782 / 953.79 | -1.16 | -0.6 | -21.0 | 3741.1 | 3.69e-06 | 83.7 | 200 Hz highpass + tick + short crack
Mason & Keen Longshot | flashhider | 45782 / 953.79 | -3.24 | -2.8 | -23.3 | 872.8 | 2.13e-08 | 272.6 | treble lift + tick + air
Mason & Keen Longshot | long-barrel | 45782 / 953.79 | -1.16 | -1.1 | -21.6 | 212.1 | 1.01e-07 | 268.0 | 96% pitch + tick + bass echo
Mason & Keen Longshot | short-barrel | 45782 / 953.79 | -1.16 | -0.6 | -19.9 | 1438.9 | 8.46e-07 | 144.2 | low trim + tick + snap
Mason & Keen Longshot | match-barrel | 45782 / 953.79 | -3.04 | -2.6 | -23.3 | 705.4 | 6.24e-07 | 259.2 | early fade + tick + shelf
Mason & Keen Shortstraw | base | 47660 / 992.92 | -3.88 | -3.8 | -22.4 | 667.3 | 1.81e-04 | 289.1 | resampled reference
Mason & Keen Shortstraw | suppressor | 47660 / 992.92 | -10.44 | -10.4 | -31.4 | 146.1 | 1.84e-06 | 166.3 | 700 Hz lowpass + tick + hiss
Mason & Keen Shortstraw | oilcan | 47660 / 992.92 | -7.94 | -7.9 | -28.4 | 364.8 | 1.57e-06 | 217.3 | lowpass + tick + 1260 Hz ring + taps
Mason & Keen Shortstraw | brake | 47660 / 992.92 | -1.16 | -1.1 | -17.9 | 1269.1 | 4.70e-07 | 332.1 | 120 Hz highpass + tick + crack + slap
Mason & Keen Shortstraw | compensator | 47660 / 992.92 | -1.16 | -0.7 | -20.0 | 1952.5 | 6.18e-06 | 67.9 | 200 Hz highpass + tick + short crack
Mason & Keen Shortstraw | flashhider | 47660 / 992.92 | -2.94 | -2.7 | -22.4 | 855.4 | 8.20e-08 | 288.2 | treble lift + tick + air
Mason & Keen Shortstraw | long-barrel | 47660 / 992.92 | -1.16 | -1.2 | -20.7 | 259.1 | 4.48e-08 | 264.7 | 96% pitch + tick + bass echo
Mason & Keen Shortstraw | short-barrel | 47660 / 992.92 | -1.86 | -0.6 | -19.1 | 1016.1 | 2.22e-06 | 155.5 | low trim + tick + snap
Mason & Keen Shortstraw | match-barrel | 47660 / 992.92 | -3.74 | -3.6 | -22.4 | 686.4 | 2.76e-07 | 274.3 | early fade + tick + shelf
Schlamm DW-9 | base | 32637 / 679.94 | -3.84 | -3.7 | -24.4 | 1443.8 | 4.00e-05 | 136.5 | resampled reference
Schlamm DW-9 | suppressor | 32637 / 679.94 | -12.34 | -12.3 | -33.4 | 224.6 | 1.65e-07 | 123.5 | 700 Hz lowpass + tick + hiss
Schlamm DW-9 | oilcan | 32637 / 679.94 | -9.94 | -9.9 | -30.4 | 561.7 | 2.97e-06 | 131.1 | lowpass + tick + 1260 Hz ring + taps
Schlamm DW-9 | brake | 32637 / 679.94 | -2.24 | -2.2 | -19.9 | 2224.2 | 9.76e-07 | 131.3 | 120 Hz highpass + tick + crack + slap
Schlamm DW-9 | compensator | 32637 / 679.94 | -1.66 | -0.9 | -22.0 | 2822.8 | 3.59e-06 | 47.6 | 200 Hz highpass + tick + short crack
Schlamm DW-9 | flashhider | 32637 / 679.94 | -3.54 | -3.5 | -24.4 | 1677.2 | 3.55e-08 | 136.4 | treble lift + tick + air
Schlamm DW-9 | long-barrel | 32637 / 679.94 | -2.94 | -2.9 | -22.7 | 298.1 | 1.96e-08 | 145.0 | 96% pitch + tick + bass echo
Schlamm DW-9 | short-barrel | 32637 / 679.94 | -1.34 | -1.3 | -21.0 | 2493.2 | 2.85e-06 | 83.0 | low trim + tick + snap
Schlamm DW-9 | match-barrel | 32637 / 679.94 | -3.84 | -3.8 | -24.4 | 1503.2 | 4.51e-07 | 131.2 | early fade + tick + shelf
Scorpio Akulus | base | 22139 / 461.23 | -6.09 | -6.0 | -20.1 | 589.4 | 1.25e-03 | 220.0 | resampled reference
Scorpio Akulus | suppressor | 22139 / 461.23 | -13.47 | -13.5 | -29.1 | 122.7 | 1.60e-06 | 186.1 | 700 Hz lowpass + tick + hiss
Scorpio Akulus | oilcan | 22139 / 461.23 | -11.51 | -11.5 | -26.1 | 258.2 | 3.72e-08 | 200.9 | lowpass + tick + 1260 Hz ring + taps
Scorpio Akulus | brake | 22139 / 461.23 | -2.93 | -2.9 | -15.6 | 1470.3 | 2.15e-06 | 231.5 | 120 Hz highpass + tick + crack + slap
Scorpio Akulus | compensator | 22139 / 461.23 | -1.46 | -1.0 | -17.7 | 3495.8 | 6.69e-06 | 63.8 | 200 Hz highpass + tick + short crack
Scorpio Akulus | flashhider | 22139 / 461.23 | -5.72 | -5.7 | -20.1 | 747.5 | 1.08e-07 | 217.0 | treble lift + tick + air
Scorpio Akulus | long-barrel | 22139 / 461.23 | -3.81 | -3.8 | -18.4 | 174.6 | 4.14e-08 | 211.5 | 96% pitch + tick + bass echo
Scorpio Akulus | short-barrel | 22139 / 461.23 | -1.46 | -0.7 | -16.7 | 1272.7 | 1.24e-06 | 160.7 | low trim + tick + snap
Scorpio Akulus | match-barrel | 22139 / 461.23 | -5.51 | -5.5 | -20.1 | 577.3 | 9.65e-08 | 189.7 | early fade + tick + shelf
Scorpio Nipper .38 | base | 9677 / 201.60 | -2.34 | -2.3 | -22.3 | 520.3 | 1.02e-03 | 129.8 | resampled reference
Scorpio Nipper .38 | suppressor | 9677 / 201.60 | -12.02 | -12.0 | -31.3 | 174.1 | 1.04e-07 | 78.3 | 700 Hz lowpass + tick + hiss
Scorpio Nipper .38 | oilcan | 9677 / 201.60 | -9.72 | -9.7 | -28.3 | 492.9 | 6.31e-09 | 118.6 | lowpass + tick + 1260 Hz ring + taps
Scorpio Nipper .38 | brake | 9677 / 201.60 | -1.16 | -1.1 | -17.8 | 1211.6 | 1.67e-06 | 107.9 | 120 Hz highpass + tick + crack + slap
Scorpio Nipper .38 | compensator | 9677 / 201.60 | -1.56 | -0.9 | -19.9 | 2508.7 | 4.36e-06 | 29.0 | 200 Hz highpass + tick + short crack
Scorpio Nipper .38 | flashhider | 9677 / 201.60 | -2.55 | -2.6 | -22.3 | 732.2 | 2.84e-08 | 128.1 | treble lift + tick + air
Scorpio Nipper .38 | long-barrel | 9677 / 201.60 | -1.16 | -1.2 | -20.6 | 162.7 | 1.10e-07 | 139.9 | 96% pitch + tick + bass echo
Scorpio Nipper .38 | short-barrel | 9677 / 201.60 | -1.46 | -0.7 | -18.9 | 1921.2 | 2.29e-06 | 60.3 | low trim + tick + snap
Scorpio Nipper .38 | match-barrel | 9677 / 201.60 | -1.95 | -1.8 | -22.3 | 545.2 | 2.59e-06 | 71.9 | early fade + tick + shelf
Shrewsbury Drifter | base | 25584 / 533.00 | -3.08 | -3.1 | -19.7 | 736.2 | 3.90e-04 | 308.4 | resampled reference
Shrewsbury Drifter | suppressor | 25584 / 533.00 | -11.34 | -11.3 | -28.7 | 197.3 | 2.88e-06 | 200.0 | 700 Hz lowpass + tick + hiss
Shrewsbury Drifter | oilcan | 25584 / 533.00 | -8.85 | -8.8 | -25.7 | 356.1 | 7.16e-08 | 282.1 | lowpass + tick + 1260 Hz ring + taps
Shrewsbury Drifter | brake | 25584 / 533.00 | -1.16 | -0.8 | -15.2 | 1184.4 | 2.06e-06 | 274.8 | 120 Hz highpass + tick + crack + slap
Shrewsbury Drifter | compensator | 25584 / 533.00 | -1.66 | -0.8 | -17.3 | 2307.2 | 1.13e-06 | 53.6 | 200 Hz highpass + tick + short crack
Shrewsbury Drifter | flashhider | 25584 / 533.00 | -2.53 | -2.3 | -19.7 | 945.6 | 1.03e-07 | 307.9 | treble lift + tick + air
Shrewsbury Drifter | long-barrel | 25584 / 533.00 | -3.45 | -3.5 | -18.0 | 248.9 | 1.06e-07 | 313.5 | 96% pitch + tick + bass echo
Shrewsbury Drifter | short-barrel | 25584 / 533.00 | -1.76 | -0.7 | -16.3 | 1461.2 | 1.83e-06 | 139.1 | low trim + tick + snap
Shrewsbury Drifter | match-barrel | 25584 / 533.00 | -2.83 | -2.8 | -19.7 | 765.2 | 1.85e-06 | 215.9 | early fade + tick + shelf
Shrewsbury Hobo | base | 37602 / 783.38 | -3.19 | -3.1 | -21.4 | 649.6 | 3.23e-04 | 386.4 | resampled reference
Shrewsbury Hobo | suppressor | 37602 / 783.38 | -11.73 | -11.7 | -30.4 | 179.6 | 5.90e-06 | 200.9 | 700 Hz lowpass + tick + hiss
Shrewsbury Hobo | oilcan | 37602 / 783.38 | -7.94 | -7.9 | -27.4 | 354.2 | 4.18e-06 | 295.8 | lowpass + tick + 1260 Hz ring + taps
Shrewsbury Hobo | brake | 37602 / 783.38 | -1.16 | -0.9 | -16.9 | 1169.0 | 2.99e-07 | 334.5 | 120 Hz highpass + tick + crack + slap
Shrewsbury Hobo | compensator | 37602 / 783.38 | -1.16 | -0.6 | -19.0 | 2205.9 | 6.06e-06 | 51.1 | 200 Hz highpass + tick + short crack
Shrewsbury Hobo | flashhider | 37602 / 783.38 | -2.74 | -2.6 | -21.4 | 861.8 | 1.14e-08 | 382.2 | treble lift + tick + air
Shrewsbury Hobo | long-barrel | 37602 / 783.38 | -1.33 | -1.3 | -19.7 | 233.4 | 6.41e-08 | 397.9 | 96% pitch + tick + bass echo
Shrewsbury Hobo | short-barrel | 37602 / 783.38 | -2.26 | -0.6 | -18.1 | 1318.6 | 5.81e-07 | 154.6 | low trim + tick + snap
Shrewsbury Hobo | match-barrel | 37602 / 783.38 | -2.73 | -2.7 | -21.4 | 690.0 | 2.48e-06 | 291.2 | early fade + tick + shelf
Shrewsbury SM-69 | base | 52553 / 1094.85 | -1.07 | -0.9 | -24.6 | 1348.6 | 1.15e-04 | 564.9 | resampled reference
Shrewsbury SM-69 | suppressor | 52553 / 1094.85 | -12.24 | -12.2 | -33.6 | 249.6 | 8.37e-06 | 240.7 | 700 Hz lowpass + tick + hiss
Shrewsbury SM-69 | oilcan | 52553 / 1094.85 | -9.54 | -9.5 | -30.6 | 455.1 | 6.04e-06 | 348.2 | lowpass + tick + 1260 Hz ring + taps
Shrewsbury SM-69 | brake | 52553 / 1094.85 | -1.16 | -1.1 | -20.1 | 1644.5 | 1.60e-06 | 354.7 | 120 Hz highpass + tick + crack + slap
Shrewsbury SM-69 | compensator | 52553 / 1094.85 | -1.16 | -0.6 | -22.2 | 2368.4 | 7.60e-06 | 57.9 | 200 Hz highpass + tick + short crack
Shrewsbury SM-69 | flashhider | 52553 / 1094.85 | -1.16 | -0.9 | -24.7 | 1478.9 | 9.29e-09 | 585.8 | treble lift + tick + air
Shrewsbury SM-69 | long-barrel | 52553 / 1094.85 | -2.93 | -2.9 | -22.9 | 325.7 | 2.73e-08 | 447.0 | 96% pitch + tick + bass echo
Shrewsbury SM-69 | short-barrel | 52553 / 1094.85 | -1.46 | -0.6 | -21.3 | 2029.1 | 2.96e-06 | 131.2 | low trim + tick + snap
Shrewsbury SM-69 | match-barrel | 52553 / 1094.85 | -2.84 | -2.6 | -24.6 | 1205.8 | 4.03e-06 | 370.6 | early fade + tick + shelf
Shrewsbury SMS-01 | base | 52613 / 1096.10 | -1.69 | -1.3 | -23.7 | 1329.1 | 1.33e-04 | 526.7 | resampled reference
Shrewsbury SMS-01 | suppressor | 52613 / 1096.10 | -11.94 | -11.9 | -32.7 | 248.0 | 6.61e-06 | 251.6 | 700 Hz lowpass + tick + hiss
Shrewsbury SMS-01 | oilcan | 52613 / 1096.10 | -9.34 | -9.3 | -29.7 | 414.0 | 4.23e-06 | 339.2 | lowpass + tick + 1260 Hz ring + taps
Shrewsbury SMS-01 | brake | 52613 / 1096.10 | -1.16 | -1.1 | -19.2 | 1719.0 | 2.52e-06 | 330.2 | 120 Hz highpass + tick + crack + slap
Shrewsbury SMS-01 | compensator | 52613 / 1096.10 | -1.16 | -0.7 | -21.4 | 2665.5 | 4.74e-06 | 57.7 | 200 Hz highpass + tick + short crack
Shrewsbury SMS-01 | flashhider | 52613 / 1096.10 | -1.16 | -0.9 | -23.7 | 1431.2 | 2.32e-08 | 539.1 | treble lift + tick + air
Shrewsbury SMS-01 | long-barrel | 52613 / 1096.10 | -3.84 | -3.8 | -22.0 | 292.7 | 1.16e-09 | 435.4 | 96% pitch + tick + bass echo
Shrewsbury SMS-01 | short-barrel | 52613 / 1096.10 | -1.86 | -0.8 | -20.3 | 2142.2 | 1.76e-07 | 151.7 | low trim + tick + snap
Shrewsbury SMS-01 | match-barrel | 52613 / 1096.10 | -2.44 | -2.4 | -23.7 | 1176.7 | 1.95e-06 | 361.3 | early fade + tick + shelf
Vom Feuer VF-G1 | base | 23742 / 494.62 | -3.50 | -3.5 | -21.9 | 996.5 | 2.48e-04 | 121.5 | resampled reference
Vom Feuer VF-G1 | suppressor | 23742 / 494.62 | -12.04 | -12.0 | -30.8 | 176.7 | 7.47e-07 | 85.9 | 700 Hz lowpass + tick + hiss
Vom Feuer VF-G1 | oilcan | 23742 / 494.62 | -9.44 | -9.4 | -27.9 | 514.6 | 1.41e-08 | 121.6 | lowpass + tick + 1260 Hz ring + taps
Vom Feuer VF-G1 | brake | 23742 / 494.62 | -1.16 | -1.1 | -17.4 | 1816.9 | 7.65e-07 | 130.0 | 120 Hz highpass + tick + crack + slap
Vom Feuer VF-G1 | compensator | 23742 / 494.62 | -1.66 | -0.9 | -19.5 | 2915.8 | 1.90e-06 | 54.8 | 200 Hz highpass + tick + short crack
Vom Feuer VF-G1 | flashhider | 23742 / 494.62 | -3.44 | -3.4 | -21.9 | 1220.2 | 2.06e-08 | 121.4 | treble lift + tick + air
Vom Feuer VF-G1 | long-barrel | 23742 / 494.62 | -1.93 | -1.9 | -20.1 | 219.3 | 1.03e-08 | 128.5 | 96% pitch + tick + bass echo
Vom Feuer VF-G1 | short-barrel | 23742 / 494.62 | -1.16 | -0.7 | -18.6 | 1635.0 | 1.94e-06 | 65.2 | low trim + tick + snap
Vom Feuer VF-G1 | match-barrel | 23742 / 494.62 | -2.84 | -2.8 | -21.9 | 1053.4 | 1.21e-06 | 120.8 | early fade + tick + shelf
Vom Feuer VF5 | base | 29853 / 621.94 | -3.00 | -2.7 | -24.0 | 1901.0 | 1.43e-04 | 120.7 | resampled reference
Vom Feuer VF5 | suppressor | 29853 / 621.94 | -10.54 | -10.5 | -33.0 | 281.6 | 2.11e-06 | 101.9 | 700 Hz lowpass + tick + hiss
Vom Feuer VF5 | oilcan | 29853 / 621.94 | -8.54 | -8.5 | -30.0 | 670.2 | 1.11e-07 | 117.6 | lowpass + tick + 1260 Hz ring + taps
Vom Feuer VF5 | brake | 29853 / 621.94 | -1.16 | -1.2 | -19.5 | 2384.4 | 1.82e-06 | 128.3 | 120 Hz highpass + tick + crack + slap
Vom Feuer VF5 | compensator | 29853 / 621.94 | -1.16 | -0.6 | -21.7 | 2415.0 | 1.25e-06 | 44.4 | 200 Hz highpass + tick + short crack
Vom Feuer VF5 | flashhider | 29853 / 621.94 | -2.14 | -2.1 | -24.0 | 2205.8 | 9.40e-08 | 121.3 | treble lift + tick + air
Vom Feuer VF5 | long-barrel | 29853 / 621.94 | -1.16 | -1.1 | -22.3 | 455.2 | 2.66e-08 | 124.0 | 96% pitch + tick + bass echo
Vom Feuer VF5 | short-barrel | 29853 / 621.94 | -1.56 | -0.6 | -20.6 | 2410.2 | 1.95e-06 | 92.4 | low trim + tick + snap
Vom Feuer VF5 | match-barrel | 29853 / 621.94 | -2.74 | -2.6 | -24.0 | 2044.4 | 8.91e-07 | 118.4 | early fade + tick + shelf
Vom Feuer VF5C | base | 29453 / 613.60 | -3.38 | -3.1 | -23.7 | 2171.5 | 1.87e-04 | 125.2 | resampled reference
Vom Feuer VF5C | suppressor | 29453 / 613.60 | -10.44 | -10.4 | -32.7 | 292.0 | 1.83e-06 | 121.0 | 700 Hz lowpass + tick + hiss
Vom Feuer VF5C | oilcan | 29453 / 613.60 | -7.94 | -7.9 | -29.7 | 696.7 | 3.17e-07 | 124.4 | lowpass + tick + 1260 Hz ring + taps
Vom Feuer VF5C | brake | 29453 / 613.60 | -1.16 | -0.9 | -19.2 | 2445.6 | 4.69e-07 | 133.2 | 120 Hz highpass + tick + crack + slap
Vom Feuer VF5C | compensator | 29453 / 613.60 | -1.16 | -1.0 | -21.4 | 2532.2 | 4.70e-06 | 42.4 | 200 Hz highpass + tick + short crack
Vom Feuer VF5C | flashhider | 29453 / 613.60 | -3.04 | -2.5 | -23.7 | 2516.8 | 9.12e-08 | 125.8 | treble lift + tick + air
Vom Feuer VF5C | long-barrel | 29453 / 613.60 | -1.16 | -1.1 | -22.0 | 534.6 | 1.04e-09 | 129.0 | 96% pitch + tick + bass echo
Vom Feuer VF5C | short-barrel | 29453 / 613.60 | -2.76 | -0.6 | -20.4 | 2606.3 | 1.01e-06 | 100.9 | low trim + tick + snap
Vom Feuer VF5C | match-barrel | 29453 / 613.60 | -3.54 | -3.1 | -23.7 | 2329.8 | 1.99e-06 | 124.5 | early fade + tick + shelf
Wortham W-14 | base | 30749 / 640.60 | -2.34 | -2.3 | -24.2 | 640.4 | 4.98e-04 | 126.5 | resampled reference
Wortham W-14 | suppressor | 30749 / 640.60 | -11.65 | -11.6 | -33.2 | 192.3 | 3.15e-07 | 96.3 | 700 Hz lowpass + tick + hiss
Wortham W-14 | oilcan | 30749 / 640.60 | -9.04 | -9.0 | -30.2 | 526.4 | 2.53e-06 | 119.1 | lowpass + tick + 1260 Hz ring + taps
Wortham W-14 | brake | 30749 / 640.60 | -1.16 | -1.1 | -19.7 | 1230.6 | 1.66e-06 | 136.3 | 120 Hz highpass + tick + crack + slap
Wortham W-14 | compensator | 30749 / 640.60 | -1.16 | -0.8 | -21.8 | 1805.1 | 4.58e-06 | 30.8 | 200 Hz highpass + tick + short crack
Wortham W-14 | flashhider | 30749 / 640.60 | -2.64 | -2.4 | -24.2 | 873.1 | 2.18e-08 | 124.6 | treble lift + tick + air
Wortham W-14 | long-barrel | 30749 / 640.60 | -1.16 | -1.1 | -22.5 | 196.8 | 1.98e-08 | 155.5 | 96% pitch + tick + bass echo
Wortham W-14 | short-barrel | 30749 / 640.60 | -1.16 | -0.8 | -20.8 | 1234.3 | 1.71e-06 | 69.7 | low trim + tick + snap
Wortham W-14 | match-barrel | 30749 / 640.60 | -2.64 | -2.6 | -24.2 | 693.9 | 3.08e-07 | 117.8 | early fade + tick + shelf
Wortham W-22 | base | 35959 / 749.15 | -6.43 | -6.4 | -27.5 | 916.5 | 9.16e-05 | 184.5 | resampled reference
Wortham W-22 | suppressor | 35959 / 749.15 | -16.43 | -16.4 | -36.5 | 228.3 | 2.19e-06 | 102.2 | 700 Hz lowpass + tick + hiss
Wortham W-22 | oilcan | 35959 / 749.15 | -13.33 | -13.3 | -33.5 | 489.3 | 6.75e-07 | 122.5 | lowpass + tick + 1260 Hz ring + taps
Wortham W-22 | brake | 35959 / 749.15 | -4.54 | -4.5 | -23.0 | 1311.9 | 2.75e-06 | 200.1 | 120 Hz highpass + tick + crack + slap
Wortham W-22 | compensator | 35959 / 749.15 | -4.14 | -4.0 | -25.1 | 2373.0 | 1.27e-08 | 40.2 | 200 Hz highpass + tick + short crack
Wortham W-22 | flashhider | 35959 / 749.15 | -5.84 | -5.7 | -27.5 | 1111.1 | 4.84e-08 | 184.0 | treble lift + tick + air
Wortham W-22 | long-barrel | 35959 / 749.15 | -4.23 | -4.2 | -25.8 | 305.9 | 8.49e-09 | 145.1 | 96% pitch + tick + bass echo
Wortham W-22 | short-barrel | 35959 / 749.15 | -5.54 | -5.5 | -24.0 | 1766.8 | 6.04e-07 | 67.8 | low trim + tick + snap
Wortham W-22 | match-barrel | 35959 / 749.15 | -6.24 | -6.2 | -27.5 | 947.7 | 2.50e-07 | 141.8 | early fade + tick + shelf
Wortham WCR1 | base | 26519 / 552.48 | -3.89 | -3.8 | -23.0 | 899.4 | 7.59e-05 | 215.5 | resampled reference
Wortham WCR1 | suppressor | 26519 / 552.48 | -13.94 | -13.9 | -32.0 | 176.3 | 4.97e-07 | 143.2 | 700 Hz lowpass + tick + hiss
Wortham WCR1 | oilcan | 26519 / 552.48 | -11.64 | -11.6 | -29.0 | 370.1 | 3.77e-07 | 162.1 | lowpass + tick + 1260 Hz ring + taps
Wortham WCR1 | brake | 26519 / 552.48 | -1.44 | -1.4 | -18.5 | 1588.1 | 2.42e-07 | 241.9 | 120 Hz highpass + tick + crack + slap
Wortham WCR1 | compensator | 26519 / 552.48 | -1.16 | -0.8 | -20.7 | 2501.0 | 6.28e-06 | 52.2 | 200 Hz highpass + tick + short crack
Wortham WCR1 | flashhider | 26519 / 552.48 | -3.94 | -3.9 | -23.0 | 1120.1 | 3.68e-08 | 212.5 | treble lift + tick + air
Wortham WCR1 | long-barrel | 26519 / 552.48 | -3.64 | -3.6 | -21.3 | 215.6 | 1.96e-08 | 213.8 | 96% pitch + tick + bass echo
Wortham WCR1 | short-barrel | 26519 / 552.48 | -1.16 | -0.7 | -19.7 | 2004.0 | 3.41e-06 | 124.8 | low trim + tick + snap
Wortham WCR1 | match-barrel | 26519 / 552.48 | -3.84 | -3.6 | -23.0 | 942.6 | 1.70e-06 | 172.3 | early fade + tick + shelf

## Pair checks
1232 shipped pairs, ascending margin. Require 120 Hz or 5 percentage points total variation (half summed absolute band differences). Require both within suppressor, oilcan and flashhider. Welch power bands split at 250, 700, 1500, 2500, 4500 and 7000 Hz. Thresholds are engineering choices, not perceptual guarantees.

Source | A | B | Hz gap | TV pp | Margin
---|---|---|---|---|---
Scorpio Akulus | suppressor | oilcan | 135.47 | 11.51 | 1.129
Scorpio Akulus | suppressor | long-barrel | 51.94 | 5.65 | 1.130
Vom Feuer VF5C | flashhider | short-barrel | 89.48 | 6.10 | 1.220
Goodwin Comshot 12 | suppressor | oilcan | 146.49 | 12.86 | 1.221
Fairview Kalinga .50 | suppressor | long-barrel | 14.33 | 6.37 | 1.274
Vom Feuer VF5C | brake | match-barrel | 115.78 | 6.46 | 1.292
Shrewsbury Drifter | suppressor | oilcan | 158.82 | 14.93 | 1.323
Mason & Keen Shortstraw | flashhider | short-barrel | 160.67 | 4.22 | 1.339
Vom Feuer VF5C | brake | short-barrel | 160.69 | 6.01 | 1.339
Vom Feuer VF5 | flashhider | match-barrel | 161.44 | 2.00 | 1.345
Klose K17 | flashhider | match-barrel | 161.56 | 2.06 | 1.346
Fairview FF-SR | flashhider | match-barrel | 162.23 | 2.31 | 1.352
Wortham W-22 | flashhider | match-barrel | 163.38 | 2.29 | 1.362
Hillinger M306 | flashhider | match-barrel | 163.73 | 4.66 | 1.364
Fairview Kalinga .50 | flashhider | match-barrel | 164.18 | 2.38 | 1.368
Shrewsbury SMS-01 | suppressor | oilcan | 166.05 | 19.30 | 1.384
Vom Feuer VF-G1 | flashhider | match-barrel | 166.83 | 2.06 | 1.390
Hawk & Little Mediator | flashhider | match-barrel | 167.12 | 2.61 | 1.393
Girardi ES9 | flashhider | match-barrel | 167.16 | 2.62 | 1.393
Hawk & Little Mediator | suppressor | oilcan | 167.45 | 14.48 | 1.395
Mason & Keen Longshot | flashhider | match-barrel | 167.49 | 2.16 | 1.396
Girardi Verro | flashhider | short-barrel | 167.55 | 3.56 | 1.396
AdB PD-90 | flashhider | match-barrel | 167.57 | 2.36 | 1.396
Goodwin Comshot 12 | flashhider | match-barrel | 167.72 | 2.57 | 1.398
Kozlov KVGA-12 | suppressor | long-barrel | 26.41 | 7.00 | 1.399
Girardi AZ1200 | suppressor | long-barrel | 51.43 | 7.01 | 1.402
Fortune & Son Gorse 425 | suppressor | oilcan | 168.26 | 15.03 | 1.402
Mason & Keen Shortstraw | flashhider | match-barrel | 168.99 | 2.09 | 1.408
Klose K17 | suppressor | long-barrel | 21.01 | 7.06 | 1.411
Girardi AZ1200 | flashhider | match-barrel | 169.79 | 2.40 | 1.415
Scorpio Akulus | flashhider | match-barrel | 170.14 | 3.38 | 1.418
Girardi Verro | flashhider | match-barrel | 170.45 | 2.67 | 1.420
BZI Vatra | flashhider | match-barrel | 171.13 | 2.41 | 1.426
Hillinger Heathen | flashhider | match-barrel | 171.43 | 2.46 | 1.429
Shrewsbury Hobo | flashhider | match-barrel | 171.77 | 2.21 | 1.431
Duke 556 | flashhider | match-barrel | 171.97 | 2.21 | 1.433
Kozlov Hind | flashhider | match-barrel | 172.39 | 2.68 | 1.437
Hawk & Little .38 | flashhider | match-barrel | 172.42 | 4.02 | 1.437
Goodwin LMG 6 | flashhider | match-barrel | 173.58 | 3.19 | 1.447
Schlamm DW-9 | flashhider | match-barrel | 174.03 | 2.37 | 1.450
Shrewsbury Hobo | suppressor | oilcan | 174.55 | 15.76 | 1.455
Hawk & Little Mediator | suppressor | long-barrel | 73.20 | 7.28 | 1.456
Fortune & Son Moreland 850 | flashhider | short-barrel | 130.62 | 7.29 | 1.457
Girardi Super400 | flashhider | match-barrel | 175.22 | 2.72 | 1.460
Hawk & Little Morgan | flashhider | match-barrel | 176.28 | 2.36 | 1.469
Wortham WCR1 | flashhider | match-barrel | 177.48 | 2.20 | 1.479
Hillinger M306 TMR | flashhider | match-barrel | 177.96 | 2.22 | 1.483
AdB FRA | flashhider | match-barrel | 178.32 | 2.47 | 1.486
Mason & Keen Longshot | suppressor | long-barrel | 69.91 | 7.43 | 1.487
Girardi ES18 | flashhider | match-barrel | 179.03 | 2.22 | 1.492
Wortham W-14 | flashhider | match-barrel | 179.23 | 2.62 | 1.494
Kozlov KVGA-12 | flashhider | match-barrel | 179.94 | 2.59 | 1.499
Shrewsbury Drifter | flashhider | match-barrel | 180.44 | 2.38 | 1.504
Deever Tech DSG | flashhider | match-barrel | 180.47 | 2.15 | 1.504
Fortune & Son Laird 350 | flashhider | match-barrel | 181.58 | 2.28 | 1.513
Kozlov KZ-59 | flashhider | match-barrel | 183.12 | 2.33 | 1.526
AdB M350 | flashhider | match-barrel | 183.14 | 2.89 | 1.526
BZI Vatra | flashhider | short-barrel | 170.86 | 7.66 | 1.531
Hawk & Little Morgan | suppressor | oilcan | 184.94 | 16.46 | 1.541
Vom Feuer VF5C | flashhider | match-barrel | 186.98 | 2.26 | 1.558
Scorpio Nipper .38 | flashhider | match-barrel | 187.03 | 4.22 | 1.559
Fairview FF-50 | flashhider | match-barrel | 188.02 | 2.52 | 1.567
Fortune & Son Gorse 425 | flashhider | short-barrel | 189.79 | 6.85 | 1.582
Fairview FF-SR | oilcan | flashhider | 190.84 | 24.00 | 1.590
Girardi Super400 | suppressor | long-barrel | 82.16 | 7.95 | 1.591
Hillinger M306 TMR | suppressor | oilcan | 192.06 | 18.00 | 1.601
Vom Feuer VF5C | brake | flashhider | 71.20 | 8.02 | 1.603
Wortham WCR1 | suppressor | oilcan | 193.79 | 17.82 | 1.615
Klose K17 | suppressor | oilcan | 197.11 | 17.40 | 1.643
Fairview FF-50 | suppressor | oilcan | 199.61 | 19.06 | 1.663
Scorpio Nipper .38 | suppressor | long-barrel | 11.42 | 8.47 | 1.693
Hawk & Little Morgan | suppressor | long-barrel | 105.23 | 8.48 | 1.695
Vom Feuer VF5 | flashhider | short-barrel | 204.39 | 5.36 | 1.703
Shrewsbury SM-69 | suppressor | oilcan | 205.54 | 22.34 | 1.713
Wortham W-14 | suppressor | long-barrel | 4.49 | 8.60 | 1.721
Shrewsbury Hobo | suppressor | long-barrel | 53.75 | 8.67 | 1.735
Duke 556 | suppressor | long-barrel | 13.92 | 8.80 | 1.760
Hillinger Heathen | flashhider | short-barrel | 205.16 | 8.85 | 1.771
Fairview FF-50 | suppressor | long-barrel | 14.60 | 8.86 | 1.773
Goodwin Comshot 12 | suppressor | long-barrel | 42.51 | 8.95 | 1.790
Girardi AZ1200 | oilcan | flashhider | 215.94 | 16.22 | 1.799
Vom Feuer VF-G1 | suppressor | long-barrel | 42.62 | 9.10 | 1.820
Mason & Keen Shortstraw | suppressor | oilcan | 218.64 | 19.11 | 1.822
Girardi Super400 | suppressor | oilcan | 218.74 | 19.17 | 1.823
Girardi AZ1200 | flashhider | short-barrel | 219.31 | 5.89 | 1.828
Girardi ES18 | suppressor | long-barrel | 24.46 | 9.18 | 1.837
Hillinger M306 | suppressor | oilcan | 224.28 | 21.53 | 1.869
Fortune & Son Gorse 425 | suppressor | long-barrel | 93.26 | 9.37 | 1.873
Vom Feuer VF5 | brake | short-barrel | 25.88 | 9.46 | 1.892
Goodwin Comshot 12 | oilcan | flashhider | 458.29 | 9.66 | 1.931
Mason & Keen Shortstraw | suppressor | long-barrel | 112.94 | 9.82 | 1.964
Scorpio Nipper .38 | oilcan | flashhider | 239.31 | 24.40 | 1.994
Goodwin LMG 6 | suppressor | oilcan | 243.38 | 26.99 | 2.028
Mason & Keen Longshot | suppressor | oilcan | 248.52 | 21.20 | 2.071
Fortune & Son Laird 350 | suppressor | long-barrel | 72.94 | 10.38 | 2.076
Shrewsbury Hobo | brake | short-barrel | 149.52 | 10.52 | 2.103
Fairview Kalinga .50 | suppressor | oilcan | 252.47 | 21.96 | 2.104
Shrewsbury SMS-01 | flashhider | match-barrel | 254.57 | 3.09 | 2.121
Girardi Verro | suppressor | oilcan | 255.76 | 23.64 | 2.131
Fortune & Son Moreland 850 | suppressor | long-barrel | 110.91 | 10.68 | 2.135
Hawk & Little .38 | suppressor | oilcan | 257.59 | 24.45 | 2.147
Wortham W-22 | suppressor | oilcan | 261.00 | 24.59 | 2.175
Girardi AZ1200 | suppressor | oilcan | 263.21 | 23.77 | 2.193
BZI Vatra | brake | short-barrel | 192.10 | 11.16 | 2.231
Fairview FF-SR | suppressor | long-barrel | 10.34 | 11.18 | 2.236
Fortune & Son Moreland 850 | suppressor | oilcan | 269.34 | 24.02 | 2.244
Girardi ES9 | suppressor | long-barrel | 3.14 | 11.25 | 2.249
Girardi Super400 | oilcan | match-barrel | 252.88 | 11.25 | 2.250
AdB PD-90 | suppressor | oilcan | 270.55 | 25.64 | 2.255
Hawk & Little .38 | suppressor | long-barrel | 107.23 | 11.28 | 2.257
Girardi AZ1200 | long-barrel | match-barrel | 257.93 | 11.33 | 2.265
Shrewsbury SM-69 | flashhider | match-barrel | 273.11 | 3.56 | 2.276
Girardi Verro | oilcan | flashhider | 274.99 | 14.83 | 2.292
Vom Feuer VF5C | short-barrel | match-barrel | 276.47 | 6.56 | 2.304
Shrewsbury Drifter | brake | short-barrel | 276.80 | 7.75 | 2.307
Girardi ES18 | suppressor | oilcan | 279.01 | 26.20 | 2.325
Scorpio Akulus | oilcan | flashhider | 489.31 | 11.70 | 2.340
Kozlov KVGA-12 | oilcan | flashhider | 281.57 | 20.08 | 2.346
AdB M350 | suppressor | oilcan | 283.24 | 27.13 | 2.360
Duke 556 | suppressor | oilcan | 285.94 | 25.39 | 2.383
Hillinger M306 | suppressor | long-barrel | 85.12 | 11.96 | 2.393
Shrewsbury Drifter | suppressor | long-barrel | 51.63 | 12.10 | 2.421
Goodwin Comshot 12 | oilcan | match-barrel | 290.57 | 8.19 | 2.421
Fortune & Son Laird 350 | suppressor | oilcan | 290.75 | 26.85 | 2.423
Girardi Super400 | oilcan | flashhider | 428.09 | 12.16 | 2.432
Kozlov KVGA-12 | suppressor | oilcan | 291.91 | 26.23 | 2.433
Fairview FF-50 | brake | short-barrel | 292.35 | 9.54 | 2.436
Klose K17 | flashhider | short-barrel | 294.29 | 7.31 | 2.452
Shrewsbury Hobo | oilcan | flashhider | 507.56 | 12.30 | 2.460
Hillinger Heathen | suppressor | oilcan | 297.25 | 29.45 | 2.477
Hawk & Little Morgan | oilcan | flashhider | 492.68 | 12.50 | 2.499
Scorpio Akulus | oilcan | long-barrel | 83.53 | 12.55 | 2.510
Hillinger Heathen | brake | short-barrel | 58.48 | 12.88 | 2.577
Hillinger Heathen | brake | compensator | 148.68 | 12.91 | 2.582
Vom Feuer VF5 | brake | flashhider | 178.51 | 12.92 | 2.584
Scorpio Nipper .38 | suppressor | flashhider | 558.15 | 13.04 | 2.609
Fairview Kalinga .50 | oilcan | flashhider | 313.12 | 17.10 | 2.609
Fortune & Son Laird 350 | flashhider | short-barrel | 315.53 | 9.95 | 2.629
Fortune & Son Moreland 850 | flashhider | match-barrel | 315.78 | 4.60 | 2.632
Girardi ES9 | suppressor | oilcan | 316.24 | 30.10 | 2.635
Hawk & Little Morgan | oilcan | match-barrel | 316.40 | 10.78 | 2.637
Scorpio Nipper .38 | suppressor | oilcan | 318.84 | 29.29 | 2.657
Scorpio Akulus | oilcan | match-barrel | 319.17 | 9.07 | 2.660
Fairview FF-SR | suppressor | oilcan | 319.49 | 30.06 | 2.662
Mason & Keen Shortstraw | oilcan | match-barrel | 321.67 | 12.12 | 2.681
Fairview Kalinga .50 | suppressor | flashhider | 565.60 | 13.51 | 2.703
Girardi AZ1200 | suppressor | match-barrel | 309.35 | 13.57 | 2.714
Mason & Keen Shortstraw | oilcan | flashhider | 490.66 | 13.60 | 2.720
Shrewsbury Drifter | oilcan | flashhider | 589.56 | 13.65 | 2.731
Mason & Keen Shortstraw | short-barrel | match-barrel | 329.65 | 5.78 | 2.747
Fortune & Son Gorse 425 | flashhider | match-barrel | 329.90 | 4.15 | 2.749
Kozlov Hind | brake | short-barrel | 39.14 | 13.85 | 2.771
Mason & Keen Longshot | oilcan | flashhider | 482.14 | 13.90 | 2.781
Wortham W-14 | suppressor | oilcan | 334.10 | 31.11 | 2.784
Fairview FF-50 | oilcan | flashhider | 530.22 | 13.92 | 2.784
Mason & Keen Longshot | oilcan | match-barrel | 314.66 | 13.99 | 2.798
Shrewsbury Hobo | oilcan | match-barrel | 335.79 | 10.92 | 2.798
Deever Tech DSG | suppressor | oilcan | 336.09 | 31.85 | 2.801
Schlamm DW-9 | suppressor | oilcan | 337.04 | 31.33 | 2.809
Hillinger M306 TMR | suppressor | long-barrel | 59.39 | 14.07 | 2.814
Vom Feuer VF-G1 | suppressor | oilcan | 337.91 | 30.57 | 2.816
Girardi Verro | short-barrel | match-barrel | 338.00 | 4.70 | 2.817
Klose K17 | oilcan | flashhider | 485.71 | 14.10 | 2.820
Vom Feuer VF5 | brake | match-barrel | 339.94 | 11.71 | 2.833
BZI Vatra | short-barrel | match-barrel | 341.99 | 8.37 | 2.850
Fairview FF-50 | oilcan | match-barrel | 342.20 | 13.20 | 2.852
Klose K17 | oilcan | match-barrel | 324.15 | 14.26 | 2.852
Klose K17 | suppressor | flashhider | 682.82 | 14.35 | 2.870
Fortune & Son Gorse 425 | oilcan | flashhider | 710.71 | 14.42 | 2.885
Wortham W-14 | oilcan | flashhider | 346.71 | 25.05 | 2.889
Fairview FF-SR | suppressor | match-barrel | 348.10 | 13.26 | 2.901
Hillinger M306 | brake | short-barrel | 266.03 | 14.57 | 2.914
Deever Tech DSG | suppressor | long-barrel | 140.47 | 14.58 | 2.917
Kozlov Hind | suppressor | long-barrel | 34.44 | 14.78 | 2.956
Deever Tech DSG | brake | short-barrel | 181.26 | 14.80 | 2.961
Girardi Verro | oilcan | match-barrel | 104.53 | 14.82 | 2.964
Fortune & Son Gorse 425 | oilcan | long-barrel | 75.00 | 14.89 | 2.978
Fairview FF-SR | suppressor | flashhider | 510.33 | 14.93 | 2.987
AdB M350 | suppressor | long-barrel | 33.52 | 14.99 | 2.998
Wortham W-14 | flashhider | short-barrel | 361.16 | 8.44 | 3.010
Hillinger M306 TMR | brake | short-barrel | 362.44 | 14.33 | 3.020
Hawk & Little .38 | oilcan | flashhider | 509.56 | 15.15 | 3.030
Fortune & Son Gorse 425 | brake | short-barrel | 90.98 | 15.18 | 3.036
Vom Feuer VF5 | short-barrel | match-barrel | 365.82 | 6.07 | 3.049
Kozlov KVGA-12 | long-barrel | match-barrel | 367.13 | 13.47 | 3.059
Kozlov KZ-59 | brake | short-barrel | 369.07 | 12.27 | 3.076
Girardi AZ1200 | suppressor | flashhider | 479.14 | 15.39 | 3.078
Wortham W-14 | suppressor | flashhider | 680.81 | 15.40 | 3.080
Kozlov KVGA-12 | suppressor | flashhider | 573.48 | 15.40 | 3.081
Scorpio Nipper .38 | suppressor | match-barrel | 371.12 | 11.09 | 3.093
Girardi Verro | suppressor | long-barrel | 79.65 | 15.51 | 3.103
Vom Feuer VF5 | brake | compensator | 30.63 | 15.52 | 3.103
AdB FRA | brake | short-barrel | 227.60 | 15.53 | 3.107
Wortham W-22 | suppressor | long-barrel | 77.56 | 15.65 | 3.130
Fortune & Son Laird 350 | oilcan | match-barrel | 341.39 | 15.65 | 3.131
Hillinger Heathen | short-barrel | match-barrel | 376.58 | 9.37 | 3.138
Hawk & Little .38 | oilcan | match-barrel | 337.14 | 15.81 | 3.162
Schlamm DW-9 | suppressor | long-barrel | 73.44 | 15.82 | 3.164
Fortune & Son Gorse 425 | oilcan | match-barrel | 380.81 | 10.67 | 3.173
Wortham WCR1 | oilcan | flashhider | 750.07 | 15.93 | 3.186
Scorpio Nipper .38 | long-barrel | match-barrel | 382.54 | 13.30 | 3.188
Fortune & Son Laird 350 | oilcan | flashhider | 522.96 | 15.95 | 3.190
Shrewsbury SM-69 | brake | short-barrel | 384.64 | 10.79 | 3.205
Schlamm DW-9 | brake | short-barrel | 268.93 | 16.03 | 3.207
Hawk & Little Morgan | oilcan | long-barrel | 79.71 | 16.05 | 3.210
Hawk & Little Mediator | oilcan | long-barrel | 94.25 | 16.06 | 3.213
Fairview Kalinga .50 | long-barrel | match-barrel | 387.09 | 13.99 | 3.226
Vom Feuer VF5 | suppressor | oilcan | 388.65 | 38.72 | 3.239
Goodwin Comshot 12 | oilcan | long-barrel | 103.98 | 16.19 | 3.239
Wortham WCR1 | suppressor | long-barrel | 39.30 | 16.21 | 3.241
Girardi AZ1200 | short-barrel | match-barrel | 389.10 | 7.60 | 3.242
Girardi Super400 | long-barrel | match-barrel | 389.45 | 12.97 | 3.245
Wortham W-14 | brake | short-barrel | 3.73 | 16.23 | 3.246
Kozlov KVGA-12 | suppressor | match-barrel | 393.54 | 13.77 | 3.279
Hillinger M306 | oilcan | flashhider | 635.52 | 16.50 | 3.299
Hawk & Little Morgan | long-barrel | match-barrel | 396.11 | 14.31 | 3.301
Girardi AZ1200 | oilcan | match-barrel | 46.15 | 16.52 | 3.303
Hillinger M306 TMR | oilcan | flashhider | 817.01 | 16.55 | 3.310
Girardi Super400 | oilcan | long-barrel | 136.58 | 16.64 | 3.328
Fairview Kalinga .50 | suppressor | match-barrel | 401.42 | 11.71 | 3.345
Mason & Keen Shortstraw | oilcan | long-barrel | 105.70 | 16.75 | 3.350
Goodwin LMG 6 | brake | short-barrel | 186.64 | 16.78 | 3.355
Scorpio Akulus | long-barrel | match-barrel | 402.70 | 14.87 | 3.356
Girardi Verro | long-barrel | match-barrel | 280.64 | 16.78 | 3.356
AdB FRA | suppressor | long-barrel | 42.95 | 16.83 | 3.366
Fairview FF-SR | long-barrel | match-barrel | 358.44 | 16.86 | 3.371
Vom Feuer VF5C | suppressor | oilcan | 404.73 | 41.23 | 3.373
Girardi Verro | suppressor | match-barrel | 360.30 | 16.98 | 3.397
Fairview FF-50 | suppressor | flashhider | 729.84 | 17.03 | 3.406
Shrewsbury Drifter | oilcan | match-barrel | 409.12 | 12.56 | 3.409
Vom Feuer VF-G1 | flashhider | short-barrel | 414.81 | 10.71 | 3.457
Fairview Kalinga .50 | oilcan | match-barrel | 148.95 | 17.29 | 3.457
Wortham WCR1 | brake | short-barrel | 415.87 | 16.59 | 3.466
BZI Vatra | suppressor | oilcan | 416.95 | 39.75 | 3.475
Girardi ES9 | flashhider | short-barrel | 421.61 | 8.70 | 3.513
Fortune & Son Moreland 850 | oilcan | flashhider | 730.67 | 17.57 | 3.514
Kozlov KZ-59 | suppressor | long-barrel | 69.13 | 17.63 | 3.526
Shrewsbury SMS-01 | brake | short-barrel | 423.19 | 10.00 | 3.527
Goodwin Comshot 12 | long-barrel | match-barrel | 394.55 | 17.63 | 3.527
BZI Vatra | suppressor | long-barrel | 214.34 | 17.73 | 3.546
Mason & Keen Shortstraw | long-barrel | match-barrel | 427.37 | 13.76 | 3.561
Girardi ES9 | suppressor | flashhider | 760.24 | 17.81 | 3.563
Girardi AZ1200 | flashhider | long-barrel | 427.71 | 13.08 | 3.564
Kozlov KZ-59 | brake | flashhider | 371.60 | 17.87 | 3.573
Vom Feuer VF5 | suppressor | long-barrel | 173.68 | 17.88 | 3.577
Girardi AZ1200 | oilcan | short-barrel | 435.24 | 17.48 | 3.627
Goodwin LMG 6 | compensator | short-barrel | 74.33 | 18.15 | 3.631
Kozlov Hind | flashhider | short-barrel | 436.98 | 11.28 | 3.641
Goodwin Comshot 12 | suppressor | match-barrel | 437.07 | 16.45 | 3.642
Girardi ES18 | flashhider | short-barrel | 437.54 | 7.34 | 3.646
Goodwin Comshot 12 | suppressor | flashhider | 604.79 | 18.32 | 3.665
Shrewsbury Hobo | oilcan | long-barrel | 120.80 | 18.34 | 3.669
BZI Vatra | brake | flashhider | 362.96 | 18.36 | 3.673
Fortune & Son Moreland 850 | oilcan | match-barrel | 414.88 | 18.37 | 3.674
Kozlov Hind | suppressor | oilcan | 442.21 | 43.83 | 3.685
Girardi Verro | oilcan | short-barrel | 442.53 | 16.67 | 3.688
Girardi ES9 | oilcan | flashhider | 444.00 | 23.56 | 3.700
Fortune & Son Moreland 850 | short-barrel | match-barrel | 446.40 | 11.79 | 3.720
Kozlov KZ-59 | suppressor | oilcan | 446.51 | 44.76 | 3.721
Deever Tech DSG | flashhider | short-barrel | 446.96 | 14.86 | 3.725
Duke 556 | suppressor | flashhider | 905.53 | 18.73 | 3.747
Shrewsbury Hobo | suppressor | flashhider | 682.11 | 18.77 | 3.754
Girardi Verro | flashhider | long-barrel | 451.10 | 18.49 | 3.759
Scorpio Akulus | suppressor | match-barrel | 454.64 | 16.15 | 3.789
Scorpio Akulus | suppressor | flashhider | 624.78 | 18.95 | 3.790
Wortham W-22 | brake | short-barrel | 454.81 | 16.13 | 3.790
Vom Feuer VF5C | brake | compensator | 86.58 | 18.99 | 3.798
Fortune & Son Gorse 425 | long-barrel | match-barrel | 455.81 | 14.84 | 3.798
Klose K17 | short-barrel | match-barrel | 455.85 | 9.01 | 3.799
Shrewsbury Hobo | long-barrel | match-barrel | 456.59 | 16.37 | 3.805
Shrewsbury Hobo | flashhider | short-barrel | 456.80 | 18.28 | 3.807
Hillinger M306 | brake | flashhider | 297.41 | 19.11 | 3.821
Fairview Kalinga .50 | flashhider | short-barrel | 458.85 | 6.43 | 3.824
Girardi Super400 | suppressor | flashhider | 646.83 | 19.17 | 3.834
Girardi Verro | suppressor | flashhider | 530.75 | 19.22 | 3.845
Wortham W-22 | brake | match-barrel | 364.26 | 19.31 | 3.862
AdB M350 | brake | short-barrel | 43.19 | 19.34 | 3.868
Mason & Keen Longshot | suppressor | flashhider | 730.67 | 19.37 | 3.873
Wortham W-22 | brake | flashhider | 200.87 | 19.45 | 3.889
Shrewsbury SM-69 | brake | flashhider | 165.55 | 19.45 | 3.891
AdB FRA | suppressor | oilcan | 467.33 | 45.54 | 3.894
Hillinger Heathen | brake | match-barrel | 435.06 | 19.52 | 3.904
Girardi Super400 | suppressor | match-barrel | 471.62 | 17.01 | 3.930
Hillinger M306 | oilcan | match-barrel | 471.79 | 13.55 | 3.932
Shrewsbury SM-69 | brake | match-barrel | 438.66 | 19.70 | 3.941
BZI Vatra | brake | compensator | 473.23 | 10.87 | 3.944
Goodwin Comshot 12 | flashhider | short-barrel | 473.42 | 14.05 | 3.945
Shrewsbury Drifter | oilcan | long-barrel | 107.19 | 19.83 | 3.967
Girardi Super400 | flashhider | short-barrel | 476.40 | 11.03 | 3.970
Shrewsbury SM-69 | suppressor | long-barrel | 76.11 | 20.07 | 4.014
Vom Feuer VF5C | compensator | short-barrel | 74.11 | 20.08 | 4.016
Hillinger Heathen | compensator | short-barrel | 207.16 | 20.11 | 4.022
Hawk & Little Mediator | oilcan | flashhider | 1313.76 | 20.18 | 4.035
Fortune & Son Moreland 850 | brake | short-barrel | 236.95 | 20.20 | 4.040
Kozlov KVGA-12 | oilcan | match-barrel | 101.63 | 20.20 | 4.041
AdB M350 | oilcan | flashhider | 835.69 | 20.23 | 4.046
Hawk & Little .38 | long-barrel | match-barrel | 487.49 | 14.51 | 4.062
Hawk & Little .38 | brake | short-barrel | 435.23 | 20.38 | 4.076
Hawk & Little Morgan | suppressor | flashhider | 677.62 | 20.43 | 4.086
Wortham W-22 | oilcan | flashhider | 621.76 | 20.46 | 4.091
Vom Feuer VF-G1 | brake | short-barrel | 181.90 | 20.49 | 4.097
Girardi ES18 | oilcan | flashhider | 905.53 | 20.52 | 4.104
Mason & Keen Longshot | long-barrel | match-barrel | 493.27 | 15.69 | 4.111
Vom Feuer VF-G1 | suppressor | flashhider | 1043.56 | 20.59 | 4.118
Hillinger Heathen | brake | flashhider | 263.64 | 20.66 | 4.132
Klose K17 | oilcan | long-barrel | 176.10 | 20.67 | 4.134
Shrewsbury Drifter | suppressor | flashhider | 748.38 | 20.67 | 4.135
Wortham W-22 | oilcan | match-barrel | 458.38 | 20.70 | 4.139
Wortham W-14 | long-barrel | match-barrel | 497.09 | 13.80 | 4.142
Fortune & Son Laird 350 | short-barrel | match-barrel | 497.11 | 11.11 | 4.143
Duke 556 | oilcan | match-barrel | 447.62 | 20.72 | 4.145
Hawk & Little Mediator | brake | short-barrel | 19.97 | 20.75 | 4.150
Duke 556 | oilcan | flashhider | 619.60 | 20.75 | 4.151
Mason & Keen Shortstraw | suppressor | flashhider | 709.30 | 20.77 | 4.154
Goodwin LMG 6 | suppressor | long-barrel | 191.97 | 20.80 | 4.160
Klose K17 | long-barrel | match-barrel | 500.25 | 14.19 | 4.169
Hillinger M306 | oilcan | long-barrel | 139.17 | 20.87 | 4.174
Hawk & Little Morgan | suppressor | match-barrel | 501.34 | 18.74 | 4.178
Wortham W-14 | suppressor | match-barrel | 501.57 | 13.85 | 4.180
Shrewsbury SM-69 | compensator | short-barrel | 339.25 | 21.18 | 4.235
Vom Feuer VF5 | compensator | short-barrel | 4.75 | 21.22 | 4.244
Shrewsbury Hobo | suppressor | match-barrel | 510.34 | 17.48 | 4.253
Girardi ES18 | suppressor | flashhider | 1184.54 | 21.27 | 4.255
Fortune & Son Gorse 425 | brake | flashhider | 280.77 | 21.30 | 4.260
Mason & Keen Longshot | oilcan | long-barrel | 178.61 | 21.36 | 4.272
Shrewsbury Drifter | flashhider | short-barrel | 515.57 | 18.46 | 4.296
Fairview FF-50 | oilcan | long-barrel | 185.01 | 21.48 | 4.297
Shrewsbury Drifter | long-barrel | match-barrel | 516.31 | 20.24 | 4.303
Fortune & Son Gorse 425 | short-barrel | match-barrel | 519.69 | 10.59 | 4.331
Fairview FF-SR | flashhider | long-barrel | 520.67 | 18.35 | 4.339
Klose K17 | suppressor | match-barrel | 521.26 | 12.70 | 4.344
Wortham W-22 | suppressor | flashhider | 882.76 | 21.73 | 4.347
Shrewsbury SMS-01 | compensator | short-barrel | 523.36 | 21.49 | 4.361
Wortham W-14 | brake | flashhider | 357.43 | 21.82 | 4.365
Scorpio Akulus | flashhider | short-barrel | 525.23 | 16.14 | 4.377
AdB M350 | flashhider | short-barrel | 525.25 | 12.90 | 4.377
Fairview FF-50 | brake | flashhider | 380.47 | 21.96 | 4.391
Fairview FF-50 | long-barrel | match-barrel | 527.22 | 16.32 | 4.393
Hillinger M306 | brake | match-barrel | 461.13 | 22.01 | 4.403
Hawk & Little .38 | oilcan | long-barrel | 150.35 | 22.04 | 4.408
Vom Feuer VF5C | compensator | match-barrel | 202.36 | 22.05 | 4.410
Girardi AZ1200 | oilcan | long-barrel | 211.78 | 22.05 | 4.411
BZI Vatra | brake | match-barrel | 534.09 | 17.89 | 4.451
Shrewsbury Drifter | brake | match-barrel | 419.21 | 22.30 | 4.460
Goodwin LMG 6 | oilcan | long-barrel | 51.41 | 22.35 | 4.471
Kozlov Hind | brake | flashhider | 397.84 | 22.50 | 4.501
Mason & Keen Shortstraw | suppressor | match-barrel | 540.31 | 19.13 | 4.503
Wortham W-14 | short-barrel | match-barrel | 540.40 | 10.41 | 4.503
Fairview FF-50 | suppressor | match-barrel | 541.82 | 15.72 | 4.515
Wortham W-14 | brake | match-barrel | 536.67 | 22.71 | 4.543
Hillinger Heathen | suppressor | long-barrel | 170.71 | 22.77 | 4.553
Shrewsbury Drifter | brake | flashhider | 238.78 | 22.77 | 4.554
Shrewsbury SMS-01 | suppressor | long-barrel | 44.70 | 22.79 | 4.557
Kozlov KVGA-12 | flashhider | long-barrel | 547.07 | 15.16 | 4.559
Hillinger M306 TMR | oilcan | long-barrel | 132.68 | 22.84 | 4.569
Fortune & Son Gorse 425 | suppressor | match-barrel | 549.07 | 20.24 | 4.576
Shrewsbury SM-69 | flashhider | short-barrel | 550.19 | 13.35 | 4.585
Fairview Kalinga .50 | flashhider | long-barrel | 551.27 | 15.97 | 4.594
Shrewsbury SMS-01 | brake | flashhider | 287.73 | 23.08 | 4.617
Kozlov KZ-59 | brake | match-barrel | 554.72 | 17.32 | 4.623
Girardi ES18 | brake | short-barrel | 100.91 | 23.17 | 4.634
Vom Feuer VF5 | compensator | match-barrel | 370.57 | 23.19 | 4.637
Hillinger M306 | suppressor | flashhider | 859.80 | 23.23 | 4.646
Girardi Super400 | brake | short-barrel | 50.85 | 23.23 | 4.646
Vom Feuer VF5C | suppressor | long-barrel | 242.67 | 23.24 | 4.648
Hawk & Little .38 | suppressor | flashhider | 767.15 | 23.28 | 4.657
Fortune & Son Laird 350 | long-barrel | match-barrel | 559.20 | 19.19 | 4.660
Goodwin Comshot 12 | flashhider | long-barrel | 562.28 | 19.48 | 4.686
Vom Feuer VF5C | compensator | flashhider | 15.38 | 23.45 | 4.690
Mason & Keen Longshot | suppressor | match-barrel | 563.18 | 17.91 | 4.693
Shrewsbury SMS-01 | oilcan | flashhider | 1017.24 | 23.47 | 4.694
Hillinger M306 | flashhider | short-barrel | 563.44 | 9.30 | 4.695
Girardi Super400 | flashhider | long-barrel | 564.67 | 15.23 | 4.706
Hillinger M306 TMR | suppressor | flashhider | 1009.07 | 23.56 | 4.712
AdB PD-90 | suppressor | long-barrel | 91.89 | 23.58 | 4.716
Mason & Keen Longshot | flashhider | short-barrel | 566.02 | 10.31 | 4.717
Shrewsbury Drifter | suppressor | match-barrel | 567.94 | 19.73 | 4.733
Shrewsbury SM-69 | oilcan | flashhider | 1023.79 | 23.67 | 4.733
Fairview FF-50 | brake | match-barrel | 568.49 | 21.76 | 4.737
Scorpio Nipper .38 | flashhider | long-barrel | 569.57 | 16.96 | 4.746
Fortune & Son Gorse 425 | suppressor | flashhider | 878.97 | 23.75 | 4.749
Kozlov Hind | brake | match-barrel | 570.23 | 20.66 | 4.752
Girardi ES9 | oilcan | match-barrel | 276.84 | 23.82 | 4.764
Shrewsbury SMS-01 | brake | match-barrel | 542.30 | 23.84 | 4.767
Hawk & Little Morgan | flashhider | long-barrel | 572.39 | 16.13 | 4.770
Wortham WCR1 | oilcan | match-barrel | 572.59 | 14.42 | 4.772
Scorpio Akulus | flashhider | long-barrel | 572.84 | 18.06 | 4.774
Fortune & Son Moreland 850 | long-barrel | match-barrel | 573.31 | 14.56 | 4.778
Wortham W-14 | brake | compensator | 574.56 | 19.38 | 4.788
Fortune & Son Laird 350 | suppressor | flashhider | 813.72 | 24.10 | 4.821
Fortune & Son Moreland 850 | oilcan | long-barrel | 158.43 | 24.11 | 4.822
Goodwin Comshot 12 | brake | short-barrel | 29.21 | 24.16 | 4.833
Fairview FF-SR | oilcan | match-barrel | 28.61 | 24.21 | 4.841
Vom Feuer VF-G1 | short-barrel | match-barrel | 581.64 | 11.79 | 4.847
Hillinger M306 TMR | brake | flashhider | 313.45 | 24.42 | 4.883
Fortune & Son Moreland 850 | suppressor | flashhider | 1000.00 | 24.47 | 4.895
Girardi ES9 | short-barrel | match-barrel | 588.76 | 10.25 | 4.906
Girardi ES9 | long-barrel | match-barrel | 589.94 | 18.86 | 4.916
Fairview Kalinga .50 | oilcan | long-barrel | 238.15 | 24.67 | 4.933
Vom Feuer VF5 | compensator | flashhider | 209.14 | 24.68 | 4.936
Scorpio Nipper .38 | oilcan | match-barrel | 52.28 | 24.69 | 4.938
Girardi ES9 | suppressor | match-barrel | 593.08 | 16.37 | 4.942
Hawk & Little .38 | suppressor | match-barrel | 594.73 | 20.85 | 4.956
Mason & Keen Shortstraw | flashhider | long-barrel | 596.36 | 15.33 | 4.970
Girardi Verro | brake | flashhider | 182.71 | 24.91 | 4.982
Schlamm DW-9 | brake | compensator | 598.55 | 16.00 | 4.988
Wortham WCR1 | oilcan | long-barrel | 154.50 | 24.95 | 4.990
Wortham WCR1 | suppressor | flashhider | 943.86 | 25.02 | 5.005
Girardi Verro | brake | match-barrel | 353.16 | 25.08 | 5.016
Hillinger M306 TMR | brake | match-barrel | 491.41 | 25.08 | 5.016
Fortune & Son Laird 350 | oilcan | long-barrel | 217.81 | 25.18 | 5.036
AdB FRA | brake | flashhider | 531.81 | 25.22 | 5.044
Fairview FF-SR | brake | short-barrel | 607.92 | 12.64 | 5.066
Wortham W-14 | oilcan | match-barrel | 167.47 | 25.34 | 5.068
Goodwin LMG 6 | brake | match-barrel | 600.97 | 25.35 | 5.071
Kozlov Hind | short-barrel | match-barrel | 609.37 | 11.74 | 5.078
Fortune & Son Gorse 425 | brake | match-barrel | 610.67 | 24.61 | 5.089
Hillinger M306 | long-barrel | match-barrel | 610.95 | 17.15 | 5.091
AdB PD-90 | brake | short-barrel | 612.14 | 21.20 | 5.101
Scorpio Nipper .38 | brake | flashhider | 479.32 | 25.52 | 5.104
Girardi ES18 | short-barrel | match-barrel | 616.57 | 8.92 | 5.138
Girardi Verro | long-barrel | short-barrel | 618.64 | 19.14 | 5.155
Girardi AZ1200 | brake | short-barrel | 68.09 | 25.90 | 5.180
Fairview Kalinga .50 | short-barrel | match-barrel | 623.03 | 8.34 | 5.192
Schlamm DW-9 | oilcan | flashhider | 1115.52 | 25.98 | 5.195
Hillinger Heathen | oilcan | flashhider | 1042.08 | 26.04 | 5.208
Hillinger Heathen | compensator | match-barrel | 583.75 | 26.06 | 5.213
Schlamm DW-9 | brake | flashhider | 547.04 | 26.14 | 5.228
Deever Tech DSG | short-barrel | match-barrel | 627.43 | 15.83 | 5.229
Shrewsbury Hobo | flashhider | long-barrel | 628.36 | 17.43 | 5.236
Shrewsbury Hobo | short-barrel | match-barrel | 628.57 | 19.34 | 5.238
Girardi Verro | brake | short-barrel | 15.16 | 26.20 | 5.239
Duke 556 | brake | short-barrel | 107.81 | 26.21 | 5.241
Girardi ES18 | brake | flashhider | 538.45 | 26.33 | 5.266
Girardi Verro | oilcan | long-barrel | 176.11 | 26.34 | 5.267
Fortune & Son Laird 350 | suppressor | match-barrel | 632.14 | 22.89 | 5.268
Fortune & Son Laird 350 | brake | short-barrel | 102.54 | 26.34 | 5.268
Girardi ES9 | brake | short-barrel | 132.96 | 26.39 | 5.278
Goodwin LMG 6 | oilcan | flashhider | 948.80 | 26.41 | 5.282
AdB PD-90 | brake | flashhider | 535.71 | 26.52 | 5.304
Shrewsbury Hobo | brake | match-barrel | 479.06 | 26.57 | 5.313
Fortune & Son Moreland 850 | brake | flashhider | 367.57 | 26.61 | 5.321
Hillinger M306 TMR | oilcan | match-barrel | 639.05 | 14.98 | 5.325
Girardi ES18 | oilcan | long-barrel | 254.55 | 26.69 | 5.337
Shrewsbury Hobo | brake | flashhider | 307.28 | 26.70 | 5.340
Goodwin Comshot 12 | short-barrel | match-barrel | 641.14 | 15.90 | 5.343
Wortham W-22 | long-barrel | match-barrel | 641.81 | 19.37 | 5.348
Vom Feuer VF-G1 | oilcan | match-barrel | 538.82 | 26.75 | 5.350
Vom Feuer VF-G1 | oilcan | flashhider | 705.66 | 26.76 | 5.353
Kozlov KVGA-12 | oilcan | long-barrel | 265.50 | 26.92 | 5.384
Girardi AZ1200 | long-barrel | short-barrel | 647.02 | 17.58 | 5.392
Shrewsbury SMS-01 | oilcan | long-barrel | 121.34 | 26.97 | 5.393
Deever Tech DSG | brake | flashhider | 628.22 | 27.04 | 5.408
Goodwin LMG 6 | brake | flashhider | 427.39 | 27.07 | 5.415
Shrewsbury SM-69 | oilcan | long-barrel | 129.43 | 27.11 | 5.422
AdB PD-90 | compensator | short-barrel | 151.56 | 27.13 | 5.427
Mason & Keen Shortstraw | oilcan | short-barrel | 651.33 | 17.74 | 5.428
Girardi Super400 | short-barrel | match-barrel | 651.61 | 13.30 | 5.430
AdB M350 | oilcan | match-barrel | 652.55 | 19.52 | 5.438
Wortham W-22 | flashhider | short-barrel | 655.68 | 9.87 | 5.464
Hawk & Little .38 | brake | flashhider | 417.29 | 27.32 | 5.464
Kozlov KZ-59 | compensator | short-barrel | 367.15 | 27.43 | 5.487
Schlamm DW-9 | compensator | short-barrel | 329.61 | 27.49 | 5.498
Hawk & Little .38 | flashhider | long-barrel | 659.92 | 17.83 | 5.499
Mason & Keen Longshot | flashhider | long-barrel | 660.76 | 17.15 | 5.506
Klose K17 | flashhider | long-barrel | 661.81 | 15.89 | 5.515
Goodwin LMG 6 | brake | compensator | 260.96 | 27.63 | 5.525
AdB M350 | suppressor | flashhider | 1118.93 | 27.69 | 5.538
AdB M350 | brake | match-barrel | 665.20 | 27.59 | 5.543
BZI Vatra | compensator | short-barrel | 665.33 | 20.51 | 5.544
Klose K17 | brake | short-barrel | 468.43 | 27.74 | 5.547
Hillinger Heathen | compensator | flashhider | 412.32 | 27.89 | 5.577
Fairview FF-50 | flashhider | short-barrel | 672.82 | 17.36 | 5.607
Deever Tech DSG | oilcan | flashhider | 1457.01 | 28.08 | 5.616
Hillinger M306 TMR | flashhider | short-barrel | 675.89 | 15.24 | 5.632
Girardi Verro | oilcan | brake | 457.69 | 28.17 | 5.633
Wortham W-14 | flashhider | long-barrel | 676.32 | 15.61 | 5.636
Girardi AZ1200 | brake | flashhider | 287.40 | 28.20 | 5.639
Mason & Keen Shortstraw | brake | short-barrel | 252.98 | 28.37 | 5.675
Girardi AZ1200 | brake | match-barrel | 457.19 | 28.41 | 5.681
Mason & Keen Shortstraw | brake | compensator | 683.41 | 23.12 | 5.695
Scorpio Nipper .38 | brake | match-barrel | 666.35 | 28.51 | 5.701
Fortune & Son Moreland 850 | suppressor | match-barrel | 684.22 | 20.69 | 5.702
Girardi AZ1200 | oilcan | brake | 503.34 | 28.66 | 5.732
Mason & Keen Longshot | brake | short-barrel | 46.14 | 28.68 | 5.736
Vom Feuer VF5 | oilcan | flashhider | 1535.64 | 28.75 | 5.750
Vom Feuer VF-G1 | brake | flashhider | 596.71 | 28.75 | 5.750
Hawk & Little Mediator | suppressor | flashhider | 1481.21 | 28.77 | 5.754
Kozlov Hind | compensator | short-barrel | 693.03 | 25.68 | 5.775
Kozlov KVGA-12 | brake | short-barrel | 86.42 | 28.89 | 5.778
AdB M350 | brake | flashhider | 482.07 | 28.92 | 5.784
Duke 556 | oilcan | long-barrel | 272.02 | 28.94 | 5.789
Scorpio Akulus | short-barrel | match-barrel | 695.37 | 19.33 | 5.795
Shrewsbury Drifter | short-barrel | match-barrel | 696.01 | 19.38 | 5.800
Hillinger M306 | suppressor | match-barrel | 696.07 | 20.64 | 5.801
Shrewsbury Drifter | flashhider | long-barrel | 696.75 | 21.16 | 5.806
Girardi Verro | suppressor | short-barrel | 698.30 | 19.25 | 5.819
Girardi AZ1200 | suppressor | short-barrel | 698.45 | 17.97 | 5.820
AdB PD-90 | brake | match-barrel | 703.28 | 25.30 | 5.861
Wortham W-14 | oilcan | brake | 704.14 | 27.05 | 5.868
Hawk & Little .38 | brake | match-barrel | 589.72 | 29.39 | 5.878
Wortham W-14 | oilcan | short-barrel | 707.87 | 22.99 | 5.899
AdB M350 | short-barrel | match-barrel | 708.39 | 13.46 | 5.903
Scorpio Nipper .38 | brake | short-barrel | 709.69 | 19.29 | 5.914
AdB FRA | brake | match-barrel | 710.13 | 23.89 | 5.918
Kozlov Hind | suppressor | flashhider | 1306.32 | 29.61 | 5.922
Shrewsbury SMS-01 | flashhider | short-barrel | 710.92 | 18.72 | 5.924
Kozlov KVGA-12 | flashhider | short-barrel | 712.89 | 12.51 | 5.941
Fairview FF-50 | flashhider | long-barrel | 715.24 | 17.18 | 5.960
Girardi ES18 | brake | match-barrel | 717.48 | 27.78 | 5.979
AdB FRA | suppressor | flashhider | 1670.32 | 29.92 | 5.984
Wortham W-22 | suppressor | match-barrel | 719.38 | 20.23 | 5.995
Duke 556 | long-barrel | match-barrel | 719.64 | 21.77 | 5.997
Wortham W-22 | oilcan | long-barrel | 183.43 | 30.03 | 6.005
Schlamm DW-9 | brake | match-barrel | 721.07 | 25.84 | 6.009
AdB FRA | compensator | short-barrel | 655.39 | 30.07 | 6.013
Vom Feuer VF5C | oilcan | long-barrel | 162.06 | 30.07 | 6.015
Shrewsbury SM-69 | brake | compensator | 723.89 | 14.76 | 6.032
Fairview FF-SR | brake | flashhider | 445.80 | 30.20 | 6.040
Girardi ES18 | oilcan | match-barrel | 726.50 | 20.66 | 6.054
Wortham WCR1 | long-barrel | match-barrel | 727.09 | 26.89 | 6.059
Hillinger M306 | short-barrel | match-barrel | 727.16 | 13.13 | 6.060
Fairview FF-SR | brake | match-barrel | 608.04 | 30.37 | 6.075
Wortham WCR1 | compensator | short-barrel | 497.03 | 30.38 | 6.076
Kozlov Hind | brake | compensator | 732.17 | 19.91 | 6.101
Mason & Keen Longshot | short-barrel | match-barrel | 733.50 | 11.82 | 6.113
Duke 556 | suppressor | match-barrel | 733.56 | 17.40 | 6.113
Shrewsbury SMS-01 | suppressor | flashhider | 1183.29 | 30.67 | 6.135
Kozlov KZ-59 | brake | compensator | 736.22 | 18.06 | 6.135
Kozlov KZ-59 | flashhider | short-barrel | 740.67 | 12.77 | 6.172
Fortune & Son Laird 350 | flashhider | long-barrel | 740.78 | 20.35 | 6.173
Mason & Keen Shortstraw | brake | flashhider | 413.65 | 30.88 | 6.176
Schlamm DW-9 | suppressor | flashhider | 1452.56 | 31.04 | 6.208
Girardi ES9 | oilcan | long-barrel | 313.09 | 31.17 | 6.233
Fortune & Son Moreland 850 | brake | match-barrel | 683.35 | 31.17 | 6.234
Deever Tech DSG | oilcan | long-barrel | 195.62 | 31.18 | 6.236
Girardi Super400 | brake | flashhider | 425.55 | 31.18 | 6.237
Shrewsbury SM-69 | oilcan | match-barrel | 750.68 | 20.88 | 6.256
BZI Vatra | oilcan | flashhider | 1458.82 | 31.35 | 6.269
Vom Feuer VF5 | oilcan | long-barrel | 214.96 | 31.48 | 6.296
Girardi ES9 | brake | flashhider | 554.57 | 31.51 | 6.302
Scorpio Nipper .38 | oilcan | brake | 718.63 | 31.53 | 6.306
Mason & Keen Shortstraw | long-barrel | short-barrel | 757.02 | 18.60 | 6.309
Girardi ES9 | flashhider | long-barrel | 757.09 | 20.41 | 6.309
BZI Vatra | oilcan | long-barrel | 202.61 | 31.61 | 6.322
AdB FRA | flashhider | short-barrel | 759.41 | 15.74 | 6.328
Kozlov KZ-59 | suppressor | flashhider | 1390.43 | 31.66 | 6.332
Mason & Keen Shortstraw | brake | match-barrel | 582.64 | 31.72 | 6.344
Scorpio Nipper .38 | oilcan | long-barrel | 330.26 | 31.73 | 6.346
Girardi Verro | brake | compensator | 462.31 | 31.77 | 6.353
Shrewsbury SMS-01 | oilcan | match-barrel | 762.68 | 20.77 | 6.356
Vom Feuer VF-G1 | brake | match-barrel | 763.54 | 29.83 | 6.363
Wortham WCR1 | brake | flashhider | 467.98 | 31.82 | 6.363
AdB PD-90 | brake | compensator | 763.70 | 19.79 | 6.364
Wortham WCR1 | suppressor | match-barrel | 766.38 | 23.49 | 6.387
Wortham W-14 | oilcan | long-barrel | 329.62 | 32.10 | 6.420
Hillinger M306 TMR | long-barrel | match-barrel | 771.72 | 22.13 | 6.431
Fairview Kalinga .50 | oilcan | short-barrel | 771.97 | 17.17 | 6.433
Girardi ES9 | brake | match-barrel | 721.72 | 32.23 | 6.446
Hawk & Little Morgan | brake | short-barrel | 184.85 | 32.25 | 6.450
Hillinger M306 | flashhider | long-barrel | 774.68 | 21.20 | 6.456
Goodwin LMG 6 | oilcan | match-barrel | 775.21 | 25.87 | 6.460
Fairview FF-SR | oilcan | long-barrel | 329.83 | 32.40 | 6.480
Shrewsbury SM-69 | suppressor | flashhider | 1229.33 | 32.41 | 6.482
AdB M350 | oilcan | long-barrel | 249.72 | 32.41 | 6.482
Girardi Super400 | brake | match-barrel | 600.77 | 32.42 | 6.484
Wortham W-22 | compensator | short-barrel | 606.25 | 32.49 | 6.499
Klose K17 | oilcan | short-barrel | 779.99 | 17.41 | 6.500
Wortham WCR1 | brake | match-barrel | 645.46 | 32.69 | 6.538
Fortune & Son Gorse 425 | flashhider | long-barrel | 785.70 | 18.57 | 6.548
Hillinger Heathen | oilcan | long-barrel | 126.54 | 32.87 | 6.573
Wortham W-14 | compensator | short-barrel | 570.83 | 32.88 | 6.577
Vom Feuer VF5C | oilcan | flashhider | 1820.07 | 32.92 | 6.584
Hawk & Little Morgan | flashhider | short-barrel | 791.23 | 17.76 | 6.594
Scorpio Akulus | brake | short-barrel | 197.56 | 33.06 | 6.612
Vom Feuer VF-G1 | oilcan | long-barrel | 295.28 | 33.24 | 6.648
Mason & Keen Longshot | brake | flashhider | 519.88 | 33.28 | 6.657
Goodwin LMG 6 | short-barrel | match-barrel | 787.60 | 33.29 | 6.658
Wortham W-22 | flashhider | long-barrel | 805.20 | 20.86 | 6.710
Deever Tech DSG | brake | match-barrel | 808.69 | 28.01 | 6.739
Goodwin LMG 6 | flashhider | short-barrel | 614.02 | 33.85 | 6.770
Shrewsbury Hobo | oilcan | brake | 814.85 | 30.85 | 6.790
Schlamm DW-9 | flashhider | short-barrel | 815.98 | 17.47 | 6.800
Fortune & Son Moreland 850 | brake | compensator | 817.52 | 22.92 | 6.813
Wortham W-22 | short-barrel | match-barrel | 819.07 | 11.37 | 6.826
Mason & Keen Longshot | brake | match-barrel | 687.37 | 34.15 | 6.830
Wortham W-22 | oilcan | brake | 822.64 | 29.04 | 6.855
Shrewsbury SM-69 | short-barrel | match-barrel | 823.30 | 15.57 | 6.861
Goodwin LMG 6 | long-barrel | match-barrel | 826.62 | 27.04 | 6.888
Shrewsbury Drifter | oilcan | brake | 828.34 | 28.44 | 6.903
Fortune & Son Laird 350 | brake | flashhider | 418.07 | 34.53 | 6.906
Hillinger M306 TMR | suppressor | match-barrel | 831.11 | 21.92 | 6.926
Klose K17 | brake | flashhider | 762.72 | 34.66 | 6.933
Fairview FF-SR | oilcan | brake | 636.64 | 34.68 | 6.937
Duke 556 | flashhider | short-barrel | 832.93 | 18.52 | 6.941
Fortune & Son Laird 350 | brake | match-barrel | 599.64 | 34.75 | 6.951
Vom Feuer VF-G1 | long-barrel | match-barrel | 834.11 | 20.44 | 6.951
BZI Vatra | compensator | flashhider | 836.19 | 27.72 | 6.968
AdB PD-90 | oilcan | flashhider | 1741.99 | 34.89 | 6.979
Goodwin Comshot 12 | brake | flashhider | 444.21 | 34.89 | 6.979
Fortune & Son Laird 350 | oilcan | short-barrel | 838.50 | 21.89 | 6.987
Hawk & Little Mediator | brake | flashhider | 841.85 | 31.93 | 7.015
Hillinger Heathen | suppressor | flashhider | 1339.33 | 35.24 | 7.049
Shrewsbury Drifter | compensator | short-barrel | 846.02 | 33.07 | 7.050
Kozlov KVGA-12 | brake | flashhider | 626.47 | 35.45 | 7.089
Kozlov KZ-59 | oilcan | match-barrel | 760.80 | 35.48 | 7.097
Hawk & Little .38 | flashhider | short-barrel | 852.53 | 14.34 | 7.104
Girardi Super400 | oilcan | brake | 853.64 | 33.78 | 7.114
Hillinger M306 TMR | short-barrel | match-barrel | 853.85 | 16.83 | 7.115
Kozlov Hind | oilcan | match-barrel | 691.72 | 35.59 | 7.118
Fairview Kalinga .50 | brake | short-barrel | 104.90 | 35.61 | 7.122
Kozlov Hind | oilcan | flashhider | 864.11 | 35.61 | 7.123
Kozlov KZ-59 | oilcan | flashhider | 943.92 | 35.62 | 7.124
Schlamm DW-9 | oilcan | long-barrel | 263.60 | 35.68 | 7.135
Goodwin Comshot 12 | brake | match-barrel | 611.93 | 35.78 | 7.157
Fairview FF-50 | short-barrel | match-barrel | 860.84 | 18.21 | 7.174
Fortune & Son Moreland 850 | oilcan | short-barrel | 861.29 | 20.67 | 7.177
Hawk & Little Mediator | flashhider | short-barrel | 861.82 | 15.21 | 7.182
Girardi ES9 | oilcan | short-barrel | 865.60 | 21.81 | 7.213
Mason & Keen Shortstraw | suppressor | short-barrel | 869.96 | 23.88 | 7.250
Hillinger Heathen | oilcan | match-barrel | 870.65 | 25.10 | 7.255
Kozlov KVGA-12 | brake | match-barrel | 806.40 | 36.29 | 7.259
Girardi Verro | suppressor | brake | 713.46 | 36.38 | 7.275
Vom Feuer VF-G1 | suppressor | match-barrel | 876.73 | 19.41 | 7.306
Shrewsbury SM-69 | long-barrel | match-barrel | 880.11 | 26.62 | 7.334
Fortune & Son Gorse 425 | brake | compensator | 882.71 | 29.37 | 7.356
AdB FRA | brake | compensator | 883.00 | 20.60 | 7.358
Wortham WCR1 | flashhider | short-barrel | 883.85 | 22.48 | 7.365
Shrewsbury SMS-01 | long-barrel | match-barrel | 884.02 | 27.17 | 7.367
Shrewsbury Hobo | compensator | short-barrel | 887.30 | 36.56 | 7.394
Deever Tech DSG | brake | compensator | 887.98 | 27.70 | 7.400
Fortune & Son Moreland 850 | flashhider | long-barrel | 889.09 | 19.15 | 7.409
Shrewsbury SM-69 | compensator | flashhider | 889.44 | 28.73 | 7.412
Duke 556 | flashhider | long-barrel | 891.62 | 23.03 | 7.430
Kozlov KVGA-12 | short-barrel | match-barrel | 892.82 | 14.20 | 7.440
AdB PD-90 | oilcan | long-barrel | 178.67 | 37.27 | 7.454
Fortune & Son Gorse 425 | oilcan | short-barrel | 900.50 | 18.79 | 7.504
Fairview Kalinga .50 | brake | flashhider | 563.75 | 37.58 | 7.517
AdB M350 | long-barrel | match-barrel | 902.27 | 28.80 | 7.519
Mason & Keen Shortstraw | oilcan | brake | 904.31 | 35.28 | 7.536
Girardi Super400 | oilcan | short-barrel | 904.49 | 22.56 | 7.537
Wortham WCR1 | flashhider | long-barrel | 904.57 | 28.42 | 7.538
Kozlov KVGA-12 | oilcan | brake | 908.03 | 37.67 | 7.567
Fairview FF-50 | oilcan | brake | 910.70 | 27.23 | 7.589
Wortham WCR1 | brake | compensator | 912.90 | 20.26 | 7.607
Kozlov KZ-59 | short-barrel | match-barrel | 923.79 | 13.65 | 7.698
Klose K17 | brake | match-barrel | 924.28 | 36.37 | 7.702
Vom Feuer VF5 | suppressor | flashhider | 1924.28 | 38.54 | 7.708
Hawk & Little .38 | oilcan | brake | 926.86 | 36.57 | 7.724
Shrewsbury SMS-01 | suppressor | match-barrel | 928.72 | 28.04 | 7.739
Goodwin Comshot 12 | oilcan | short-barrel | 931.71 | 19.99 | 7.764
Wortham W-14 | compensator | flashhider | 931.99 | 38.48 | 7.767
Hillinger M306 | oilcan | brake | 932.92 | 31.83 | 7.774
Goodwin Comshot 12 | oilcan | brake | 902.50 | 38.99 | 7.797
AdB M350 | suppressor | match-barrel | 935.79 | 27.08 | 7.798
Deever Tech DSG | suppressor | flashhider | 1793.10 | 39.04 | 7.808
AdB FRA | short-barrel | match-barrel | 937.73 | 16.48 | 7.814
Duke 556 | brake | flashhider | 940.74 | 38.76 | 7.839
Fortune & Son Laird 350 | oilcan | brake | 941.03 | 38.44 | 7.842
Schlamm DW-9 | oilcan | match-barrel | 941.49 | 25.68 | 7.846
Shrewsbury SMS-01 | brake | compensator | 946.55 | 17.15 | 7.888
Fairview FF-50 | compensator | short-barrel | 661.48 | 39.51 | 7.902
Fairview Kalinga .50 | brake | match-barrel | 727.93 | 39.57 | 7.913
Hillinger M306 TMR | flashhider | long-barrel | 949.68 | 23.72 | 7.914
Hillinger M306 TMR | compensator | short-barrel | 952.07 | 30.76 | 7.934
Girardi AZ1200 | brake | long-barrel | 715.12 | 39.73 | 7.947
Fairview FF-50 | brake | compensator | 953.83 | 31.86 | 7.949
Klose K17 | long-barrel | short-barrel | 956.10 | 23.20 | 7.967
Shrewsbury SM-69 | suppressor | match-barrel | 956.21 | 29.67 | 7.968
Girardi AZ1200 | suppressor | brake | 766.54 | 40.12 | 8.025
Fairview FF-SR | suppressor | brake | 956.13 | 40.15 | 8.030
Shrewsbury Hobo | oilcan | short-barrel | 964.36 | 26.19 | 8.036
Shrewsbury SMS-01 | short-barrel | match-barrel | 965.48 | 20.89 | 8.046
Hawk & Little Morgan | short-barrel | match-barrel | 967.50 | 19.59 | 8.063
Fairview Kalinga .50 | oilcan | brake | 876.87 | 40.62 | 8.125
Fortune & Son Gorse 425 | long-barrel | short-barrel | 975.50 | 25.43 | 8.129
Klose K17 | suppressor | short-barrel | 977.10 | 20.03 | 8.143
Girardi ES18 | long-barrel | match-barrel | 981.06 | 20.63 | 8.175
Hillinger M306 | compensator | short-barrel | 981.21 | 29.23 | 8.177
BZI Vatra | suppressor | flashhider | 1875.77 | 41.04 | 8.209
Shrewsbury Drifter | suppressor | brake | 987.16 | 37.64 | 8.226
Schlamm DW-9 | short-barrel | match-barrel | 990.00 | 18.46 | 8.250
Fortune & Son Gorse 425 | oilcan | brake | 991.48 | 27.79 | 8.262
Shrewsbury Hobo | suppressor | brake | 989.40 | 41.32 | 8.265
Kozlov KVGA-12 | oilcan | short-barrel | 994.45 | 21.76 | 8.287
AdB FRA | oilcan | flashhider | 1202.98 | 41.45 | 8.289
Fortune & Son Gorse 425 | compensator | short-barrel | 973.68 | 41.46 | 8.293
Hillinger Heathen | long-barrel | match-barrel | 997.19 | 27.93 | 8.310
Girardi ES9 | oilcan | brake | 998.56 | 39.95 | 8.321
Goodwin LMG 6 | flashhider | long-barrel | 1000.20 | 26.71 | 8.335
Vom Feuer VF-G1 | flashhider | long-barrel | 1000.94 | 21.53 | 8.341
Mason & Keen Longshot | oilcan | brake | 1002.02 | 38.04 | 8.350
Girardi Verro | brake | long-barrel | 633.80 | 41.86 | 8.373
Duke 556 | short-barrel | match-barrel | 1004.90 | 19.77 | 8.374
Girardi ES18 | suppressor | match-barrel | 1005.51 | 19.78 | 8.379
Wortham W-22 | brake | long-barrel | 1006.07 | 38.68 | 8.384
BZI Vatra | compensator | match-barrel | 1007.32 | 27.38 | 8.394
Hawk & Little Mediator | brake | match-barrel | 1008.96 | 33.63 | 8.408
Fairview Kalinga .50 | long-barrel | short-barrel | 1010.12 | 22.33 | 8.418
Kozlov KZ-59 | oilcan | long-barrel | 377.38 | 42.19 | 8.438
Scorpio Akulus | oilcan | short-barrel | 1014.54 | 23.83 | 8.454
Fairview Kalinga .50 | brake | compensator | 1016.07 | 21.70 | 8.467
Girardi AZ1200 | brake | compensator | 1019.45 | 35.73 | 8.495
Fortune & Son Moreland 850 | long-barrel | short-barrel | 1019.71 | 26.35 | 8.498
Shrewsbury Drifter | brake | long-barrel | 935.53 | 42.54 | 8.509
Mason & Keen Shortstraw | compensator | short-barrel | 936.39 | 42.56 | 8.511
Fairview Kalinga .50 | suppressor | short-barrel | 1024.45 | 19.80 | 8.537
AdB FRA | oilcan | match-barrel | 1024.67 | 41.43 | 8.539
Hawk & Little .38 | short-barrel | match-barrel | 1024.95 | 17.66 | 8.541
Kozlov Hind | oilcan | long-barrel | 407.77 | 42.77 | 8.554
Hawk & Little Mediator | short-barrel | match-barrel | 1028.94 | 16.91 | 8.574
Shrewsbury Hobo | brake | long-barrel | 935.65 | 42.94 | 8.587
Wortham W-14 | brake | long-barrel | 1033.75 | 36.51 | 8.615
Fairview FF-SR | compensator | short-barrel | 969.13 | 43.12 | 8.624
Goodwin Comshot 12 | long-barrel | short-barrel | 1035.70 | 33.53 | 8.631
Shrewsbury Hobo | brake | compensator | 1036.82 | 28.09 | 8.640
Scorpio Nipper .38 | suppressor | brake | 1037.47 | 36.51 | 8.646
Wortham W-14 | long-barrel | short-barrel | 1037.49 | 24.05 | 8.646
Wortham W-14 | suppressor | brake | 1038.24 | 33.21 | 8.652
Girardi Super400 | long-barrel | short-barrel | 1041.07 | 26.27 | 8.676
Wortham W-14 | suppressor | short-barrel | 1041.97 | 22.62 | 8.683
Goodwin LMG 6 | suppressor | flashhider | 1192.17 | 43.54 | 8.708
Mason & Keen Longshot | oilcan | short-barrel | 1048.16 | 21.40 | 8.735
Scorpio Nipper .38 | brake | long-barrel | 1048.89 | 41.80 | 8.741
Fairview FF-SR | flashhider | short-barrel | 1053.72 | 27.26 | 8.781
Fortune & Son Moreland 850 | compensator | short-barrel | 1054.46 | 43.12 | 8.787
Fortune & Son Laird 350 | long-barrel | short-barrel | 1056.31 | 30.30 | 8.803
Goodwin LMG 6 | suppressor | match-barrel | 1018.59 | 44.10 | 8.820
Hawk & Little Morgan | brake | flashhider | 606.38 | 44.20 | 8.840
Wortham W-22 | brake | compensator | 1061.05 | 19.85 | 8.842
Wortham WCR1 | short-barrel | match-barrel | 1061.33 | 24.01 | 8.844
Fortune & Son Gorse 425 | brake | long-barrel | 1066.48 | 39.45 | 8.887
Fortune & Son Gorse 425 | suppressor | short-barrel | 1068.76 | 29.98 | 8.906
Deever Tech DSG | compensator | short-barrel | 1069.24 | 34.24 | 8.910
Hillinger M306 | brake | long-barrel | 1072.09 | 39.16 | 8.934
Vom Feuer VF5C | suppressor | flashhider | 2224.80 | 44.75 | 8.950
AdB PD-90 | suppressor | flashhider | 2012.55 | 44.77 | 8.954
Scorpio Nipper .38 | compensator | short-barrel | 587.42 | 44.82 | 8.964
Hawk & Little .38 | brake | long-barrel | 1077.21 | 43.90 | 8.977
Goodwin Comshot 12 | suppressor | short-barrel | 1078.21 | 30.69 | 8.985
Wortham W-22 | suppressor | brake | 1083.63 | 32.17 | 9.030
Shrewsbury Hobo | long-barrel | short-barrel | 1085.16 | 35.71 | 9.043
AdB M350 | flashhider | long-barrel | 1085.40 | 29.36 | 9.045
Hawk & Little Morgan | brake | match-barrel | 782.66 | 45.35 | 9.070
Girardi Super400 | brake | long-barrel | 990.22 | 45.38 | 9.077
Mason & Keen Shortstraw | brake | long-barrel | 1010.01 | 45.48 | 9.095
Fairview FF-50 | brake | long-barrel | 1095.71 | 38.08 | 9.131
Mason & Keen Shortstraw | compensator | flashhider | 1097.06 | 45.24 | 9.142
Scorpio Akulus | long-barrel | short-barrel | 1098.07 | 34.21 | 9.151
Fortune & Son Moreland 850 | oilcan | brake | 1098.23 | 36.79 | 9.152
Vom Feuer VF-G1 | brake | compensator | 1098.91 | 21.99 | 9.158
Kozlov Hind | long-barrel | match-barrel | 1099.49 | 29.03 | 9.162
Shrewsbury Drifter | oilcan | short-barrel | 1105.13 | 29.11 | 9.209
Kozlov KZ-59 | compensator | flashhider | 1107.82 | 33.03 | 9.232
Fairview FF-50 | suppressor | brake | 1110.31 | 33.89 | 9.253
Wortham W-14 | compensator | match-barrel | 1111.23 | 40.01 | 9.260
Duke 556 | brake | match-barrel | 1112.71 | 40.01 | 9.273
Vom Feuer VF-G1 | oilcan | short-barrel | 1120.46 | 27.51 | 9.337
Fairview Kalinga .50 | compensator | short-barrel | 1120.98 | 44.72 | 9.341
Scorpio Akulus | brake | flashhider | 722.79 | 46.78 | 9.356
Shrewsbury Drifter | brake | compensator | 1122.81 | 28.97 | 9.357
Girardi Super400 | suppressor | short-barrel | 1123.23 | 30.13 | 9.360
Girardi Verro | compensator | short-barrel | 477.47 | 46.87 | 9.373
Goodwin LMG 6 | compensator | match-barrel | 861.93 | 46.88 | 9.377
Fortune & Son Laird 350 | suppressor | short-barrel | 1129.25 | 32.20 | 9.410
Kozlov Hind | compensator | flashhider | 1130.01 | 34.78 | 9.417
Hillinger M306 TMR | oilcan | brake | 1130.46 | 34.20 | 9.420
Fortune & Son Moreland 850 | suppressor | short-barrel | 1130.63 | 30.58 | 9.422
Hawk & Little Morgan | oilcan | brake | 1099.06 | 47.21 | 9.441
Fairview FF-SR | brake | long-barrel | 966.47 | 47.23 | 9.446
Kozlov Hind | suppressor | match-barrel | 1133.93 | 29.09 | 9.449
Kozlov KZ-59 | long-barrel | match-barrel | 1138.17 | 28.26 | 9.485
Shrewsbury SMS-01 | flashhider | long-barrel | 1138.58 | 29.34 | 9.488
Shrewsbury Hobo | suppressor | short-barrel | 1138.91 | 34.10 | 9.491
Girardi Verro | compensator | flashhider | 645.01 | 47.52 | 9.503
Schlamm DW-9 | compensator | flashhider | 1145.59 | 37.60 | 9.547
Hawk & Little Mediator | oilcan | match-barrel | 1146.64 | 19.18 | 9.555
AdB PD-90 | flashhider | short-barrel | 1147.85 | 19.06 | 9.565
Scorpio Akulus | suppressor | short-barrel | 1150.01 | 35.09 | 9.583
Shrewsbury SM-69 | flashhider | long-barrel | 1153.22 | 28.84 | 9.610
Hillinger M306 | suppressor | brake | 1157.20 | 37.35 | 9.643
AdB FRA | oilcan | long-barrel | 424.38 | 48.27 | 9.654
Fortune & Son Gorse 425 | suppressor | brake | 1159.74 | 41.00 | 9.665
Girardi ES18 | flashhider | long-barrel | 1160.08 | 22.08 | 9.667
Girardi Verro | compensator | match-barrel | 815.47 | 48.35 | 9.670
Shrewsbury SM-69 | compensator | match-barrel | 1162.55 | 29.85 | 9.688
Klose K17 | brake | compensator | 1163.33 | 21.84 | 9.694
Fortune & Son Gorse 425 | compensator | flashhider | 1163.48 | 47.59 | 9.696
Hillinger Heathen | suppressor | match-barrel | 1167.90 | 34.43 | 9.732
Hillinger Heathen | flashhider | long-barrel | 1168.62 | 28.45 | 9.738
Girardi ES9 | long-barrel | short-barrel | 1178.70 | 29.11 | 9.822
Girardi ES9 | suppressor | short-barrel | 1181.84 | 25.71 | 9.849
Girardi Super400 | suppressor | brake | 1072.38 | 49.25 | 9.849
Hawk & Little .38 | suppressor | brake | 1184.44 | 45.87 | 9.870
Fortune & Son Moreland 850 | compensator | flashhider | 1185.08 | 49.53 | 9.906
Scorpio Nipper .38 | flashhider | short-barrel | 1189.01 | 18.26 | 9.908
Shrewsbury SM-69 | oilcan | brake | 1189.33 | 34.82 | 9.911
Kozlov KVGA-12 | brake | long-barrel | 1173.53 | 49.76 | 9.953
Mason & Keen Longshot | brake | long-barrel | 1180.63 | 49.84 | 9.969
AdB M350 | compensator | short-barrel | 1197.96 | 34.15 | 9.983
Hillinger M306 | oilcan | short-barrel | 1198.95 | 24.11 | 9.991
Scorpio Akulus | brake | match-barrel | 892.93 | 49.97 | 9.994
Kozlov KVGA-12 | suppressor | brake | 1199.94 | 47.79 | 10.000
Goodwin LMG 6 | compensator | flashhider | 688.35 | 50.02 | 10.005
Fairview FF-50 | oilcan | short-barrel | 1203.04 | 25.12 | 10.025
Schlamm DW-9 | long-barrel | match-barrel | 1205.09 | 28.18 | 10.042
Kozlov KZ-59 | suppressor | match-barrel | 1207.31 | 30.47 | 10.061
Shrewsbury Drifter | long-barrel | short-barrel | 1212.32 | 39.62 | 10.103
Goodwin Comshot 12 | suppressor | brake | 1049.00 | 50.58 | 10.115
Fairview FF-SR | short-barrel | match-barrel | 1215.95 | 28.76 | 10.133
Mason & Keen Shortstraw | suppressor | brake | 1122.95 | 50.75 | 10.150
Wortham WCR1 | oilcan | brake | 1218.05 | 40.03 | 10.150
Fairview Kalinga .50 | suppressor | brake | 1129.35 | 51.02 | 10.204
Mason & Keen Longshot | long-barrel | short-barrel | 1226.77 | 25.49 | 10.223
Shrewsbury SMS-01 | compensator | flashhider | 1234.28 | 33.45 | 10.286
Duke 556 | brake | compensator | 1237.43 | 24.40 | 10.312
Hawk & Little Mediator | long-barrel | match-barrel | 1240.89 | 25.76 | 10.341
AdB M350 | brake | compensator | 1241.15 | 22.84 | 10.343
Fairview FF-SR | oilcan | short-barrel | 1244.56 | 34.71 | 10.371
Hawk & Little .38 | compensator | short-barrel | 1245.94 | 37.10 | 10.383
Hillinger Heathen | oilcan | short-barrel | 1247.23 | 32.43 | 10.394
Hillinger M306 | brake | compensator | 1247.24 | 24.21 | 10.394
Klose K17 | oilcan | brake | 1248.42 | 40.18 | 10.404
Mason & Keen Longshot | suppressor | brake | 1250.55 | 52.06 | 10.421
Fortune & Son Moreland 850 | brake | long-barrel | 1256.66 | 45.73 | 10.472
Kozlov KVGA-12 | long-barrel | short-barrel | 1259.95 | 27.67 | 10.500
Wortham W-22 | compensator | flashhider | 1261.93 | 37.21 | 10.516
Kozlov Hind | oilcan | brake | 1261.95 | 44.26 | 10.516
Hillinger M306 TMR | brake | long-barrel | 1263.13 | 47.21 | 10.526
Shrewsbury Drifter | suppressor | short-barrel | 1263.95 | 34.72 | 10.533
Mason & Keen Shortstraw | compensator | match-barrel | 1266.04 | 46.82 | 10.550
Kozlov Hind | flashhider | long-barrel | 1271.88 | 29.49 | 10.599
Deever Tech DSG | oilcan | match-barrel | 1276.54 | 27.21 | 10.638
Wortham W-22 | oilcan | short-barrel | 1277.44 | 25.38 | 10.645
Fortune & Son Laird 350 | suppressor | brake | 1231.78 | 53.26 | 10.653
Schlamm DW-9 | suppressor | match-barrel | 1278.53 | 29.81 | 10.654
Wortham W-14 | oilcan | compensator | 1278.70 | 39.94 | 10.656
Vom Feuer VF-G1 | compensator | short-barrel | 1280.81 | 40.02 | 10.673
Goodwin Comshot 12 | brake | long-barrel | 1006.49 | 53.42 | 10.684
Girardi ES18 | brake | compensator | 1282.57 | 33.52 | 10.688
Hawk & Little Morgan | oilcan | short-barrel | 1283.90 | 24.73 | 10.699
Fairview Kalinga .50 | brake | long-barrel | 1115.02 | 53.56 | 10.711
Kozlov KVGA-12 | suppressor | short-barrel | 1286.36 | 25.91 | 10.720
BZI Vatra | oilcan | match-barrel | 1287.69 | 30.58 | 10.731
Kozlov KZ-59 | compensator | match-barrel | 1290.94 | 32.62 | 10.758
Fortune & Son Laird 350 | brake | long-barrel | 1158.85 | 53.94 | 10.788
Mason & Keen Longshot | suppressor | short-barrel | 1296.68 | 29.24 | 10.806
Scorpio Nipper .38 | brake | compensator | 1297.10 | 28.07 | 10.809
AdB PD-90 | compensator | flashhider | 1299.42 | 35.78 | 10.828
Kozlov Hind | oilcan | short-barrel | 1301.09 | 34.90 | 10.842
Vom Feuer VF-G1 | oilcan | brake | 1302.37 | 43.21 | 10.853
Kozlov Hind | compensator | match-barrel | 1302.40 | 34.15 | 10.853
Shrewsbury SMS-01 | oilcan | brake | 1304.97 | 36.82 | 10.875
Hillinger Heathen | oilcan | brake | 1305.71 | 39.73 | 10.881
Scorpio Akulus | oilcan | brake | 1212.10 | 54.46 | 10.892
Girardi AZ1200 | compensator | short-barrel | 1087.55 | 54.53 | 10.907
Girardi ES9 | brake | long-barrel | 1311.66 | 51.09 | 10.930
Fortune & Son Laird 350 | brake | compensator | 1312.25 | 23.74 | 10.935
Hawk & Little Mediator | suppressor | match-barrel | 1314.10 | 27.39 | 10.951
Hillinger M306 TMR | brake | compensator | 1314.50 | 24.75 | 10.954
Girardi ES9 | suppressor | brake | 1314.80 | 45.00 | 10.957
AdB PD-90 | short-barrel | match-barrel | 1315.42 | 19.62 | 10.962
Kozlov KZ-59 | oilcan | brake | 1315.51 | 41.64 | 10.963
AdB M350 | oilcan | brake | 1317.75 | 42.82 | 10.981
Shrewsbury SM-69 | brake | long-barrel | 1318.76 | 46.33 | 10.990
Schlamm DW-9 | compensator | match-barrel | 1319.62 | 38.37 | 10.997
Kozlov KZ-59 | flashhider | long-barrel | 1321.30 | 29.13 | 11.011
Hillinger M306 TMR | suppressor | brake | 1322.52 | 41.58 | 11.021
Fairview FF-50 | compensator | flashhider | 1334.30 | 51.93 | 11.119
Hillinger M306 | long-barrel | short-barrel | 1338.12 | 30.28 | 11.151
Girardi ES18 | oilcan | short-barrel | 1343.07 | 25.30 | 11.192
Shrewsbury Hobo | compensator | flashhider | 1344.10 | 53.60 | 11.201
Duke 556 | compensator | short-barrel | 1345.24 | 45.14 | 11.210
Kozlov KVGA-12 | compensator | short-barrel | 1329.64 | 56.09 | 11.218
AdB M350 | oilcan | short-barrel | 1360.94 | 31.09 | 11.341
Shrewsbury Drifter | compensator | flashhider | 1361.59 | 49.29 | 11.347
Hawk & Little .38 | oilcan | short-barrel | 1362.09 | 27.02 | 11.351
Hawk & Little Morgan | long-barrel | short-barrel | 1363.62 | 33.89 | 11.363
Girardi Verro | oilcan | compensator | 920.00 | 56.98 | 11.396
Fortune & Son Moreland 850 | suppressor | brake | 1367.57 | 47.89 | 11.396
Hillinger Heathen | long-barrel | short-barrel | 1373.77 | 37.31 | 11.448
Vom Feuer VF5 | oilcan | match-barrel | 1374.20 | 28.13 | 11.452
Scorpio Nipper .38 | short-barrel | match-barrel | 1376.03 | 21.92 | 11.467
Goodwin LMG 6 | oilcan | brake | 1376.18 | 39.51 | 11.468
Schlamm DW-9 | flashhider | long-barrel | 1379.12 | 29.17 | 11.493
Girardi AZ1200 | compensator | flashhider | 1306.86 | 57.48 | 11.497
Wortham WCR1 | compensator | flashhider | 1380.88 | 46.96 | 11.507
Girardi ES18 | compensator | short-barrel | 1383.47 | 47.53 | 11.529
Fairview FF-50 | long-barrel | short-barrel | 1388.06 | 34.53 | 11.567
Shrewsbury SM-69 | suppressor | brake | 1394.87 | 43.64 | 11.624
Fairview FF-50 | suppressor | short-barrel | 1402.66 | 30.34 | 11.689
Hawk & Little Mediator | flashhider | long-barrel | 1408.01 | 27.46 | 11.733
Wortham WCR1 | suppressor | brake | 1411.84 | 50.89 | 11.765
Girardi Verro | suppressor | compensator | 1175.76 | 58.83 | 11.766
Fortune & Son Laird 350 | compensator | short-barrel | 1414.78 | 41.82 | 11.790
AdB FRA | compensator | flashhider | 1414.81 | 39.45 | 11.790
Vom Feuer VF-G1 | long-barrel | short-barrel | 1415.75 | 32.24 | 11.798
Kozlov KVGA-12 | brake | compensator | 1416.06 | 30.46 | 11.801
Hillinger M306 | suppressor | short-barrel | 1423.23 | 32.53 | 11.860
Klose K17 | brake | long-barrel | 1424.53 | 50.56 | 11.871
Wortham W-22 | compensator | match-barrel | 1425.31 | 38.71 | 11.878
Shrewsbury SMS-01 | brake | long-barrel | 1426.31 | 51.00 | 11.886
Goodwin LMG 6 | brake | long-barrel | 1427.59 | 52.39 | 11.897
Scorpio Nipper .38 | oilcan | short-barrel | 1428.31 | 27.55 | 11.903
Wortham WCR1 | brake | long-barrel | 1372.54 | 59.58 | 11.917
Hawk & Little Morgan | brake | long-barrel | 1178.77 | 59.65 | 11.931
Hillinger Heathen | brake | long-barrel | 1432.25 | 47.46 | 11.935
Girardi ES18 | oilcan | brake | 1443.98 | 40.32 | 12.033
Klose K17 | suppressor | brake | 1445.53 | 47.30 | 12.046
AdB FRA | long-barrel | match-barrel | 1449.05 | 30.13 | 12.075
Duke 556 | oilcan | short-barrel | 1452.52 | 33.38 | 12.104
Hillinger Heathen | oilcan | compensator | 1454.39 | 47.33 | 12.120
Vom Feuer VF-G1 | suppressor | short-barrel | 1458.37 | 28.90 | 12.153
Wortham W-22 | long-barrel | short-barrel | 1460.88 | 30.55 | 12.174
AdB PD-90 | compensator | match-barrel | 1466.99 | 34.84 | 12.225
Hawk & Little Morgan | suppressor | short-barrel | 1468.85 | 37.86 | 12.240
Shrewsbury SMS-01 | suppressor | brake | 1471.02 | 44.51 | 12.258
Deever Tech DSG | long-barrel | match-barrel | 1472.16 | 28.78 | 12.268
Girardi AZ1200 | compensator | match-barrel | 1476.65 | 59.23 | 12.305
Shrewsbury SMS-01 | compensator | match-barrel | 1488.85 | 35.61 | 12.407
BZI Vatra | long-barrel | match-barrel | 1490.30 | 25.12 | 12.419
AdB FRA | suppressor | match-barrel | 1492.00 | 29.02 | 12.433
Hillinger M306 TMR | oilcan | short-barrel | 1492.89 | 28.53 | 12.441
Fortune & Son Gorse 425 | compensator | match-barrel | 1493.37 | 51.13 | 12.445
Fortune & Son Moreland 850 | compensator | match-barrel | 1500.86 | 52.94 | 12.507
Goodwin Comshot 12 | compensator | short-barrel | 1509.75 | 48.77 | 12.581
Hawk & Little .38 | long-barrel | short-barrel | 1512.44 | 32.17 | 12.604
Shrewsbury Hobo | compensator | match-barrel | 1515.88 | 54.66 | 12.632
Deever Tech DSG | compensator | flashhider | 1516.20 | 43.30 | 12.635
Fairview FF-50 | compensator | match-barrel | 1522.32 | 52.34 | 12.686
Girardi AZ1200 | oilcan | compensator | 1522.79 | 61.57 | 12.690
Hawk & Little Morgan | suppressor | brake | 1284.00 | 63.62 | 12.725
Wortham W-22 | suppressor | short-barrel | 1538.44 | 31.60 | 12.820
Goodwin Comshot 12 | brake | compensator | 1538.96 | 30.30 | 12.825
Shrewsbury Drifter | compensator | match-barrel | 1542.03 | 50.21 | 12.850
Girardi Verro | compensator | long-barrel | 1096.11 | 64.32 | 12.863
Hillinger Heathen | suppressor | short-barrel | 1544.48 | 40.15 | 12.871
Hillinger M306 | compensator | flashhider | 1544.65 | 34.50 | 12.872
Scorpio Akulus | brake | long-barrel | 1295.63 | 64.84 | 12.968
Wortham WCR1 | compensator | match-barrel | 1558.36 | 48.49 | 12.986
Duke 556 | oilcan | brake | 1560.33 | 49.77 | 13.003
Goodwin LMG 6 | oilcan | short-barrel | 1562.82 | 51.64 | 13.023
Fairview FF-SR | suppressor | short-barrel | 1564.05 | 38.53 | 13.034
AdB M350 | brake | long-barrel | 1567.47 | 56.40 | 13.062
Shrewsbury SM-69 | oilcan | short-barrel | 1573.97 | 32.52 | 13.116
Fairview FF-SR | long-barrel | short-barrel | 1574.39 | 45.61 | 13.120
AdB PD-90 | oilcan | match-barrel | 1574.42 | 34.38 | 13.120
Fairview FF-SR | brake | compensator | 1577.05 | 35.68 | 13.142
Scorpio Akulus | suppressor | brake | 1347.57 | 65.73 | 13.145
Fairview Kalinga .50 | compensator | flashhider | 1579.83 | 47.76 | 13.165
Hillinger Heathen | compensator | long-barrel | 1580.93 | 53.83 | 13.174
Mason & Keen Shortstraw | oilcan | compensator | 1587.72 | 54.76 | 13.231
Vom Feuer VF5 | long-barrel | match-barrel | 1589.17 | 26.47 | 13.243
AdB FRA | compensator | match-barrel | 1593.12 | 38.67 | 13.276
Girardi ES18 | long-barrel | short-barrel | 1597.63 | 29.42 | 13.314
Vom Feuer VF-G1 | brake | long-barrel | 1597.65 | 50.28 | 13.314
AdB M350 | suppressor | brake | 1600.99 | 48.41 | 13.342
Hillinger Heathen | suppressor | brake | 1602.96 | 48.25 | 13.358
Wortham W-14 | compensator | long-barrel | 1608.31 | 53.81 | 13.403
AdB M350 | long-barrel | short-barrel | 1610.66 | 42.26 | 13.422
Deever Tech DSG | suppressor | match-barrel | 1612.63 | 38.17 | 13.439
Wortham W-14 | suppressor | compensator | 1612.80 | 50.51 | 13.440
Goodwin LMG 6 | long-barrel | short-barrel | 1614.22 | 57.19 | 13.452
Goodwin LMG 6 | suppressor | brake | 1619.56 | 64.55 | 13.496
Hawk & Little .38 | suppressor | short-barrel | 1619.67 | 37.32 | 13.497
Girardi ES18 | suppressor | short-barrel | 1622.08 | 28.35 | 13.517
Hillinger M306 TMR | long-barrel | short-barrel | 1625.57 | 38.96 | 13.546
AdB FRA | flashhider | long-barrel | 1627.36 | 30.86 | 13.561
Hillinger M306 TMR | compensator | flashhider | 1627.95 | 43.62 | 13.566
BZI Vatra | oilcan | short-barrel | 1629.68 | 36.49 | 13.581
Klose K17 | compensator | short-barrel | 1631.76 | 46.81 | 13.598
Vom Feuer VF5C | oilcan | match-barrel | 1633.09 | 32.30 | 13.609
Wortham WCR1 | oilcan | short-barrel | 1633.92 | 32.85 | 13.616
Goodwin LMG 6 | oilcan | compensator | 1637.14 | 64.00 | 13.643
Vom Feuer VF-G1 | suppressor | brake | 1640.27 | 45.78 | 13.669
AdB M350 | suppressor | short-barrel | 1644.18 | 39.16 | 13.702
Deever Tech DSG | flashhider | long-barrel | 1652.63 | 29.75 | 13.772
BZI Vatra | flashhider | long-barrel | 1661.43 | 25.83 | 13.845
Schlamm DW-9 | oilcan | brake | 1662.56 | 43.76 | 13.855
Kozlov Hind | brake | long-barrel | 1669.72 | 49.69 | 13.914
Hawk & Little .38 | brake | compensator | 1681.17 | 32.20 | 14.010
Kozlov KZ-59 | oilcan | short-barrel | 1684.59 | 39.59 | 14.038
Hillinger M306 TMR | suppressor | short-barrel | 1684.95 | 36.23 | 14.041
Goodwin LMG 6 | compensator | long-barrel | 1688.55 | 69.10 | 14.071
Kozlov KZ-59 | brake | long-barrel | 1692.89 | 45.58 | 14.107
Mason & Keen Shortstraw | compensator | long-barrel | 1693.41 | 60.58 | 14.112
Vom Feuer VF-G1 | compensator | flashhider | 1695.62 | 50.74 | 14.130
Deever Tech DSG | compensator | match-barrel | 1696.67 | 42.30 | 14.139
Girardi ES18 | brake | long-barrel | 1698.53 | 48.40 | 14.154
Shrewsbury SM-69 | long-barrel | short-barrel | 1703.40 | 42.19 | 14.195
Kozlov Hind | suppressor | brake | 1704.16 | 45.34 | 14.201
BZI Vatra | suppressor | match-barrel | 1704.64 | 40.42 | 14.205
Hillinger M306 | compensator | match-barrel | 1708.38 | 38.18 | 14.236
Kozlov Hind | long-barrel | short-barrel | 1708.86 | 40.77 | 14.241
Vom Feuer VF5 | oilcan | brake | 1714.15 | 37.33 | 14.285
Girardi ES18 | suppressor | brake | 1722.99 | 44.57 | 14.358
AdB M350 | compensator | flashhider | 1723.22 | 43.74 | 14.360
Duke 556 | long-barrel | short-barrel | 1724.54 | 41.54 | 14.371
Shrewsbury SMS-01 | oilcan | short-barrel | 1728.16 | 36.09 | 14.401
Fortune & Son Laird 350 | compensator | flashhider | 1730.32 | 51.77 | 14.419
Girardi AZ1200 | compensator | long-barrel | 1734.57 | 70.56 | 14.455
AdB FRA | oilcan | brake | 1734.80 | 50.36 | 14.457
Duke 556 | suppressor | short-barrel | 1738.46 | 36.55 | 14.487
Vom Feuer VF5 | oilcan | short-barrel | 1740.02 | 34.11 | 14.500
Kozlov Hind | suppressor | short-barrel | 1743.30 | 39.45 | 14.527
Fairview Kalinga .50 | compensator | match-barrel | 1744.00 | 49.74 | 14.533
Vom Feuer VF5 | oilcan | compensator | 1744.77 | 46.51 | 14.540
Scorpio Nipper .38 | suppressor | short-barrel | 1747.15 | 30.67 | 14.560
Vom Feuer VF5C | oilcan | brake | 1748.87 | 35.66 | 14.574
Vom Feuer VF5 | flashhider | long-barrel | 1750.60 | 27.08 | 14.588
Hillinger Heathen | suppressor | compensator | 1751.64 | 47.79 | 14.597
AdB PD-90 | long-barrel | match-barrel | 1753.09 | 43.38 | 14.609
Scorpio Nipper .38 | long-barrel | short-barrel | 1758.58 | 35.21 | 14.655
Kozlov KZ-59 | suppressor | brake | 1762.03 | 46.44 | 14.684
Vom Feuer VF5 | suppressor | match-barrel | 1762.85 | 37.85 | 14.690
Scorpio Nipper .38 | compensator | flashhider | 1776.42 | 52.91 | 14.804
Shrewsbury SM-69 | suppressor | short-barrel | 1779.51 | 42.46 | 14.829
Girardi AZ1200 | suppressor | compensator | 1786.00 | 70.95 | 14.883
Wortham WCR1 | long-barrel | short-barrel | 1788.41 | 50.91 | 14.903
Vom Feuer VF5C | long-barrel | match-barrel | 1795.15 | 29.49 | 14.960
Hillinger M306 TMR | compensator | match-barrel | 1805.91 | 45.21 | 15.049
Mason & Keen Shortstraw | suppressor | compensator | 1806.35 | 65.85 | 15.053
Hawk & Little Morgan | compensator | short-barrel | 1818.03 | 43.94 | 15.150
Girardi ES18 | compensator | flashhider | 1821.02 | 50.30 | 15.175
BZI Vatra | oilcan | brake | 1821.78 | 44.80 | 15.182
Wortham WCR1 | suppressor | short-barrel | 1827.71 | 42.21 | 15.231
BZI Vatra | long-barrel | short-barrel | 1832.29 | 33.48 | 15.269
Duke 556 | brake | long-barrel | 1832.35 | 61.78 | 15.270
Girardi Super400 | compensator | short-barrel | 1833.53 | 52.21 | 15.279
Vom Feuer VF5C | oilcan | compensator | 1835.45 | 47.51 | 15.295
AdB PD-90 | suppressor | match-barrel | 1844.98 | 44.21 | 15.375
Duke 556 | suppressor | brake | 1846.27 | 56.79 | 15.386
Shrewsbury SMS-01 | long-barrel | short-barrel | 1849.50 | 48.06 | 15.413
Shrewsbury Hobo | oilcan | compensator | 1851.66 | 55.66 | 15.431
Goodwin LMG 6 | suppressor | short-barrel | 1806.19 | 77.39 | 15.478
Hawk & Little Mediator | compensator | short-barrel | 1861.58 | 41.94 | 15.513
Vom Feuer VF-G1 | compensator | match-barrel | 1862.45 | 51.82 | 15.520
Fairview FF-50 | oilcan | compensator | 1864.53 | 49.76 | 15.538
Girardi ES9 | brake | compensator | 1868.63 | 34.41 | 15.572
Fortune & Son Gorse 425 | oilcan | compensator | 1874.19 | 56.26 | 15.618
Hawk & Little Mediator | brake | compensator | 1881.55 | 29.72 | 15.680
Wortham W-22 | oilcan | compensator | 1883.69 | 48.61 | 15.697
Girardi Super400 | brake | compensator | 1884.38 | 35.59 | 15.703
Fairview Kalinga .50 | oilcan | compensator | 1892.95 | 54.42 | 15.775
Shrewsbury SMS-01 | suppressor | short-barrel | 1894.21 | 44.59 | 15.785
Deever Tech DSG | oilcan | short-barrel | 1903.97 | 36.86 | 15.866
AdB M350 | compensator | match-barrel | 1906.35 | 43.91 | 15.886
Vom Feuer VF5C | oilcan | short-barrel | 1909.55 | 38.20 | 15.913
Vom Feuer VF5C | brake | long-barrel | 1910.93 | 32.85 | 15.924
Fortune & Son Laird 350 | compensator | match-barrel | 1911.89 | 52.93 | 15.932
Shrewsbury SM-69 | oilcan | compensator | 1913.23 | 47.88 | 15.944
Fortune & Son Moreland 850 | oilcan | compensator | 1915.75 | 56.41 | 15.965
AdB PD-90 | flashhider | long-barrel | 1920.66 | 43.85 | 16.005
Klose K17 | compensator | flashhider | 1926.04 | 54.12 | 16.050
Schlamm DW-9 | brake | long-barrel | 1926.16 | 54.02 | 16.051
Vom Feuer VF5 | brake | long-barrel | 1929.11 | 37.32 | 16.076
Schlamm DW-9 | oilcan | short-barrel | 1931.50 | 37.65 | 16.096
Fortune & Son Gorse 425 | compensator | long-barrel | 1949.18 | 65.97 | 16.243
Shrewsbury Drifter | oilcan | compensator | 1951.15 | 57.41 | 16.260
Vom Feuer VF5 | long-barrel | short-barrel | 1954.99 | 32.44 | 16.292
Vom Feuer VF5 | compensator | long-barrel | 1959.74 | 44.85 | 16.331
AdB FRA | oilcan | short-barrel | 1962.40 | 43.90 | 16.353
Scorpio Nipper .38 | compensator | match-barrel | 1963.45 | 56.57 | 16.362
Shrewsbury Hobo | compensator | long-barrel | 1972.46 | 71.02 | 16.437
Vom Feuer VF5C | flashhider | long-barrel | 1982.13 | 30.11 | 16.518
Goodwin Comshot 12 | compensator | flashhider | 1983.17 | 62.82 | 16.526
Kozlov Hind | oilcan | compensator | 1994.12 | 53.82 | 16.618
Vom Feuer VF5C | compensator | long-barrel | 1997.51 | 45.43 | 16.646
Schlamm DW-9 | suppressor | brake | 1999.60 | 49.18 | 16.663
Girardi ES18 | compensator | match-barrel | 2000.04 | 49.71 | 16.667
Girardi ES9 | compensator | short-barrel | 2001.59 | 47.40 | 16.680
Hawk & Little Morgan | brake | compensator | 2002.87 | 37.04 | 16.691
Scorpio Nipper .38 | oilcan | compensator | 2015.73 | 57.49 | 16.798
Fairview FF-SR | compensator | flashhider | 2022.85 | 62.28 | 16.857
BZI Vatra | brake | long-barrel | 2024.39 | 43.00 | 16.870
Scorpio Akulus | brake | compensator | 2025.51 | 38.24 | 16.879
Shrewsbury Hobo | suppressor | compensator | 2026.21 | 69.41 | 16.885
Vom Feuer VF5C | suppressor | match-barrel | 2037.81 | 44.05 | 16.982
Fortune & Son Gorse 425 | suppressor | compensator | 2042.45 | 67.53 | 17.020
Kozlov KVGA-12 | compensator | flashhider | 2042.53 | 63.39 | 17.021
Shrewsbury SM-69 | compensator | long-barrel | 2042.65 | 56.48 | 17.022
BZI Vatra | suppressor | short-barrel | 2046.63 | 47.94 | 17.055
Fairview FF-50 | compensator | long-barrel | 2049.54 | 68.66 | 17.080
Kozlov KZ-59 | oilcan | compensator | 2051.73 | 57.00 | 17.098
Shrewsbury Drifter | compensator | long-barrel | 2058.34 | 70.45 | 17.153
Kozlov KZ-59 | long-barrel | short-barrel | 2061.97 | 41.90 | 17.183
Fairview FF-50 | suppressor | compensator | 2064.14 | 64.47 | 17.201
Wortham W-22 | compensator | long-barrel | 2067.12 | 58.07 | 17.226
Vom Feuer VF5C | long-barrel | short-barrel | 2071.62 | 35.38 | 17.263
Fortune & Son Moreland 850 | compensator | long-barrel | 2074.18 | 67.50 | 17.285
Deever Tech DSG | oilcan | brake | 2085.23 | 47.37 | 17.377
Klose K17 | compensator | match-barrel | 2087.60 | 55.82 | 17.397
Hawk & Little .38 | compensator | flashhider | 2098.47 | 46.57 | 17.487
Deever Tech DSG | long-barrel | short-barrel | 2099.59 | 44.62 | 17.497
Vom Feuer VF5 | suppressor | brake | 2102.79 | 48.67 | 17.523
Shrewsbury Drifter | suppressor | compensator | 2109.97 | 65.55 | 17.583
Shrewsbury SM-69 | suppressor | compensator | 2118.76 | 52.54 | 17.656
Vom Feuer VF5 | suppressor | short-barrel | 2128.67 | 43.01 | 17.739
Wortham WCR1 | oilcan | compensator | 2130.95 | 53.33 | 17.758
Fairview Kalinga .50 | compensator | long-barrel | 2131.09 | 63.73 | 17.759
Kozlov KZ-59 | suppressor | short-barrel | 2131.10 | 43.40 | 17.759
Vom Feuer VF5 | suppressor | compensator | 2133.42 | 50.15 | 17.779
Wortham W-22 | suppressor | compensator | 2144.69 | 51.57 | 17.872
Fairview Kalinga .50 | suppressor | compensator | 2145.42 | 61.19 | 17.879
Goodwin Comshot 12 | compensator | match-barrel | 2150.89 | 64.66 | 17.924
Vom Feuer VF5C | suppressor | brake | 2153.60 | 50.01 | 17.947
Goodwin LMG 6 | suppressor | compensator | 1880.52 | 89.76 | 17.952
Hawk & Little Mediator | oilcan | brake | 2155.61 | 46.02 | 17.963
AdB FRA | brake | long-barrel | 2159.18 | 54.02 | 17.993
Hawk & Little Mediator | oilcan | short-barrel | 2175.58 | 34.07 | 18.130
Duke 556 | compensator | flashhider | 2178.17 | 58.85 | 18.151
Hillinger M306 | oilcan | compensator | 2180.16 | 45.68 | 18.168
Fairview FF-SR | compensator | match-barrel | 2185.08 | 63.77 | 18.209
Fortune & Son Moreland 850 | suppressor | compensator | 2185.09 | 69.67 | 18.209
Schlamm DW-9 | long-barrel | short-barrel | 2195.10 | 46.64 | 18.292
AdB FRA | suppressor | brake | 2202.13 | 48.44 | 18.351
Fairview FF-SR | oilcan | compensator | 2213.69 | 64.72 | 18.447
Kozlov KVGA-12 | compensator | match-barrel | 2222.46 | 65.08 | 18.521
Scorpio Akulus | compensator | short-barrel | 2223.08 | 50.71 | 18.526
BZI Vatra | suppressor | brake | 2238.73 | 55.09 | 18.656
Deever Tech DSG | suppressor | short-barrel | 2240.06 | 51.54 | 18.667
Vom Feuer VF5C | suppressor | compensator | 2240.18 | 50.73 | 18.668
Hawk & Little Mediator | brake | long-barrel | 2249.86 | 59.38 | 18.749
Shrewsbury SMS-01 | oilcan | compensator | 2251.52 | 52.04 | 18.763
Fortune & Son Laird 350 | oilcan | compensator | 2253.28 | 61.45 | 18.777
Schlamm DW-9 | oilcan | compensator | 2261.11 | 55.53 | 18.843
Schlamm DW-9 | suppressor | short-barrel | 2268.53 | 44.66 | 18.904
Hawk & Little Mediator | long-barrel | short-barrel | 2269.83 | 42.67 | 18.915
Hawk & Little .38 | compensator | match-barrel | 2270.89 | 49.59 | 18.924
AdB PD-90 | oilcan | brake | 2277.70 | 53.19 | 18.981
Deever Tech DSG | brake | long-barrel | 2280.85 | 56.79 | 19.007
Wortham WCR1 | compensator | long-barrel | 2285.44 | 75.38 | 19.045
BZI Vatra | oilcan | compensator | 2295.01 | 52.10 | 19.125
Mason & Keen Longshot | compensator | short-barrel | 2302.23 | 52.75 | 19.185
Girardi Super400 | compensator | flashhider | 2309.92 | 63.24 | 19.249
Vom Feuer VF5C | suppressor | short-barrel | 2314.28 | 48.92 | 19.286
Hillinger M306 | compensator | long-barrel | 2319.33 | 55.33 | 19.328
Hawk & Little Mediator | suppressor | brake | 2323.06 | 59.11 | 19.359
Kozlov KVGA-12 | oilcan | compensator | 2324.09 | 65.81 | 19.367
Wortham WCR1 | suppressor | compensator | 2324.74 | 66.68 | 19.373
Scorpio Nipper .38 | suppressor | compensator | 2334.57 | 64.58 | 19.455
Hawk & Little Mediator | suppressor | short-barrel | 2343.03 | 43.17 | 19.525
Scorpio Nipper .38 | compensator | long-barrel | 2345.99 | 69.87 | 19.550
Mason & Keen Longshot | brake | compensator | 2348.37 | 43.83 | 19.570
Duke 556 | compensator | match-barrel | 2350.15 | 60.10 | 19.585
Shrewsbury SMS-01 | compensator | long-barrel | 2372.86 | 62.78 | 19.774
AdB FRA | long-barrel | short-barrel | 2386.78 | 46.60 | 19.890
Vom Feuer VF-G1 | oilcan | compensator | 2401.28 | 65.08 | 20.011
Kozlov Hind | compensator | long-barrel | 2401.89 | 63.18 | 20.016
Hillinger M306 | suppressor | compensator | 2404.45 | 57.73 | 20.037
Klose K17 | oilcan | compensator | 2411.75 | 60.27 | 20.098
Shrewsbury SMS-01 | suppressor | compensator | 2417.57 | 57.03 | 20.146
Deever Tech DSG | suppressor | brake | 2421.32 | 60.31 | 20.178
Girardi ES9 | compensator | flashhider | 2423.20 | 53.73 | 20.193
Kozlov KZ-59 | compensator | long-barrel | 2429.11 | 60.87 | 20.243
AdB FRA | suppressor | short-barrel | 2429.73 | 42.36 | 20.248
Kozlov Hind | suppressor | compensator | 2436.33 | 58.71 | 20.303
Goodwin Comshot 12 | oilcan | compensator | 2441.46 | 67.86 | 20.346
Hillinger M306 TMR | oilcan | compensator | 2444.96 | 53.62 | 20.375
AdB PD-90 | brake | long-barrel | 2456.37 | 68.68 | 20.470
Fortune & Son Laird 350 | compensator | long-barrel | 2471.09 | 72.12 | 20.592
Girardi Super400 | compensator | match-barrel | 2485.14 | 65.51 | 20.710
BZI Vatra | compensator | long-barrel | 2497.62 | 52.49 | 20.813
Kozlov KZ-59 | suppressor | compensator | 2498.25 | 59.17 | 20.819
Schlamm DW-9 | compensator | long-barrel | 2524.71 | 66.55 | 21.039
Fairview FF-SR | suppressor | compensator | 2533.18 | 73.55 | 21.110
Fairview FF-SR | compensator | long-barrel | 2543.52 | 80.63 | 21.196
Fortune & Son Laird 350 | suppressor | compensator | 2544.03 | 71.44 | 21.200
Goodwin Comshot 12 | compensator | long-barrel | 2545.45 | 82.29 | 21.212
AdB PD-90 | suppressor | brake | 2548.26 | 65.46 | 21.235
AdB M350 | oilcan | compensator | 2558.90 | 60.17 | 21.324
Hillinger M306 TMR | compensator | long-barrel | 2577.64 | 67.34 | 21.480
Klose K17 | compensator | long-barrel | 2587.85 | 70.01 | 21.565
Goodwin Comshot 12 | suppressor | compensator | 2587.96 | 79.45 | 21.566
Kozlov KVGA-12 | compensator | long-barrel | 2589.59 | 78.55 | 21.580
Girardi ES9 | compensator | match-barrel | 2590.36 | 55.33 | 21.586
Schlamm DW-9 | suppressor | compensator | 2598.15 | 59.51 | 21.651
Hawk & Little .38 | oilcan | compensator | 2608.03 | 54.24 | 21.734
Klose K17 | suppressor | compensator | 2608.86 | 66.76 | 21.741
Hawk & Little Morgan | compensator | flashhider | 2609.25 | 60.53 | 21.744
Kozlov KVGA-12 | suppressor | compensator | 2616.00 | 76.57 | 21.800
AdB FRA | oilcan | compensator | 2617.79 | 66.17 | 21.815
Hillinger M306 TMR | suppressor | compensator | 2637.02 | 61.71 | 21.975
Vom Feuer VF-G1 | compensator | long-barrel | 2696.56 | 72.26 | 22.471
BZI Vatra | suppressor | compensator | 2711.96 | 65.16 | 22.600
Hawk & Little Mediator | compensator | flashhider | 2723.40 | 57.15 | 22.695
Girardi ES18 | oilcan | compensator | 2726.54 | 65.10 | 22.721
Girardi Super400 | oilcan | compensator | 2738.02 | 69.03 | 22.817
Vom Feuer VF-G1 | suppressor | compensator | 2739.18 | 67.77 | 22.827
Scorpio Akulus | compensator | flashhider | 2748.30 | 66.85 | 22.903
Hawk & Little .38 | compensator | long-barrel | 2758.38 | 64.10 | 22.987
Hawk & Little Morgan | compensator | match-barrel | 2785.53 | 62.35 | 23.213
Duke 556 | oilcan | compensator | 2797.77 | 71.20 | 23.315
AdB M350 | compensator | long-barrel | 2808.62 | 72.72 | 23.405
AdB M350 | suppressor | compensator | 2842.14 | 64.99 | 23.685
Hawk & Little .38 | suppressor | compensator | 2865.62 | 69.86 | 23.880
Girardi ES9 | oilcan | compensator | 2867.20 | 62.89 | 23.893
Mason & Keen Longshot | compensator | flashhider | 2868.24 | 61.75 | 23.902
Girardi Super400 | compensator | long-barrel | 2874.59 | 78.47 | 23.955
AdB PD-90 | oilcan | short-barrel | 2889.84 | 53.05 | 24.082
Hawk & Little Mediator | compensator | match-barrel | 2890.52 | 58.85 | 24.088
Scorpio Akulus | compensator | match-barrel | 2918.44 | 70.04 | 24.320
Girardi Super400 | suppressor | compensator | 2956.76 | 82.33 | 24.640
Deever Tech DSG | oilcan | compensator | 2973.21 | 62.92 | 24.777
Girardi ES18 | compensator | long-barrel | 2981.10 | 69.42 | 24.842
Girardi ES18 | suppressor | compensator | 3005.56 | 65.59 | 25.046
Mason & Keen Longshot | compensator | match-barrel | 3035.73 | 63.26 | 25.298
AdB PD-90 | oilcan | compensator | 3041.41 | 65.23 | 25.345
AdB FRA | compensator | long-barrel | 3042.17 | 68.80 | 25.351
AdB PD-90 | long-barrel | short-barrel | 3068.51 | 59.91 | 25.571
Duke 556 | compensator | long-barrel | 3069.79 | 81.87 | 25.582
Duke 556 | suppressor | compensator | 3083.71 | 76.88 | 25.698
AdB FRA | suppressor | compensator | 3085.13 | 61.53 | 25.709
Hawk & Little Morgan | oilcan | compensator | 3101.93 | 64.75 | 25.849
AdB PD-90 | suppressor | short-barrel | 3160.40 | 63.83 | 26.337
Deever Tech DSG | compensator | long-barrel | 3168.83 | 69.46 | 26.407
Girardi ES9 | compensator | long-barrel | 3180.29 | 74.12 | 26.502
Hawk & Little Morgan | compensator | long-barrel | 3181.64 | 76.66 | 26.514
Girardi ES9 | suppressor | compensator | 3183.44 | 68.58 | 26.529
AdB PD-90 | compensator | long-barrel | 3220.08 | 75.06 | 26.834
Scorpio Akulus | oilcan | compensator | 3237.61 | 74.53 | 26.980
Hawk & Little Morgan | suppressor | compensator | 3286.87 | 80.63 | 27.391
Deever Tech DSG | suppressor | compensator | 3309.30 | 76.83 | 27.577
AdB PD-90 | suppressor | compensator | 3311.96 | 79.05 | 27.600
Scorpio Akulus | compensator | long-barrel | 3321.14 | 84.91 | 27.676
Mason & Keen Longshot | oilcan | compensator | 3350.39 | 68.49 | 27.920
Scorpio Akulus | suppressor | compensator | 3373.08 | 85.80 | 28.109
Mason & Keen Longshot | compensator | long-barrel | 3529.00 | 78.24 | 29.408
Mason & Keen Longshot | suppressor | compensator | 3598.91 | 80.67 | 29.991
Hawk & Little Mediator | oilcan | compensator | 4037.16 | 71.24 | 33.643
Hawk & Little Mediator | compensator | long-barrel | 4131.41 | 84.61 | 34.428
Hawk & Little Mediator | suppressor | compensator | 4204.61 | 84.33 | 35.038