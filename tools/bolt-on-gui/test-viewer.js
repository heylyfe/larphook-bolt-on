/* Parse check for viewer.js, on the real models the mod ships.
 *
 *   node test-viewer.js
 *
 * The browser draws these same files. This test reads every .glb in
 * assets/models, then the three rifles in assets/models/guns, through the same
 * parser and checks the geometry and the mount tables it gets back.
 */

"use strict";

const assert = require("assert");
const path = require("path");
const fs = require("fs");

const { parseGlb } = require("./viewer.js");

const root = path.resolve(__dirname, "..", "..");
const modelsDir = path.join(root, "tools", "bolt-on-models", "preview");
const gunsDir = path.join(root, "assets", "models", "guns");
const files = fs
  .readdirSync(modelsDir)
  .filter((name) => name.endsWith(".glb"))
  .sort();

const modelIndex = JSON.parse(
  fs.readFileSync(path.join(root, "assets", "models", "index.json"), "utf8")
);
assert.ok(
  files.length === modelIndex.models.length,
  `expected ${modelIndex.models.length} models, found ${files.length}`
);
assert.ok(files.length >= 50, `the mod should ship a full set of parts, found ${files.length}`);

function checkVertexData(mesh, id) {
  const vertices = mesh.positions.length / 3;
  assert.strictEqual(mesh.normals.length, mesh.positions.length, `${id}: normal count`);
  assert.strictEqual(mesh.colors.length, mesh.positions.length, `${id}: colour count`);
  for (let i = 0; i < vertices; i++) {
    const nx = mesh.normals[i * 3];
    const ny = mesh.normals[i * 3 + 1];
    const nz = mesh.normals[i * 3 + 2];
    assert.ok(
      Math.abs(Math.hypot(nx, ny, nz) - 1) < 0.01,
      `${id}: vertex ${i} normal is not unit length`
    );
    for (let channel = 0; channel < 3; channel++) {
      const value = mesh.colors[i * 3 + channel];
      assert.ok(value >= 0 && value <= 1, `${id}: vertex ${i} colour out of range`);
    }
  }
  for (const index of mesh.indices) {
    assert.ok(index < vertices, `${id}: index ${index} is outside the vertex list`);
  }
}

let triangles = 0;
let primitives = 0;
for (const name of files) {
  const bytes = new Uint8Array(fs.readFileSync(path.join(modelsDir, name)));
  const mesh = parseGlb(bytes);
  const id = name.replace(/\.glb$/, "");

  assert.strictEqual(bytes[0], 0x67, `${id}: GLB magic byte`);
  assert.strictEqual(
    new DataView(bytes.buffer).getUint32(4, true),
    2,
    `${id}: GLB version 2`
  );
  assert.ok(mesh.triangles > 0, `${id}: no triangles`);
  assert.strictEqual(mesh.triangles, mesh.indices.length / 3, `${id}: index count`);
  assert.ok(mesh.primitives > 0, `${id}: no primitives`);

  for (let axis = 0; axis < 3; axis++) {
    assert.ok(Number.isFinite(mesh.min[axis]), `${id}: min ${axis} not finite`);
    assert.ok(Number.isFinite(mesh.max[axis]), `${id}: max ${axis} not finite`);
    assert.ok(mesh.max[axis] > mesh.min[axis], `${id}: model is flat on axis ${axis}`);
  }

  checkVertexData(mesh, id);

  const longest = Math.max(
    mesh.max[0] - mesh.min[0],
    mesh.max[1] - mesh.min[1],
    mesh.max[2] - mesh.min[2]
  );
  assert.ok(longest > 0.005 && longest < 1.2, `${id}: ${longest.toFixed(3)} units is not gun scale`);

  triangles += mesh.triangles;
  primitives += mesh.primitives;
}

// ---- The three rifles and their mount tables.

const slots = [
  "muzzle",
  "barrel",
  "optic",
  "underbarrel",
  "laser",
  "magazine",
  "stock",
  "ammo",
  "charm",
  "paint",
  "bipod",
  "bayonet",
  "flashlight",
  "grenade_launcher",
];
const index = JSON.parse(fs.readFileSync(path.join(gunsDir, "index.json"), "utf8"));

assert.deepStrictEqual(
  index.rifles.map((rifle) => rifle.id),
  ["carbine", "rifle", "marksman"],
  "the index lists carbine, rifle and marksman in that order"
);
assert.deepStrictEqual(index.slots, slots, "the index lists the fourteen slots");

let rifleBytes = fs.statSync(path.join(gunsDir, "index.json")).size;
let rifleTriangles = 0;

