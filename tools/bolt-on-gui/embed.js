/* Copy catalogue.json and the gun registry into index.html, and the registry
 * into legacy main.lua.
 *
 * A browser cannot fetch a local JSON file from file://, so the page carries
 * the catalogue and the gun registry in script blocks. The Lua sandbox has no
 * JSON decoder and no `load`, so legacy main.lua carries the registry as a table
 * between its GUNS markers. Run this after any change to catalogue.json or
 * assets/guns/guns.json:
 *
 *   node embed.js
 *
 * It also writes each class's average sound back into guns.json, so the file
 * shows the fallback every unmeasured gun uses.
 */

"use strict";

const fs = require("fs");
const path = require("path");
const guns = require("./guns.js");

const dir = __dirname;
const cataloguePath = path.join(dir, "catalogue.json");
const indexPath = path.join(dir, "index.html");

const catalogue = JSON.parse(fs.readFileSync(cataloguePath, "utf8"));
const registry = guns.load();
const problems = guns.problems(registry, catalogue);
if (problems.length) {
  console.error("assets/guns/guns.json:\n  " + problems.join("\n  "));
  process.exit(1);
}

const lf = (text) => text.replace(/\r\n/g, "\n");

function writeIfChanged(file, text) {
  const before = fs.existsSync(file) ? lf(fs.readFileSync(file, "utf8")) : null;
  if (before !== text) {
    fs.writeFileSync(file, text);
  }
}

// The registry with its class averages, as the one source file.
writeIfChanged(guns.registryPath, JSON.stringify(registry, null, 2) + "\n");

// The page copy leaves out the notes for people; the data is the same.
function pageRegistry() {
  const copy = JSON.parse(JSON.stringify(registry));
  delete copy.about;
  delete copy.sources;
  return copy;
}

function replaceBlock(html, start, end, block, what) {
  const from = html.indexOf(start);
  const to = html.indexOf(end);
  if (from === -1 || to === -1 || to < from) {
    console.error(`index.html is missing the ${what} markers`);
    process.exit(1);
  }
  return html.slice(0, from) + block + html.slice(to + end.length);
}

let html = lf(fs.readFileSync(indexPath, "utf8"));
html = replaceBlock(
  html,
  "<!-- CATALOGUE:START -->",
  "<!-- CATALOGUE:END -->",
  "<!-- CATALOGUE:START -->\n" +
    '<script type="application/json" id="catalogue-data">' +
    JSON.stringify(catalogue) +
    "</script>\n" +
    "<!-- CATALOGUE:END -->",
  "CATALOGUE",
);
html = replaceBlock(
  html,
  "<!-- GUNS:START -->",
  "<!-- GUNS:END -->",
  "<!-- GUNS:START -->\n" +
    '<script type="application/json" id="gun-registry">' +
    JSON.stringify(pageRegistry()) +
    "</script>\n" +
    "<!-- GUNS:END -->",
  "GUNS",
);
writeIfChanged(indexPath, html);

const main = lf(fs.readFileSync(guns.mainPath, "utf8"));
writeIfChanged(guns.mainPath, guns.withBlock(main, guns.luaBlock(registry)));

console.log(
  `embedded ${catalogue.items.length} items and ${registry.guns.length} guns into index.html; ` +
    `wrote the GUNS block in legacy main.lua`,
);

module.exports = { pageRegistry };
