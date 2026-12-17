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
const AUTO_FIXTURE = path.join(HERE, "auto-fit-fixture.toml");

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
  assert.strictEqual(parsed.rows.length, 58, "expected 58 rows");
  assert.strictEqual(tuning.writeModelsToml(shipped, {}), shipped, "empty edit changed the file");
  const recipes = {};
  for (const row of parsed.rows) recipes[row.key] = row.recipe;
  assert.strictEqual(tuning.writeModelsToml(shipped, recipes), shipped, "same recipes changed the file");
  return "58 rows round-trip byte for byte";
});

test("editor clamps use the same per-slot limits as the mod", () => {
  const text = read(FIT_LIMITS);
  const limits = fit.parseSharedLimits(text);
  const slots = ["muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint", "bipod", "bayonet", "flashlight", "grenade_launcher"];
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
  return "14 slots clamp both ends, offsets, rotation and model cap";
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

test("auto-fit puts known real boxes flush for every slot kind", () => {
  const viewer = viewerData();
  const knownBox = {
    source: "real",
    min: [-0.08, -0.025, -0.02],
    max: [0.11, 0.03, 0.02],
  };
  const catalog = Object.assign({}, viewer.modelCatalog, { w_auto_test_box: knownBox });
  const data = { families: viewer.families, rules: viewer.rules, modelCatalog: catalog };
  const gun = viewer.families.rifle;
  const slots = ["muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint", "bipod", "bayonet", "flashlight", "grenade_launcher"];
  for (const slot of slots) {
    const part = {
      id: slot + ".auto",
      slot,
      recipes: [{ model: "w_auto_test_box", offset: [0, 0, 0], rotation: [0, 0, 0, 1], scale: 1, tint: [1, 1, 1, 1] }],
    };
    const result = tuning.autoFitPart(part, "rifle", data, fit, part.recipes);
    assert.ok(result.ok, slot + ": " + result.error);
    assert.strictEqual(result.boxes.kind, "real", slot + ": real box not reported");
    const model = result.evaluated.fit.models[0];
    const box = { min: model.worldMin, max: model.worldMax };
    const anchor = fit.fallbackAnchor(gun, slot);
    const tol = 1e-4;
    const centre = [0, 1, 2].map((axis) => (box.min[axis] + box.max[axis]) / 2);
    if (slot === "muzzle") {
      assert.ok(Math.abs(box.min[0] - anchor[0]) < tol, slot + ": rear face not flush at muzzle point");
      assert.ok(box.max[0] > anchor[0] + tol, slot + ": muzzle does not point forward");
      assert.ok(Math.abs(centre[1] - anchor[1]) < tol && Math.abs(centre[2] - anchor[2]) < tol, slot + ": not centred on bore");
    } else if (slot === "barrel") {
      assert.ok(Math.abs(box.min[0] - anchor[0]) < tol, slot + ": barrel not flush at mount point");
      assert.ok(box.max[0] > anchor[0] + tol, slot + ": barrel does not extend forward");
      assert.ok(Math.abs(centre[1] - anchor[1]) < tol && Math.abs(centre[2] - anchor[2]) < tol, slot + ": barrel not on bore line");
    } else if (slot === "stock") {
      assert.ok(Math.abs(box.max[0] - anchor[0]) < tol, slot + ": stock front face not flush at rear");
      assert.ok(box.min[0] < anchor[0] - tol, slot + ": stock does not extend rearward");
      assert.ok(Math.abs(centre[1] - anchor[1]) < tol && Math.abs(centre[2] - anchor[2]) < tol, slot + ": stock not centred");
    } else if (slot === "optic" || slot === "paint") {
      assert.ok(Math.abs(box.min[1] - anchor[1]) < tol, slot + ": bottom face not on top rail");
      assert.ok(box.max[1] > anchor[1] + tol, slot + ": does not sit above rail");
      assert.ok(Math.abs(centre[2] - anchor[2]) < tol, slot + ": not centred in width");
    } else if (slot === "bayonet") {
      assert.ok(Math.abs(box.min[0] - anchor[0]) < tol, slot + ": rear face not flush at slot point");
      assert.ok(box.max[0] > anchor[0] + tol, slot + ": blade does not extend forward");
      assert.ok(Math.abs(box.max[1] - anchor[1]) < tol, slot + ": top face not flush under gun");
      assert.ok(box.min[1] < anchor[1] - tol, slot + ": does not extend down from fit point");
      assert.ok(Math.abs(centre[2] - anchor[2]) < tol, slot + ": not centred in width");
    } else {
      assert.ok(Math.abs(box.max[1] - anchor[1]) < tol, slot + ": top face not flush under gun");
      assert.ok(box.min[1] < anchor[1] - tol, slot + ": does not extend down from fit point");
      assert.ok(Math.abs(centre[0] - anchor[0]) < tol && Math.abs(centre[2] - anchor[2]) < tol, slot + ": not centred at slot point");
    }
    if (slot !== "barrel") {
      assert.ok(tuning.overlapDepth(box, gun) <= tol, slot + ": part overlaps the gun box");
    }
    assert.ok(!result.warnings.some((line) => /overlap/i.test(line)), slot + ": overlap warning");
  }
  return "14 slot kinds touch the fit point with zero gap";
});

test("auto-fit lays a composite in a flush chain with no gaps or overlap", () => {
  const viewer = viewerData();
  const part = viewer.parts.find((entry) => entry.id === "charm.paracord");
  assert.ok(part && part.recipes.length > 1, "charm.paracord composite missing");
  const catalog = Object.assign({}, viewer.modelCatalog);
  part.recipes.forEach((spec, index) => {
    catalog[spec.model] = {
      source: "real",
      min: [-0.02, -0.01, -0.015 + index * 0.002],
      max: [0.03, 0.02, 0.015 + index * 0.002],
    };
  });
  const data = { families: viewer.families, rules: viewer.rules, modelCatalog: catalog };
  const result = tuning.autoFitPart(part, "rifle", data, fit, part.recipes);
  assert.ok(result.ok, result.error);
  const models = result.evaluated.fit.models;
  assert.strictEqual(models.length, part.recipes.length);
  const anchor = result.evaluated.fit.anchor;
  assert.ok(Math.abs(models[0].worldMax[1] - anchor[1]) < 1e-4, "chain does not hang from the fit point");
  for (let i = 1; i < models.length; i += 1) {
    assert.ok(Math.abs(models[i].worldMax[1] - models[i - 1].worldMin[1]) < 1e-4, "gap or overlap in chain at model " + (i + 1));
    const depth = tuning.overlapDepth(
      { min: models[i].worldMin, max: models[i].worldMax },
      { min: models[i - 1].worldMin, max: models[i - 1].worldMax }
    );
    assert.ok(depth <= 1e-4, "chain models overlap by " + depth);
  }
  assert.ok(!result.warnings.some((line) => /overlap/i.test(line)), "chain reported overlap");
  return part.recipes.length + " charms hang in a flush chain";
});

test("auto-fit stays inside shared clamps and is stable on a second run", () => {
  const viewer = viewerData();
  const recipes = {};
  viewer.parts.forEach((part) => { recipes[part.id] = tuning.copyRecipe(part.recipes); });
  let checked = 0;
  for (const family of Object.keys(viewer.families)) {
    for (const part of viewer.parts) {
      const limits = viewer.rules.slotScaleLimits[part.slot] || viewer.rules.slotScaleLimits.other;
      const first = tuning.autoFitPart(part, family, viewer, fit, recipes[part.id]);
      assert.ok(first.ok, part.id + " on " + family + ": " + first.error);
      first.recipe.forEach((spec) => {
        assert.strictEqual(spec.offset.length, 3);
        spec.offset.forEach((value) => {
          assert.ok(Number.isFinite(value) && Math.abs(value) <= tuning.MAX_OFFSET + 1e-9, part.id + ": offset outside clamp");
        });
        const norm = Math.hypot(spec.rotation[0], spec.rotation[1], spec.rotation[2], spec.rotation[3]);
        assert.ok(Number.isFinite(norm) && Math.abs(norm - 1) < 1e-6, part.id + ": rotation not normalised");
        assert.ok(spec.scale >= limits[0] - 1e-9 && spec.scale <= limits[1] + 1e-9, part.id + ": scale outside clamp " + spec.scale);
      });
      const second = tuning.autoFitPart(part, family, viewer, fit, first.recipe);
      assert.ok(second.ok, part.id + " second run failed");
      assert.deepStrictEqual(second.recipe, first.recipe, part.id + " on " + family + ": auto-fit drifted on second run");
      checked += 1;
    }
  }
  return checked + " part/family fits stay inside clamps and repeat exactly";
});

test("auto-fit keeps hand edits when only one part is changed", () => {
  const viewer = viewerData();
  const recipes = {};
  viewer.parts.forEach((part) => { recipes[part.id] = tuning.copyRecipe(part.recipes); });
  const hand = {
    model: recipes["barrel.long"][0].model,
    offset: [0.123, -0.045, 0.067],
    rotation: [0, 0.258819, 0, 0.9659258],
    scale: 1.5,
    tint: [0.2, 0.3, 0.4, 1],
  };
  recipes["barrel.long"][0] = hand;
  const before = JSON.stringify(recipes);
  const target = viewer.parts.find((part) => part.id === "muzzle.suppressor");
  const result = tuning.autoFitPart(target, "rifle", viewer, fit, recipes[target.id]);
  assert.ok(result.ok, result.error);
  const next = tuning.withAutoFitRecipe(recipes, target.id, result.recipe);
  assert.deepStrictEqual(next["barrel.long"][0], hand, "hand edit was changed by single-part auto-fit");
  assert.deepStrictEqual(recipes["barrel.long"][0], hand, "input recipe set was mutated");
  assert.strictEqual(JSON.stringify(recipes), before, "auto-fit mutated the recipe set");
  assert.notDeepStrictEqual(next[target.id], recipes[target.id], "target part did not change");
  return "hand edit on barrel.long kept while muzzle.suppressor changed";
});

test("auto-fit all parts exports the whole tuned file and parses back", () => {
  const viewer = viewerData();
  const parsed = tuning.parseModelsToml(shipped);
  const recipes = {};
  parsed.rows.forEach((row) => { recipes[row.key] = tuning.copyRecipe(row.recipe); });
  const batch = tuning.autoFitAll(viewer.parts, "rifle", recipes, viewer, fit);
  assert.strictEqual(batch.rows.length, 58, "expected 58 table rows");
  assert.strictEqual(batch.counts.total, 58, "expected 58 parts counted");
  assert.strictEqual(batch.counts.real + batch.counts.proxy + batch.counts.mixed, 58);
  for (const row of batch.rows) {
    assert.ok(row.slot, row.id + ": no slot in table");
    assert.ok(["real", "proxy", "mixed"].includes(row.boxKind), row.id + ": bad box kind");
    assert.ok(Array.isArray(row.clampHits), row.id + ": no clamp column");
    assert.ok(Array.isArray(row.warnings), row.id + ": no warning column");
    assert.ok(row.ok, row.id + ": " + row.error);
    if (row.boxKind !== "real") {
      assert.ok(/proxy/i.test(row.boxesLabel), row.id + ": proxy box not named plainly in table");
      assert.ok(row.warnings.some((line) => /guess until the dump covers/i.test(line)), row.id + ": proxy guess warning missing");
    }
  }
  const exported = tuning.writeModelsToml(shipped, batch.recipes);
  const again = tuning.parseModelsToml(exported);
  assert.strictEqual(again.rows.length, 58, "export lost rows");
  for (const row of again.rows) {
    assert.ok(row.recipe.length >= 1 && row.recipe.length <= tuning.MAX_RECIPE_MODELS, row.key + ": bad model count");
    const slot = row.key.split(".")[0];
    const limits = viewer.rules.slotScaleLimits[slot] || viewer.rules.slotScaleLimits.other;
    row.recipe.forEach((spec) => {
      assert.ok(Number.isFinite(spec.scale) && spec.scale >= limits[0] && spec.scale <= limits[1], row.key + ": exported scale out of clamp");
      spec.offset.forEach((value) => assert.ok(Math.abs(value) <= tuning.MAX_OFFSET, row.key + ": exported offset out of clamp"));
    });
  }
  if (process.argv.includes("--write-auto-fixture")) {
    fs.writeFileSync(AUTO_FIXTURE, exported);
  }
  assert.ok(fs.existsSync(AUTO_FIXTURE), "missing auto-fit-fixture.toml; run node tools/parts-viewer/test-tuning.js --write-auto-fixture");
  assert.strictEqual(exported, read(AUTO_FIXTURE), "auto-fit fixture drift; run node tools/parts-viewer/test-tuning.js --write-auto-fixture");
  return "58 rows export, parse back inside clamps, and equal auto-fit-fixture.toml";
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
