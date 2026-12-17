/* Build the optional 3D editor: bolt-on-3d.html.
 *
 * It is index.html with the gun canvas, the rifle switch, the viewer, the
 * three rifles and all 70 part models in one file, so it opens from file://
 * with no server. The models and the mount table are inlined because a
 * browser refuses to fetch a local folder from file://.
 *
 * Usage: node build-3d.js
 */

const fs = require("node:fs");
const path = require("node:path");
const zlib = require("node:zlib");

const here = __dirname;
const root = path.resolve(here, "..", "..");
const read = (name) =>
  fs.readFileSync(path.join(here, name), "utf8").replace(/\r\n/g, "\n");
// The page carries the code without comments or spare space. The source files
// keep both.
const shrink = require("./pack.js");
// The models go in as a smaller copy: no texture coordinates, positions in 16
// bits, and a 10-cell LOD so all 70 part models fit inside the page size budget.
// `models.js` says what that costs and why it cannot be seen. The files on disk
// keep the full detail. `BOLT_ON_FULL=1` keeps the files as they are, for a
// picture of the page beside a picture of the small one.
const modelFile = require("./models.js");
const keepFull = process.env.BOLT_ON_FULL === "1";
const lodCells = 9;
// A model that is already tight can come out a few bytes bigger once its views
// are split, so the smaller of the two goes in.
const smaller = (bytes) => {
  if (keepFull) {
    return bytes;
  }
  const small = modelFile.compact(bytes);
  const page = modelFile.lod(small, lodCells);
  const best = page.length <= small.length ? page : small;
  return best.length <= bytes.length ? best : bytes;
};

// A Windows checkout reads files with CRLF endings; read() normalizes them,
// so the built page ships LF like the sources in git.
let html = read("index.html");

const block = /<!-- VIEW:START -->[\s\S]*?<!-- VIEW:END -->/;
if (!block.test(html)) {
  throw new Error("index.html has no VIEW block");
}
html = html.replace(
  block,
  () => `<!-- VIEW:START -->
    <div id="view" class="view">
      <canvas id="view-canvas" aria-label="The gun with the fitted parts"></canvas>
      <p class="view-loading" id="view-loading" role="status">Drawing the gun&hellip;</p>
      <div class="rifles" role="group" aria-label="Rifle">
        <button class="rifle" type="button" data-rifle="carbine">Carbine</button>
        <button class="rifle" type="button" data-rifle="rifle">Rifle</button>
        <button class="rifle" type="button" data-rifle="marksman">Marksman</button>
      </div>
      <div id="mounts" class="mounts"></div>
      <p class="view-fallback" id="view-fallback" hidden></p>
    </div>
    <section class="builds" aria-labelledby="builds-title">
      <div class="builds-head">
        <h3 id="builds-title">Saved builds</h3>
        <span id="builds-count" class="builds-count">0 saved</span>
      </div>
      <div class="builds-save">
        <label class="field">
          <span>Name</span>
          <input id="build-name" type="text" maxlength="40" placeholder="Quiet rifle" autocomplete="off">
        </label>
        <button id="build-save" class="small" type="button">Save build</button>
      </div>
      <ul id="build-list" class="build-list"></ul>
      <p id="build-status" class="status" role="status"></p>
      <div class="share">
        <div class="share-head">
          <h3 id="share-title">Share build</h3>
          <button id="share-build" class="small" type="button">Share build</button>
        </div>
        <p class="hint">One short code holds every part, its finish and the sound picked for it. Send it as text; another player pastes it in their own editor.</p>
        <label class="field">
          <span>Build code</span>
          <textarea id="share-code" class="share-code" rows="3" spellcheck="false" readonly placeholder="Press Share build to make a code."></textarea>
        </label>
        <div class="share-actions">
          <button id="share-copy" class="ghost small" type="button">Copy code</button>
          <span id="share-length" class="share-length"></span>
        </div>
        <p id="share-status" class="status" role="status"></p>
        <label class="field">
          <span>Load build from code</span>
          <textarea id="share-input" class="share-code" rows="3" spellcheck="false" placeholder="Paste a code here, then press Read code."></textarea>
        </label>
        <div class="share-actions">
          <button id="share-read" class="small" type="button">Read code</button>
          <button id="share-load" class="small" type="button" hidden>Load this build</button>
        </div>
        <div id="share-preview" class="share-preview" hidden></div>
        <p id="share-message" class="status" role="status"></p>
      </div>
      <details class="export-box">
        <summary>Move builds to another browser</summary>
        <p class="hint">Press Copy build list, then paste the text into this box in the other browser and press Read in. A broken text is refused and nothing is lost.</p>
        <textarea id="build-text" rows="6" spellcheck="false"></textarea>
        <div class="actions">
          <button id="build-copy" class="ghost small" type="button">Copy build list</button>
          <button id="build-read" class="small" type="button">Read in</button>
        </div>
      </details>
    </section>
    <!-- VIEW:END -->`,
);

