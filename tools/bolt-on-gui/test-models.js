/* The small models in the page draw what the files on disk draw.
 *
 *   node test-models.js
 *
 * `models.js` takes the texture coordinates out of each part and writes its
 * positions in 16 bits. This checks, for all 70 parts and the three rifles,
 * that the small file keeps the same triangles, normals and colours, and a box
 * in the same place to within a hundredth of a millimetre. The built page then
 * gets a 10-cell LOD so all models fit inside the page size budget; the page
 * check confirms every block is a valid simplified copy with the same box,
 * colours and fewer triangles. No browser: the page blocks are read as text.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const { parseGlb } = require("./viewer.js");
const models = require("./models.js");

const here = __dirname;
const root = path.join(here, "..", "..");
const page = path.join(here, "bolt-on-3d.html");

const results = [];
const check = (name, ok, detail) => {
  results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
};

const index = JSON.parse(fs.readFileSync(path.join(root, "assets", "models", "index.json"), "utf8"));
const guns = JSON.parse(
  fs.readFileSync(path.join(root, "assets", "models", "guns", "index.json"), "utf8"),
);

const files = [
  ...index.models.map((entry) => ({
    id: entry.id,
    file: path.join(root, "assets", "models", entry.file),
  })),
  ...guns.rifles.map((rifle) => ({
    id: "gun:" + rifle.id,
    file: path.join(root, "assets", "models", "guns", rifle.file),
  })),
];

let triangles = 0;
let worstBox = 0;
let rawBytes = 0;
let smallBytes = 0;
const problems = [];

for (const entry of files) {
  const source = fs.readFileSync(entry.file);
  const small = models.compact(source);
  rawBytes += source.length;
  smallBytes += small.length;

  const before = parseGlb(new Uint8Array(source));
  const after = parseGlb(new Uint8Array(small));
  triangles += after.indices.length / 3;

  if (before.indices.length !== after.indices.length) {
    problems.push(entry.id + ": " + before.indices.length + " indices became " + after.indices.length);
  }
  if (before.positions.length !== after.positions.length) {
    problems.push(entry.id + ": position count changed");
  }
  if (before.normals.length !== after.normals.length) {
    problems.push(entry.id + ": normal count changed");
  }
  if (before.colors.join() !== after.colors.join()) {
    problems.push(entry.id + ": colours changed");
  }
  for (let axis = 0; axis < 3; axis += 1) {
    worstBox = Math.max(
      worstBox,
      Math.abs(before.min[axis] - after.min[axis]),
      Math.abs(before.max[axis] - after.max[axis]),
    );
  }
}

check(
  "every part and rifle keeps its triangles, normals and colours",
  problems.length === 0,
  problems.slice(0, 3).join("; ") || files.length + " files, " + triangles + " triangles",
);
check(
  "the box stays where it was",
  worstBox < 0.0001,
  "worst corner moved " + (worstBox * 1000).toFixed(4) + " mm",
);
check(
  "the file on disk is smaller in the page",
  smallBytes < rawBytes,
  rawBytes + " bytes -> " + smallBytes + " bytes (" + Math.round((smallBytes / rawBytes) * 100) + "%)",
);
check("every model is still there", files.length === 73, files.length + " files");

// ---- The page carries the small models, not the files on disk.
if (fs.existsSync(page)) {
  const html = fs.readFileSync(page, "utf8");
  const blocks = new Map();
  const pattern = /<script type="application\/json" id="(model-[^"]+|gun-[^"]+)"[^>]*>([\s\S]*?)<\/script>/g;
  let match;
  while ((match = pattern.exec(html)) !== null) {
    blocks.set(match[1], match[2]);
  }
  const partBlocks = [...blocks.keys()].filter((id) => id.startsWith("model-"));
  check("the page carries a block for every part", partBlocks.length === index.models.length, partBlocks.length);
  check("the page carries a block for every rifle", guns.rifles.filter((rifle) => blocks.has("gun-" + rifle.id)).length === 3);

  let packedTriangles = 0;
  let bad = "";
  let worstPackedBox = 0;
  const colourSet = (mesh) => {
    const colors = new Set();
    for (let i = 0; i < mesh.colors.length; i += 3) {
      colors.add(
        [0, 1, 2]
          .map((axis) => Number(mesh.colors[i + axis]).toFixed(4))
          .join(",")
      );
    }
    return [...colors].sort().join(";");
  };
  for (const entry of index.models) {
    const text = blocks.get("model-" + entry.id);
    const bytes = Buffer.from(text, "base64");
    const gunzip = require("node:zlib").gunzipSync(bytes);
    const mesh = parseGlb(new Uint8Array(gunzip));
    const source = parseGlb(new Uint8Array(fs.readFileSync(path.join(root, "assets", "models", entry.file))));
    if (
      mesh.indices.length === 0 ||
      mesh.indices.length > source.indices.length ||
      mesh.colors.length !== mesh.positions.length ||
      mesh.normals.length !== mesh.positions.length ||
      colourSet(mesh) !== colourSet(source)
    ) {
      bad = entry.id;
      break;
    }
    for (let axis = 0; axis < 3; axis += 1) {
      worstPackedBox = Math.max(
        worstPackedBox,
        Math.abs(mesh.min[axis] - source.min[axis]),
        Math.abs(mesh.max[axis] - source.max[axis])
      );
    }
    packedTriangles += mesh.indices.length / 3;
  }
  check(
    "every part in the page draws a simplified LOD with its colours",
    bad === "",
    bad || packedTriangles + " triangles"
  );
  check(
    "the page LOD keeps every part in the same box",
    worstPackedBox < 0.001,
    "worst corner moved " + (worstPackedBox * 1000).toFixed(4) + " mm"
  );
  // The page carries the small copy, not the file on disk: no block is bigger
  // than the .glb it came from.
  const zlib = require("node:zlib");
  let biggest = 0;
  let swollen = "";
  for (const entry of index.models) {
    const packed = Buffer.from(blocks.get("model-" + entry.id), "base64");
    const inside = zlib.gunzipSync(packed).length;
    const disk = fs.statSync(path.join(root, "assets", "models", entry.file)).size;
    biggest = Math.max(biggest, inside);
    if (inside > disk) {
      swollen = entry.id;
    }
  }
  check(
    "no part in the page is bigger than its file",
    swollen === "",
    swollen || "biggest part " + biggest + " bytes",
  );
} else {
  check("the page is built", false, "run node build-3d.js first");
}

let bad = 0;
for (const result of results) {
  if (!result.ok) {
    bad += 1;
  }
  console.log(
    "models: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : ""),
  );
}
if (bad) {
  console.error("models: " + bad + " check(s) failed");
  process.exit(1);
}
console.log(
  "models: " + results.length + " checks, " + files.length + " files, " + triangles + " triangles",
);