for (const entry of index.rifles) {
  const file = path.join(gunsDir, entry.file);
  assert.ok(fs.existsSync(file), `${entry.id}: ${entry.file} is missing`);
  const bytes = new Uint8Array(fs.readFileSync(file));
  rifleBytes += bytes.length;
  const mesh = parseGlb(bytes);

  // A rifle must have enough pieces to read as a rifle, and not so many that
  // the screen stalls on a laptop.
  assert.ok(
    mesh.parts >= 15 && mesh.parts <= 80,
    `${entry.id}: ${mesh.parts} parts is outside the 15..80 band`
  );
  assert.ok(
    mesh.triangles >= 1200 && mesh.triangles <= 30000,
    `${entry.id}: ${mesh.triangles} triangles is outside the 1200..30000 band`
  );
  assert.strictEqual(mesh.triangles, mesh.indices.length / 3, `${entry.id}: index count`);
  assert.strictEqual(
    entry.triangles,
    mesh.triangles,
    `${entry.id}: the index triangle count is stale; run build_guns.py`
  );
  assert.strictEqual(
    entry.parts,
    mesh.parts,
    `${entry.id}: the index part count is stale; run build_guns.py`
  );
  checkVertexData(mesh, entry.id);

  // body, barrel, stock and magazine: the screen hides the last three when a
  // part takes that slot.
  for (const group of ["body", "barrel", "stock", "magazine"]) {
    assert.ok(
      Array.isArray(mesh.groups[group]) && mesh.groups[group].length > 0,
      `${entry.id}: no ${group} group`
    );
  }
  assert.deepStrictEqual(
    Object.keys(entry.hides).sort(),
    ["barrel", "magazine", "stock"],
    `${entry.id}: hides table`
  );

  const length = mesh.max[0] - mesh.min[0];
  const height = mesh.max[1] - mesh.min[1];
  const width = mesh.max[2] - mesh.min[2];
  assert.ok(length > 0.9 && length < 1.8, `${entry.id}: ${length.toFixed(2)} m long`);
  assert.ok(height > 0.18 && height < 0.45, `${entry.id}: ${height.toFixed(2)} m tall`);
  assert.ok(width > 0.02 && width < 0.12, `${entry.id}: ${width.toFixed(2)} m wide`);

  // Fourteen slots, every one with a numbered offset and rotation on the gun.
  assert.deepStrictEqual(
    Object.keys(entry.mounts).sort(),
    slots.slice().sort(),
    `${entry.id}: mount slots`
  );
  const seen = new Set();
  for (const slot of slots) {
    const mount = entry.mounts[slot];
    assert.strictEqual(mount.offset.length, 3, `${entry.id}/${slot}: offset length`);
    assert.strictEqual(mount.rotation.length, 3, `${entry.id}/${slot}: rotation length`);
    for (const axis of [0, 1, 2]) {
      assert.ok(
        Number.isFinite(mount.offset[axis]),
        `${entry.id}/${slot}: offset ${axis} is not a number`
      );
      assert.ok(
        Number.isFinite(mount.rotation[axis]),
        `${entry.id}/${slot}: rotation ${axis} is not a number`
      );
      assert.ok(
        mount.offset[axis] >= mesh.min[axis] - 0.03 &&
          mount.offset[axis] <= mesh.max[axis] + 0.03,
        `${entry.id}/${slot}: offset ${axis} is off the gun`
      );
    }
    const key = mount.offset.join(",");
    assert.ok(!seen.has(key), `${entry.id}: two mounts share the point ${key}`);
    seen.add(key);
  }

  // The mounts sit where the rifle says they do.
  // The muzzle mount sits just behind the tip, so a device threads onto the
  // barrel instead of floating in front of it.
  assert.ok(
    mesh.max[0] - entry.mounts.muzzle.offset[0] > 0.008 &&
      mesh.max[0] - entry.mounts.muzzle.offset[0] < 0.04,
    `${entry.id}: the muzzle mount is not at the barrel tip`
  );
  assert.ok(entry.mounts.optic.offset[1] > 0.02, `${entry.id}: the optic is not on top`);
  assert.ok(
    entry.mounts.underbarrel.offset[1] < -0.02,
    `${entry.id}: the underbarrel mount is not underneath`
  );
  assert.ok(
    entry.mounts.magazine.offset[1] < -0.04,
    `${entry.id}: the magazine mount is not under the receiver`
  );
  assert.ok(
    entry.mounts.magazine.offset[0] < entry.mounts.muzzle.offset[0],
    `${entry.id}: the magazine is forward of the muzzle`
  );
  assert.ok(
    entry.mounts.charm.offset[1] < -0.06,
    `${entry.id}: the charm does not hang below the receiver`
  );
  for (const slot of ["bipod", "flashlight", "grenade_launcher"]) {
    assert.ok(
      entry.mounts[slot].offset[1] < -0.02,
      `${entry.id}: the ${slot} mount is not underneath`
    );
  }
  assert.ok(
    entry.mounts.bayonet.offset[0] > entry.mounts.underbarrel.offset[0] &&
      entry.mounts.bayonet.offset[0] < entry.mounts.muzzle.offset[0] + 0.03 &&
      entry.mounts.bayonet.offset[1] < 0,
    `${entry.id}: the bayonet mount is not under the front of the barrel`
  );

  rifleTriangles += mesh.triangles;
}

assert.ok(
  rifleBytes <= 400 * 1024,
  `the rifles are ${Math.round(rifleBytes / 1024)} KB, over the 400 KB budget`
);

console.log(
  `viewer parses ${files.length} models, ${primitives} primitives, ${triangles} triangles`
);
console.log(
  `viewer parses ${index.rifles.length} rifles, ${rifleTriangles} triangles, ` +
    `${Math.round(rifleBytes / 1024)} KB of rifle files`
);
