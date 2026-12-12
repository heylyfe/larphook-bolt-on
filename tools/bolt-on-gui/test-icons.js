/* Tests for the part pictures, with no browser.
 *
 *   node test-icons.js
 *
 * Covers: every part has a rectangle in the sheet, no two parts share one, the
 * sheet stays under 200 KB, a rebuild gives the same bytes, every cell holds a
 * lit part, and the built pages carry the sheet that every part row draws.
 */

"use strict";

const assert = require("assert");
const fs = require("fs");
const os = require("os");
const path = require("path");
const zlib = require("zlib");
const { execFileSync } = require("child_process");

const icons = require("./icons.js");

const ROOT = path.resolve(__dirname, "..", "..");
const DIR = path.join(ROOT, "assets", "models", "icons");
const SHEET = path.join(DIR, "parts.png");
const INDEX = path.join(DIR, "index.json");
const BUILDER = path.join(ROOT, "tools", "bolt-on-models", "build_icons.js");
const BUDGET = 200 * 1024;

const catalogue = JSON.parse(fs.readFileSync(path.join(__dirname, "catalogue.json"), "utf8"));
const index = JSON.parse(fs.readFileSync(INDEX, "utf8"));
const sheet = fs.readFileSync(SHEET);

// ---- One rectangle per part, inside the sheet, and no two the same.

assert.strictEqual(
  index.icons.length,
  catalogue.items.length,
  "the sheet has a cell for every part"
);
assert.ok(
  index.columns * index.rows >= index.icons.length,
  "the grid holds every part"
);
assert.ok(
  index.columns * (index.rows - 1) < index.icons.length,
  "the grid has no empty row"
);

const byId = new Map();
for (const icon of index.icons) {
  assert.ok(!byId.has(icon.id), "no part has two cells: " + icon.id);
  byId.set(icon.id, icon);
  assert.ok(icon.x >= 0 && icon.y >= 0, icon.id + " starts inside the sheet");
  assert.ok(icon.x + icon.w <= index.width, icon.id + " ends inside the sheet on x");
  assert.ok(icon.y + icon.h <= index.height, icon.id + " ends inside the sheet on y");
  assert.strictEqual(icon.w, index.cell);
  assert.strictEqual(icon.h, index.cell);
}
for (const item of catalogue.items) {
  assert.ok(byId.has(item.id), "every part in the catalogue has a picture: " + item.id);
}
for (const icon of index.icons) {
  assert.ok(
    catalogue.items.some((item) => item.id === icon.id),
    "the sheet has no cell for a part the catalogue does not know: " + icon.id
  );
}

// Every part row draws its picture from its own rectangle.
const placed = new Set();
for (const item of catalogue.items) {
  const icon = byId.get(item.id);
  const key = icon.x + "," + icon.y;
  assert.ok(!placed.has(key), "two parts share one rectangle: " + item.id);
  placed.add(key);
}
assert.strictEqual(
  placed.size,
  catalogue.items.length,
  "every part draws its own picture"
);

// ---- The sheet is small enough, and a rebuild gives the same bytes.

assert.ok(sheet.length < BUDGET, `the sheet is ${sheet.length} bytes, over the ${BUDGET} budget`);

const temp = fs.mkdtempSync(path.join(os.tmpdir(), "bolt-on-icons-"));
execFileSync(process.execPath, [BUILDER, "--out", temp], { stdio: "ignore" });
const again = fs.readFileSync(path.join(temp, "parts.png"));
assert.ok(again.equals(sheet), "a rebuild gives the same bytes");
const indexAgain = JSON.parse(fs.readFileSync(path.join(temp, "index.json"), "utf8"));
assert.deepStrictEqual(indexAgain, index, "a rebuild gives the same rectangles");
fs.rmSync(temp, { recursive: true, force: true });

// ---- Every cell holds a lit part, so it reads at 48 pixels.

const image = decodePng(sheet);
assert.strictEqual(image.width, index.width);
assert.strictEqual(image.height, index.height);