html = html.replace(
  '<link rel="stylesheet" href="style.css">',
  () => `<style>\n${shrink.css(read("style.css"))}\n</style>`,
);

// The part pictures: one sheet and one rectangle per part.
const icons = require("./icons.js");
html = icons.inject(html);
const sheetBytes = icons.load().bytes;

// No sound block: synth.js makes each shot in the page from the gun
// registry's numbers, so the page carries no audio.

// The starter builds that ship with the page.
const starters = require("./starters.js");
html = starters.inject(html);
const starterCount = starters.load().builds.length;

// The version and the build day, in the corner of the page.
const info = require("./build-info.js");
html = info.inject(html);
const stamp = info.text();

// The part models: one base64 GLB per id, in the order of the model index.
const index = JSON.parse(
  fs.readFileSync(path.join(root, "assets", "models", "index.json"), "utf8"),
);
const models = {};
let bytes = 0;
for (const entry of index.models) {
  const file = path.join(root, "assets", "models", entry.file);
  const data = smaller(fs.readFileSync(file));
  bytes += data.length;
  models[entry.id] = data.toString("base64");
}

// The rifles and their mount tables.
const gunIndex = JSON.parse(
  fs.readFileSync(path.join(root, "assets", "models", "guns", "index.json"), "utf8"),
);
const rifles = {};
let gunBytes = 0;
for (const entry of gunIndex.rifles) {
  const data = smaller(fs.readFileSync(path.join(root, "assets", "models", "guns", entry.file)));
  gunBytes += data.length;
  rifles[entry.id] = data.toString("base64");
}

// The mount tables stay in one small block. Each part and each rifle gets a
// block of its own, gzipped and then base64, so the page reads one model's
// bytes when it needs them and the file is a third of the size: the plain
// base64 was 1.86 MB and is 365 KB packed. The browser unpacks a block with
// its own DecompressionStream, so there is no library and no second file.
const pack = (text) => zlib.gzipSync(Buffer.from(text, "base64"), { level: 9 }).toString("base64");
const blocks = [];
blocks.push(
  `<script type="application/json" id="gun-index">${JSON.stringify(gunIndex)}</script>`,
);
for (const id of Object.keys(rifles)) {
  blocks.push(
    `<script type="application/json" id="gun-${id}" data-pack="gzip">${pack(rifles[id])}</script>`,
  );
}
for (const id of Object.keys(models)) {
  blocks.push(
    `<script type="application/json" id="model-${id}" data-pack="gzip">${pack(models[id])}</script>`,
  );
}

html = html.replace("</main>", () => `</main>\n${blocks.join("\n")}`);

// The viewer must load before app.js, which asks for window.BoltOnViewer at once.
const scripts =
  '<script src="logic.js"></script>\n<script src="synth.js"></script>\n<script src="finishes.js"></script>\n' +
  '<script src="builds.js"></script>\n<script src="share.js"></script>';
if (!html.includes(scripts)) {
  throw new Error("index.html does not list its scripts in the order this build expects");
}
html = html.replace(
  scripts,
  () =>
    `<script>\n${shrink.js(read("logic.js"))}\n</script>\n<script>\n${shrink.js(read("synth.js"))}\n</script>\n` +
    `<script>\n${shrink.js(read("finishes.js"))}\n</script>\n` +
    `<script>\n${shrink.js(read("builds.js"))}\n</script>\n<script>\n${shrink.js(read("share.js"))}\n</script>\n` +
    `<script>\n${shrink.js(read("viewer.js"))}\n</script>`,
);
html = html.replace(
  '<script src="app.js"></script>',
  () => `<script>\n${shrink.js(read("app.js"))}\n</script>`,
);

const leftovers = html.match(/(?:src|href)="[^"#]+\.(?:js|css)"/g);
if (leftovers) {
  throw new Error(`still links to files: ${leftovers.join(", ")}`);
}

const out = path.join(here, "bolt-on-3d.html");
fs.writeFileSync(out, html);
console.log(
  `wrote ${path.relative(process.cwd(), out)} (${html.length} bytes, ${index.models.length} parts, ` +
    `${gunIndex.rifles.length} rifles, ${bytes} part bytes, ${gunBytes} rifle bytes, ` +
    `${sheetBytes} icon bytes, no sound block, ${starterCount} starter builds, ${stamp})`,
);
