/* Tests for the offline fitting editor helpers. Run by check.js or directly:
 *   node tools/parts-viewer/test-tuning.js
 */
"use strict";

const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");
const fit = require("./fit.js");
const tuning = require("./tuning.js");

const HERE = __dirname;
const ROOT = path.resolve(HERE, "..", "..");
const CONFIG = path.join(ROOT, "config-attachment-models.toml");
const FIT_LIMITS = path.join(ROOT, "native", "bolt-on-mod", "src", "fit_limits.rs");
const HTML = path.join(HERE, "out", "index.html");
const FIXTURE = path.join(HERE, "export-fixture.toml");

const read = (file) => fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n");
const shipped = read(CONFIG);

function viewerData() {
  const html = read(HTML);
  const match = html.match(/<script type="application\/json" id="viewer-data">([\s\S]*?)<\/script>/);
  assert.ok(match, "viewer data missing; run node tools/parts-viewer/build.js");
  return JSON.parse(match[1]);
}

const tests = [];
function test(name, run) {
  tests.push({ name, run });
}

test("fit editor reader and writer round-trip the shipped file without changes", () => {
  const parsed = tuning.parseModelsToml(shipped);
  assert.strictEqual(parsed.rows.length, 53, "expected 53 rows");
  assert.strictEqual(tuning.writeModelsToml(shipped, {}), shipped, "empty edit changed the file");
  const recipes = {};
  for (const row of parsed.rows) recipes[row.key] = row.recipe;
  assert.strictEqual(tuning.writeModelsToml(shipped, recipes), shipped, "same recipes changed the file");
  return "53 rows round-trip byte for byte";
});

test("editor clamps use the same per-slot limits as the mod", () => {
  const text = read(FIT_LIMITS);
  const limits = fit.parseSharedLimits(text);
  const slots = ["muzzle", "barrel", "optic", "underbarrel", "magazine", "stock", "ammo", "charm", "paint"];
  for (const slot of slots) {
    assert.deepStrictEqual(fit.slotScaleLimits(slot), limits[slot], slot + ": fit.js differs from fit_limits.rs");
    const high = tuning.clampRecipe(slot, [{ model: "m", offset: [9, -9, 0], rotation: [0, 0, 0, 0], scale: 99, tint: [2, -1, 1, 1] }], limits)[0];
    assert.strictEqual(high.scale, limits[slot][1], slot + ": scale did not clamp to the high limit");
    assert.strictEqual(high.offset[0], 0.5, slot + ": offset did not clamp");
    assert.strictEqual(high.offset[1], -0.5, slot + ": offset did not clamp");
    assert.deepStrictEqual(high.rotation, [0, 0, 0, 1], slot + ": zero rotation did not become identity");
    const low = tuning.clampRecipe(slot, [{ model: "m", offset: [0, 0, 0], rotation: [0, 0, 0, 1], scale: 0.01, tint: [1, 1, 1, 1] }], limits)[0];
    assert.strictEqual(low.scale, limits[slot][0], slot + ": scale did not clamp to the low limit");
  }
  const long = tuning.clampRecipe("muzzle", new Array(9).fill({ model: "m" }), limits);
  assert.strictEqual(long.length, tuning.MAX_RECIPE_MODELS, "recipe was not capped at the model limit");
  return "9 slots clamp both ends, offsets, rotation and model cap";
});

test("overlap and distance warnings fire on known bad values", () => {
  const viewer = viewerData();
  const part = viewer.parts.find((entry) => entry.id === "barrel.long");
  assert.ok(part, "barrel.long missing");
  const recipe = part.recipes.map((spec) => ({
    model: spec.model,
    offset: spec.offset.slice(),
    rotation: spec.rotation.slice(),
    scale: spec.scale,
    tint: spec.tint.slice(),
  }));
  recipe[1].model = recipe[0].model;
  recipe[1].offset = recipe[0].offset.slice();
  recipe[1].rotation = recipe[0].rotation.slice();
  recipe[1].scale = recipe[0].scale;
  const overlap = tuning.evaluatePart(part, "rifle", recipe, viewer, fit);
  assert.ok(overlap.ok, "overlap fixture did not fit");
  assert.ok(overlap.warnings.some((line) => /overlap/.test(line)), "overlap warning missing: " + overlap.warnings.join(" | "));
  const far = tuning.warningsForFit(
    { clamped: false, models: [{ min: [2, 2, 2], max: [2.1, 2.1, 2.1] }] },
    "rifle",
    viewer
  );
  assert.ok(far.some((line) => /floats/.test(line)), "floating warning missing: " + far.join(" | "));
  return "duplicate model warns overlap, far box warns float";
});

test("exported file parses back with changed values and matches the loader fixture", () => {
  const parsed = tuning.parseModelsToml(shipped);
  const recipes = {};
  for (const row of parsed.rows) recipes[row.key] = row.recipe;
  recipes["barrel.long"][0].offset = [0.11, 0.001, 0.0];
  recipes["barrel.long"][0].scale = 1.2;
  const exported = tuning.writeModelsToml(shipped, recipes);
  const again = tuning.parseModelsToml(exported);
  const changed = again.rows.find((row) => row.key === "barrel.long");
  assert.ok(changed, "barrel.long missing after export");
  assert.deepStrictEqual(changed.recipe[0].offset, [0.11, 0.001, 0]);
  assert.strictEqual(changed.recipe[0].scale, 1.2);
  assert.ok(fs.existsSync(FIXTURE), "missing export-fixture.toml");
  assert.strictEqual(exported, read(FIXTURE), "export fixture drift; regenerate it with tuning.writeModelsToml");
  return "changed recipe round-trips and equals export-fixture.toml";
});

test("config.toml update adds the tuned part only when needed", () => {
  const config = read(path.join(ROOT, "config.toml"));
  const same = tuning.updateConfigItems(config, "barrel.long");
  assert.strictEqual(same.changed, false, "existing part marked changed");
  const added = tuning.updateConfigItems(config, "charm.paracord");
  assert.ok(added.changed, "missing charm was not added");
  assert.ok(added.text.includes('charm = "charm.paracord"'), "charm line missing");
  return "existing slot unchanged, missing slot added";
});

function install(step) {
  for (const entry of tests) step(entry.name, entry.run);
}

if (require.main === module) {
  let bad = 0;
  for (const entry of tests) {
    try {
      const detail = entry.run();
      console.log("tuning: ok   " + entry.name + (detail ? " (" + detail + ")" : ""));
    } catch (error) {
      bad += 1;
      console.log("tuning: FAIL " + entry.name + " (" + error.message.split("\n")[0] + ")");
    }
  }
  if (bad) process.exit(1);
}

module.exports = { install, tests };
