/* Parse check for viewer.js, on the real models the mod ships.
 *
 *   node test-viewer.js
 *
 * The browser draws these same files. This test reads every .glb in
 * assets/models through the same parser and checks the geometry it gets back.
 */

"use strict";

const assert = require("assert");
const path = require("path");
const fs = require("fs");

const { parseGlb } = require("./viewer.js");

const modelsDir = path.resolve(__dirname, "..", "..", "assets", "models");
const files = fs
  .readdirSync(modelsDir)
  .filter((name) => name.endsWith(".glb"))
  .sort();

assert.ok(files.length === 47, `expected 47 models, found ${files.length}`);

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

  const longest = Math.max(
    mesh.max[0] - mesh.min[0],
    mesh.max[1] - mesh.min[1],
    mesh.max[2] - mesh.min[2]
  );
  assert.ok(longest > 0.005 && longest < 1.2, `${id}: ${longest.toFixed(3)} units is not gun scale`);

  triangles += mesh.triangles;
  primitives += mesh.primitives;
}

// The mount table must cover the shipped slots and stay on the gun.
const { anchors } = require("./viewer.js");
const slots = ["muzzle", "barrel", "optic", "underbarrel", "magazine", "stock", "ammo", "charm", "paint"];
assert.deepStrictEqual(Object.keys(anchors).sort(), slots.slice().sort(), "anchor slots");
for (const slot of slots) {
  const anchor = anchors[slot];
  for (const axis of ["x", "y", "z"]) {
    assert.ok(Number.isFinite(anchor[axis]), `${slot}: ${axis} is not a number`);
  }
  assert.ok(anchor.x >= -0.8 && anchor.x <= 0.8, `${slot}: x is off the gun`);
  assert.ok(anchor.y >= -0.3 && anchor.y <= 0.3, `${slot}: y is off the gun`);
}

console.log(
  `viewer parses ${files.length} models, ${primitives} primitives, ${triangles} triangles`
);