let darkest = 255;
let smallest = 1;
for (const icon of index.icons) {
  let covered = 0;
  let lit = 0;
  let minX = icon.w;
  let maxX = -1;
  let minY = icon.h;
  let maxY = -1;
  for (let y = 0; y < icon.h; y++) {
    for (let x = 0; x < icon.w; x++) {
      const at = ((icon.y + y) * image.width + icon.x + x) * 4;
      if (image.pixels[at + 3] <= 40) {
        continue;
      }
      covered += 1;
      lit +=
        (image.pixels[at] * 0.2126 +
          image.pixels[at + 1] * 0.7152 +
          image.pixels[at + 2] * 0.0722) /
        255;
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    }
  }
  assert.ok(covered > 0, icon.id + " draws nothing");
  // A long thin part covers a few pixels but must still span its cell.
  const reach = Math.max(maxX - minX, maxY - minY) / (icon.w - 1);
  assert.ok(reach > 0.6, icon.id + " only spans " + Math.round(reach * 100) + "% of its cell");
  const share = covered / (icon.w * icon.h);
  assert.ok(share > 0.02, icon.id + " fills only " + Math.round(share * 100) + "% of its cell");
  const mean = lit / covered;
  assert.ok(mean > 0.16, icon.id + " is too dark to read: " + mean.toFixed(2));
  smallest = Math.min(smallest, share);
  darkest = Math.min(darkest, mean);
}

// ---- The built pages carry the sheet, so every part row can draw it.

for (const page of ["bolt-on-editor.html", "bolt-on-3d.html"]) {
  const file = path.join(__dirname, page);
  if (!fs.existsSync(file)) {
    continue;
  }
  const html = fs.readFileSync(file, "utf8");
  const match = html.match(
    /<script type="application\/json" id="icon-data">([\s\S]*?)<\/script>/
  );
  assert.ok(match, page + " has no icon-data block; run node build.js");
  const data = JSON.parse(match[1]);
  assert.ok(data.sheet.startsWith("data:image/png;base64,"), page + " carries the sheet inline");
  assert.ok(
    data.sheet === "data:image/png;base64," + sheet.toString("base64"),
    page + " carries a stale sheet; run node build.js"
  );
  assert.strictEqual(
    Object.keys(data.icons).length,
    catalogue.items.length,
    page + " has a picture for every part"
  );
  for (const item of catalogue.items) {
    assert.ok(data.icons[item.id], page + " cannot draw " + item.id);
  }
}

// The sheet is the same one the builder makes now, so the pages cannot drift.
assert.strictEqual(icons.load().bytes, sheet.length);

console.log(
  `icons: ${catalogue.items.length} parts, one ${sheet.length} byte sheet, ${index.columns}x${index.rows} cells of ${index.cell}px`
);
console.log(
  `icons: every cell holds a lit part (thinnest ${Math.round(
    smallest * 100
  )}% of the cell, darkest ${darkest.toFixed(2)})`
);
console.log("icons: a rebuild gives the same bytes and the same rectangles");
console.log("icons: every part row draws its own rectangle");

/* ---- A small PNG reader for the checks above. */

function decodePng(buffer) {
  assert.ok(buffer.slice(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])), "a PNG file");
  let offset = 8;
  let width = 0;
  let height = 0;
  const parts = [];
  while (offset + 8 <= buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.toString("ascii", offset + 4, offset + 8);
    const body = buffer.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      width = body.readUInt32BE(0);
      height = body.readUInt32BE(4);
      assert.strictEqual(body[8], 8, "8 bit pixels");
      assert.strictEqual(body[9], 6, "RGBA pixels");
    } else if (type === "IDAT") {
      parts.push(body);
    }
    offset += 12 + length;
  }
  const raw = zlib.inflateSync(Buffer.concat(parts));
  const stride = width * 4;
  const pixels = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    assert.strictEqual(filter, 0, "the sheet uses no row filter");
    raw.copy(pixels, y * stride, y * (stride + 1) + 1, (y + 1) * (stride + 1));
  }
  return { width, height, pixels };
}
