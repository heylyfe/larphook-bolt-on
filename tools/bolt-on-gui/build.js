// Build one self-contained HTML file from index.html, style.css, logic.js and
// app.js. The result opens from file:// with no server and no missing files.
//
// Usage: node build.js

const fs = require("node:fs");
const path = require("node:path");

const here = __dirname;
const read = (name) => fs.readFileSync(path.join(here, name), "utf8");
// The page carries the code without comments or spare space. The source files
// keep both.
const pack = require("./pack.js");

let html = read("index.html");

html = html.replace(
  '<link rel="stylesheet" href="style.css">',
  () => `<style>\n${pack.css(read("style.css"))}\n</style>`,
);

for (const name of ["logic.js", "finishes.js", "builds.js", "share.js", "app.js"]) {
  const tag = `<script src="${name}"></script>`;
  if (!html.includes(tag)) {
    throw new Error(`index.html has no ${tag}`);
  }
  html = html.replace(tag, () => `<script>\n${pack.js(read(name))}\n</script>`);
}

// The part pictures: one sheet and one rectangle per part.
const icons = require("./icons.js");
html = icons.inject(html);
const sheetBytes = icons.load().bytes;

// The twelve shot sounds, in one packed block that the page unpacks on the
// first play.
const sounds = require("./sounds.js");
html = sounds.inject(html);
const soundBytes = sounds.block().length;

// The starter builds that ship with the page.
const starters = require("./starters.js");
html = starters.inject(html);
const starterCount = starters.load().builds.length;

// The version and the build day, in the corner of the page.
const info = require("./build-info.js");
html = info.inject(html);
const stamp = info.text();

const leftovers = html.match(/(?:src|href)="[^"#]+\.(?:js|css)"/g);
if (leftovers) {
  throw new Error(`still links to files: ${leftovers.join(", ")}`);
}

const out = path.join(here, "bolt-on-editor.html");
fs.writeFileSync(out, html);
console.log(
  `wrote ${path.relative(process.cwd(), out)} (${html.length} bytes, ${sheetBytes} bytes of pictures, ` +
    `${soundBytes} sound bytes, ${starterCount} starter builds, ${stamp})`,
);
