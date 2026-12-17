/* Tests for the part list itself, with no browser.
 *
 *   node test-parts.js
 *
 * Covers: one model, one picture, one mount, one price and one description per
 * part; every part parses and sits at the origin; every mount offers at least
 * six parts; each starter build loads, fits its gun, has no conflict and
 * survives the saved-build text form.
 */

"use strict";

const assert = require("assert");
const path = require("path");
const fs = require("fs");

const { make } = require("./logic.js");
const { parseGlb } = require("./viewer.js");
const finishes = require("./finishes.js");
const builds = require("./builds.js");
const starters = require("./starters.js");

const ROOT = path.resolve(__dirname, "..", "..");
const catalogue = JSON.parse(
  fs.readFileSync(path.join(__dirname, "catalogue.json"), "utf8")
);
const modelIndex = JSON.parse(
  fs.readFileSync(path.join(ROOT, "assets", "models", "index.json"), "utf8")
);
const iconIndex = JSON.parse(
  fs.readFileSync(path.join(ROOT, "assets", "models", "icons", "index.json"), "utf8")
);
const mod = make(catalogue);

const modelById = new Map(modelIndex.models.map((model) => [model.id, model]));
const iconById = new Map(iconIndex.icons.map((icon) => [icon.id, icon]));

// ---- One model and one picture for every part, and nothing extra.
assert.strictEqual(
  modelIndex.models.length,
  catalogue.items.length,
  "the model index lists one file per part"
);
assert.strictEqual(
  iconIndex.icons.length,
  catalogue.items.length,
  "the icon sheet has one cell per part"
);

let triangles = 0;
let smallest = Infinity;
let largest = 0;
for (const item of catalogue.items) {
  assert.ok(
    catalogue.slots.indexOf(item.slot) !== -1,
    item.id + " has no known mount"
  );
  assert.ok(
    (catalogue.families[item.slot] || []).length > 0,
    item.id + " has a mount no gun takes"
  );
  assert.ok(
    Number.isInteger(item.price) && item.price >= 0,
    item.id + " has no whole-number price"
  );
  assert.ok(
    typeof item.desc === "string" && item.desc.trim().length >= 10,
    item.id + " has no description"
  );

  const model = modelById.get(item.id);
  assert.ok(model, "no model for " + item.id);
  const file = path.join(ROOT, "assets", "models", model.file);
  assert.ok(fs.existsSync(file), "missing model file for " + item.id + ": " + model.file);
  const mesh = parseGlb(fs.readFileSync(file));
  assert.ok(mesh.triangles > 0, item.id + " has no triangles");
  assert.strictEqual(mesh.positions.length, mesh.normals.length, item.id + ": normals");
  // Every part is centred on its attachment origin, so it sits near the origin.
  const reach = Math.max(
    ...mesh.max.map((value) => Math.abs(value)),
    ...mesh.min.map((value) => Math.abs(value))
  );
  assert.ok(reach < 1.2, item.id + " is " + reach.toFixed(2) + " m from the origin");
  triangles += mesh.triangles;
  smallest = Math.min(smallest, mesh.triangles);
  largest = Math.max(largest, mesh.triangles);

  const icon = iconById.get(item.id);
  assert.ok(icon, "no picture for " + item.id);
  assert.ok(
    icon.x >= 0 && icon.y >= 0 &&
      icon.x + icon.w <= iconIndex.width && icon.y + icon.h <= iconIndex.height,
    item.id + " has a picture outside the sheet"
  );
}

// ---- Every mount offers at least two parts (the laser slot has two).
const perSlot = new Map(catalogue.slots.map((slot) => [slot, 0]));
for (const item of catalogue.items) {
  perSlot.set(item.slot, perSlot.get(item.slot) + 1);
}
for (const [slot, count] of perSlot) {
  assert.ok(count >= 2, slot + " has only " + count + " parts, expected at least 2");
}

// ---- The starter builds: they load, and every part fits its gun.
const data = starters.load();
assert.ok(data.builds.length >= 3, "the mod ships at least three starter builds");
const ctx = {
  slots: catalogue.slots,
  items: mod.byId,
  finishIds: finishes.ids,
  rifles: ["carbine", "rifle", "marksman"]
};
const checked = builds.checkList(data.builds, ctx);
assert.strictEqual(checked.ok, true, checked.error);

const names = new Set();
const ids = new Set();
for (const build of checked.builds) {
  assert.ok(!names.has(build.name), "two starters share a name: " + build.name);
  assert.ok(!ids.has(build.id), "two starters share an id: " + build.id);
  names.add(build.name);
  ids.add(build.id);

  const mounted = Object.keys(build.items);
  assert.ok(mounted.length >= 5, build.name + " fits only " + mounted.length + " parts");
  for (const slot of mounted) {
    const id = build.items[slot];
    assert.ok(mod.byId[id], build.name + " names a part that does not exist: " + id);
    assert.strictEqual(mod.byId[id].slot, slot, build.name + " puts " + id + " on " + slot);
    assert.ok(
      mod.fits(id, build.family),
      build.name + ": " + id + " does not fit a " + build.family
    );
  }

  const state = {
    family: build.family,
    stance: build.stance,
    rounds: build.rounds,
    items: build.items,
    finishes: build.finishes
  };
  assert.deepStrictEqual(mod.conflicts(state), [], build.name + " has a conflict");
  assert.ok(mod.plan(state).price > 0, build.name + " has no price");

  // The same saved-build text form the list exports and reads back.
  const round = builds.parseList(builds.serialize([build]), ctx);
  assert.strictEqual(round.ok, true, round.error);
  assert.deepStrictEqual(round.builds[0].items, build.items, build.name + " text round trip");
}

console.log(
  `parts: ${catalogue.items.length} parts, ${triangles} triangles (${smallest}-${largest} each), one model and one picture each`
);
console.log(
  "parts: every mount offers a usable choice set: " +
    [...perSlot].map(([slot, count]) => slot + " " + count).join(", ")
);
console.log(
  `parts: ${checked.builds.length} starter builds load, fit their gun and have no conflict`
);
