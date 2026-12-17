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

```text
cd tools/bolt-on-gui
node measure-load.js --runs 5 bolt-on-3d.html
node measure-load.js --runs 5 --throttle 8 older/bolt-on-3d.html
node measure-load.js --runs 5 --throttle 4 older/bolt-on-3d.html bolt-on-3d.html
```

Set `BOLT_ON_CHROME` when Chrome or Edge is not in a usual place:

```powershell
$env:BOLT_ON_CHROME = "C:\Program Files\Google\Chrome\Application\chrome.exe"
node measure-load.js --runs 5 bolt-on-3d.html
```

Set `$env:BOLT_ON_SAMPLES = "1"` in PowerShell (or `BOLT_ON_SAMPLES=1` on
Linux) to print every run, not just the median.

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

**This block is gone.** The page now makes each shot itself from a few
measured numbers per gun (`synth.js`, `docs/GUIDE.md#sounds`) and carries no audio;
the section below is the history of the block. See *The sound block removed*
further down for the numbers now.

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

## Giving the page its room back

The page was 984,810 bytes against a 1,000,000-byte budget, so the next feature
had nowhere to go. Nothing was dropped: the same 59 parts, three rifles, twelve
sounds, five finishes and all the tests are there. What changed is how the same
content is written down.

What the page held, biggest first, before the cuts:

| part of the page | bytes |
| --- | --- |
| the twelve shot sounds, packed | 248,924 |
| the part pictures, sheet and rectangles | 152,217 |
| the editor code: `logic`, `finishes`, `builds`, `share`, `viewer`, `app` | 147,824 |
| the 59 part models, packed | 311,236 |
| the three rifles, packed | 64,585 |
| the style sheet | 28,501 |
| the catalogue | 12,556 |
| the page itself: markup, the sound list, the starter builds | 18,967 |

Three cuts did the work, and none of them can be seen:

1. **The sounds at 15,000 samples a second, not 22,050.** The block went from
   248,924 to 169,392 bytes. **This cut was wrong and was taken back:** a real
   shot keeps most of its crack above 1 kHz and up to 8 kHz, and 15,000 Hz threw
   that away, so the clips sounded like a low thump. The page now carries them at
   32,000 Hz and the block is 358,592 bytes; `docs/GUIDE.md#sounds` has the numbers and
   the windows the clips are held to. The peak stays within 0.05 of the old clip
   (0.90 to 0.86) and the level within 0.8 dB (−21.4 to −22.1 dB RMS on the
   quietest clip), and every clip is still 0.40 s long. A 0.45 s cut and a 30 ms
   fade were tried and made no difference worth taking.
2. **The part models without texture coordinates, with positions in 16 bits.**
   No part has a texture, so the coordinates were 201 KB of bytes the viewer
   never reads. The positions were 12 bytes each; the same point as a signed
   16-bit number is 6, and one scale and one offset for the whole part put them
   back where they were: the worst corner of any of the 62 models moves 0.006 mm.
   The model blocks went from 311,236 to 253,136 bytes and the rifles from
   64,585 to 62,329. `test-models.js` checks the triangles, the normals, the
   colours and the box of every file against the original.
3. **The code and the style, without comments or spare space.** The source files
   keep both; only the copy in the page is stripped. That took the scripts from
   147,824 to 102,933 bytes and the style sheet from 28,501 to 22,443.

The pictures were looked at: the page was opened in a headless Chrome at
1024×768 and at 390×844, with a build on all nine mounts and with the suppressed
build, before the cuts and after. At 1024×768, 96 pixels of 786,432 moved by
more than 2 of 255 on the full build and 89 on the suppressed one (0.01%), with
a mean difference of 0.002 of 255: the edge of the gun, one step darker. At
390×844 both builds differ by 5%, and all of it is the strip of mounts at the
foot of the screen, which one capture caught and the other did not; the gun, the
mounts and the text are the same.

| Page | Before | After the model and code cuts | Now |
| --- | --- | --- | --- |
| `bolt-on-3d.html` | 984,810 bytes | 793,970 bytes | 985,079 bytes |
| `bolt-on-editor.html` | 554,190 bytes | 438,209 bytes | 629,209 bytes |

The last column is after the sounds went back to 32,000 Hz (`docs/GUIDE.md#sounds`),
which costs 188,876 bytes of block, and after the desktop workbench layout.
The model and code cuts are still in place:
without them the page would be 1,096,384 bytes, over the 1,000,000-byte budget.

The bare text of the page is not compressed: it opens from `file://`, where no
server can gzip it. Everything that can be packed already is, in blocks the
browser unpacks with its own `DecompressionStream`.

## The sound block removed

The packed clips were the largest single thing in the page. They are replaced by
`synth.js`, which makes a shot for the picked gun when it is first played, so the
page carries no audio at all: no `#sound-block`, no `#sound-index`, no
`sounds.js`. `test-load.js` fails if a sound block or packed audio comes back,
and checks that no sound is made before one is played, so the first screen does
no sound work.

| Page | With the sound block | Now |
| --- | --- | --- |
| `bolt-on-3d.html` | 985,079 bytes | 661,949 bytes |
| `bolt-on-editor.html` | 629,209 bytes | 306,188 bytes |

The difference, about 323 KB per page, is the 358 KB block less what the synth,
the gun registry (`#gun-registry`, the 63 guns with their measured numbers) and
the gun picker add. The bytes are counted with LF line ends, as the repository
now stores every text file (`.gitattributes`). Making a shot costs about 35 ms
in Node and up to 170 ms for the slowest, once per gun, case and take; it
happens on the first press of a sound, not on load.

The load times in the tables above were measured with the block in the page.
They were not measured again for this change: the block was never unpacked on
the first screen, so its cost was its bytes, which are now gone.

## The share code, and the page it costs

A build goes out as one short text code (`share.js`): about 51 characters for an
empty build and 71 for a build with all nine mounts filled, including the name.
The code adds about 17 KB to each page: `bolt-on-3d.html` came out of that work
at 984,810 bytes and `bolt-on-editor.html` at 554,190. That was within 15 KB of
the 1,000,000-byte budget, which is why the page was cut down afterwards; it was
later 985,079 and 629,209, and since the sound block went it is 661,949 and
306,188. There is no lookup table in the page: a part is
one number, its place in the catalogue, and a version number in the code makes
a page with a different catalogue refuse a code from another version.

## What did not help

Unpacking the rifle's bytes during the first paint, so the gun would start from
ready bytes, measured 211 ms against 218 ms at 4×: inside the noise of five
runs. It is not in the build.

Measuring "gun drawn" by reading pixels back from the canvas was dropped too. It
had to guess where the gun was and it made the page slower by asking. The
`drawElements` hook is smaller and exact.
