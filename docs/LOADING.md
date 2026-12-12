# How long the 3D page takes to be usable

`tools/bolt-on-gui/bolt-on-3d.html` is one file that opens from disk. This page
records how long it takes to get to a screen a player can work in, and what was
done to make that quicker.

## What is measured

`tools/bolt-on-gui/measure-load.js` opens the built page from `file://` in a
headless Chrome, slows the processor down to stand in for a tablet, and reads
the marks a small probe takes on its own:

| mark | meaning |
| --- | --- |
| first paint | the browser has painted the page once |
| part list drawn | the nine mount rows are in the page, so the list can be clicked |
| gun drawn | the gun's geometry has been drawn on the canvas |
| icon sheet ready | the part picture sheet is in CSS and the browser has decoded it |
| usable | the list and the gun are both there: the screen can be worked in |
| main thread free | the page has stopped doing long work |

The probe only reads. Two of its marks look at what the page did (`#slots` rows,
the CSS variable for the sheet) and one hooks `drawElements`, which is the call
the viewer makes for mesh geometry. Nothing in the page is changed for the test.

## Conditions

- Chrome, headless, 1280×900, page opened from `file://`, disk cache warm.
- Emulated CPU throttling: 4× slower (5 runs) and 8× slower (3 runs).
- The middle run is the median, in milliseconds from the start of the page.
- Same machine, same Chrome, same probe for both builds.

Repeat it with:

```sh
cd tools/bolt-on-gui
node measure-load.js --runs 5 bolt-on-3d.html
node measure-load.js --runs 5 --throttle 8 /path/to/older/bolt-on-3d.html
node measure-load.js --runs 5 --throttle 4 /path/to/older/bolt-on-3d.html bolt-on-3d.html
```

Set `BOLT_ON_CHROME` when Chrome is not on the path. `BOLT_ON_SAMPLES=1` prints
every run, not just the median.

## Before and after

Before: `bolt-on-3d.html`, 2,166,146 bytes, decoding all three rifles and all 59
parts before the first frame.

After: `bolt-on-3d.html`, 693,459 bytes, decoding the rifle on screen and the
fitted parts only, with every model block packed.

Medians, 4× slower processor, 5 runs:

| stage | before | after |
| --- | --- | --- |
| first paint | 90 ms | 62 ms |
| part list drawn | 417 ms | 99 ms |
| gun drawn | 251 ms | 218 ms |
| icon sheet ready | 450 ms | 316 ms |
| usable | 420 ms | 278 ms |
| main thread free | 409 ms | 278 ms |

Medians, 8× slower processor, 3 runs:

| stage | before | after |
| --- | --- | --- |
| first paint | 118 ms | 102 ms |
| part list drawn | 740 ms | 232 ms |
| gun drawn | 506 ms | 418 ms |
| icon sheet ready | 816 ms | 530 ms |
| usable | 748 ms | 423 ms |
| main thread free | 812 ms | 437 ms |

The list is what a player touches first, and it is now on screen in about a
fifth of the old time at 4× and a third at 8×. The gun still needs its own model
and the WebGL setup, so it is about 70 ms quicker, not five times quicker.

## What changed

1. **The models are packed.** `build-3d.js` gzips each model and writes it as a
   block of its own, `<script type="application/json" id="model-…" data-pack="gzip">`.
   The plain base64 was 1.86 MB of the 2.17 MB file; packed it is 365 KB. The
   page unpacks a block with the browser's own `DecompressionStream`, so there
   is still no library, no network call and no second file. The page went from
   2,166,146 to 693,459 bytes.
2. **The part list and the sheet are drawn first.** `app.js` builds the mount
   rows, the nine mounts and the whole sheet, then waits two frames and only
   then starts the gun. Before, `initView()` ran before `render()` and the list
   waited for every model.
3. **Only the rifle on screen is decoded.** `viewer.js` decodes one rifle for
   the first frame and keeps the other two until the rifle switch asks for one.
   `setRifle` returns a promise and the gun changes when the model is there.
   The same is true of a part: `setParts` decodes the parts that are fitted and
   nothing else, and a part joins the gun on the next frame after it arrives.
4. **The icon sheet is handed to CSS late.** A part row shows its dark plate as
   a placeholder first; the 112 KB sheet goes in on an idle moment after the
   gun, or at once when the parts panel or a part list is opened.
5. **A small line says what is happening.** "Drawing the gun…" sits in the gun
   view while the rifle decodes and removes itself; the part list and the sheet
   beside it are already usable and are never covered by a spinner.

## The shot sounds, and the page they cost

The twelve shot sounds are 759,930 bytes as the mod ships them (WAV, 44.1 kHz,
16-bit mono, 0.62 s to 0.95 s each). They travel inside the page in one block of
their own, `#sound-block`, gzipped and base64, next to the models. The page
unpacks that block only when a sound is first played: `test-load.js` checks that
nothing is unpacked on the first screen.

To keep the block small, each clip is mixed to 22,050 samples a second, cut to
0.40 s and faded out over the last 60 ms. The twelve packed clips are 248,924
bytes inside the page, and the small list beside them (`#sound-index`: id, use,
where the clip starts, how long it is) is about 1 KB.

| Page | Before the sounds | With the sounds |
| --- | --- | --- |
| `bolt-on-3d.html` | 701,302 bytes | 967,665 bytes |
| `bolt-on-editor.html` | 271,152 bytes | 538,525 bytes |

A 0.45 s cut came first and gave a 275,844-byte block and a 994,578-byte page,
which is within 5 KB of 1,000,000 and too close for a budget to mean anything.
The cut came from the clips, not the feature: 0.40 s gives 248,924 bytes of
block and a 967,665-byte page. `test-sounds.js` and `test-load.js` fail if the
page passes 1,000,000 bytes or the block passes 320,000 bytes. If a later clip
needs more room, cut the length or the rate first; the row, the length and the
sound itself stay.

## The share code, and the page it costs

A build goes out as one short text code (`share.js`): about 51 characters for an
empty build and 71 for a build with all nine mounts filled, including the name.
The code adds about 17 KB to each page: `bolt-on-3d.html` is now 984,791 bytes
and `bolt-on-editor.html` is 554,171 bytes, so the 1,000,000-byte budget still
holds with about 15 KB to spare. There is no lookup table in the page: a part is
one number, its place in the catalogue, and a version number in the code makes
a page with a different catalogue refuse a code from another version.

## What did not help

Unpacking the rifle's bytes during the first paint, so the gun would start from
ready bytes, measured 211 ms against 218 ms at 4×: inside the noise of five
runs. It is not in the build.

Measuring "gun drawn" by reading pixels back from the canvas was dropped too. It
had to guess where the gun was and it made the page slower by asking. The
`drawElements` hook is smaller and exact.
