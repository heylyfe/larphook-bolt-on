/* Tests for the model box import, real/proxy fit choice and viewer coverage.
 *
 *   node tools/parts-viewer/test-model-boxes.js
 *
 * No game, no browser and no extra dependency.
 */

"use strict";

const assert = require("node:assert");
const path = require("node:path");

const fit = require("./fit.js");
const build = require("./build.js");
const importer = require("../import-model-boxes.js");

const results = [];
function check(name, run) {
  try {
    const detail = run();
    results.push({ name, ok: true, detail: detail === undefined ? "" : String(detail) });
  } catch (error) {
    results.push({ name, ok: false, detail: error.message.split("\n")[0] });
  }
}

check("import maps found rows to real boxes and keeps every other row", () => {
  const catalog = {
    schema_version: 1,
    models: {
      "w_test_a": { source: "proxy", group: "MuzzleDevice", dims: [0.1, 0.1, 0.1] },
      "w_test_b": { source: "proxy", group: "Optic", dims: [0.2, 0.2, 0.2] },
      "w_test_c": { source: "real", group: "Magazine", min: [-0.1, -0.1, -0.1], max: [0.1, 0.1, 0.1] },
      "w_test_d": { source: "proxy", group: "Stock", dims: [0.3, 0.3, 0.3] },
    },
  };
  const dump = {
    schema_version: 1,
    rows: [
      { name: "w_test_a", found: true, min: [-0.2, -0.03, -0.04], max: [0.3, 0.05, 0.02], model_index: 11, handle: "0x1000", timestamp: "2026-12-16T00:00:00Z" },
      { name: "w_test_b", found: false, min: null, max: null },
      { name: "w_test_c", found: true, min: [0.2, 0.2, 0.2], max: [0.1, 0.1, 0.1] },
      { name: "w_test_extra", found: true, min: [-1, -1, -1], max: [1, 1, 1] },
    ],
  };
  const { catalog: updated, summary } = importer.importBoxes(dump, catalog);
  assert.strictEqual(updated.models["w_test_a"].source, "real");
  assert.deepStrictEqual(updated.models["w_test_a"].min, [-0.2, -0.03, -0.04]);
  assert.deepStrictEqual(updated.models["w_test_a"].max, [0.3, 0.05, 0.02]);
  assert.strictEqual(updated.models["w_test_a"].model_index, 11);
  assert.strictEqual(updated.models["w_test_a"].handle, "0x1000");
  assert.strictEqual(updated.models["w_test_a"].imported_at, "2026-12-16T00:00:00Z");
  assert.strictEqual(updated.models["w_test_b"].source, "proxy", "not-found row changed");
  assert.deepStrictEqual(updated.models["w_test_b"].dims, [0.2, 0.2, 0.2]);
  assert.strictEqual(updated.models["w_test_c"].source, "real", "existing real row changed");
  assert.deepStrictEqual(updated.models["w_test_c"].min, [-0.1, -0.1, -0.1], "invalid box overwrote a real row");
  assert.strictEqual(updated.models["w_test_d"].source, "proxy", "missing row changed");
  assert.ok(!updated.models["w_test_extra"], "unused dump row was added to the catalog");
  assert.strictEqual(summary.totalUsed, 4);
  assert.strictEqual(summary.imported, 1);
  assert.strictEqual(summary.notFound, 1);
  assert.strictEqual(summary.invalid, 1);
  assert.strictEqual(summary.missingRows, 1);
  assert.strictEqual(summary.unusedRows, 1);
  assert.strictEqual(summary.realAfter, 2);
  assert.strictEqual(summary.proxyAfter, 2);
  assert.deepStrictEqual(summary.importedNames, ["w_test_a"]);
  return "1 imported, 1 not found, 1 invalid, 1 missing, 1 unused";
});

check("fit uses a real box when present and a proxy otherwise, with the same clamp", () => {
  const real = { source: "real", min: [-2.5, -0.5, -0.5], max: [2.5, 0.5, 0.5] };
  const proxy = { source: "proxy", dims: [0.1, 0.1, 0.1] };
  const realBox = fit.boundsFromEntry(real, "real");
  const proxyBox = fit.boundsFromEntry(proxy, "proxy");
  assert.strictEqual(realBox.source, "real");
  assert.deepStrictEqual(realBox.min, real.min);
  assert.deepStrictEqual(realBox.max, real.max);
  assert.strictEqual(proxyBox.source, "proxy");
  assert.deepStrictEqual(proxyBox.min, [-0.05, -0.05, -0.05]);
  assert.deepStrictEqual(proxyBox.max, [0.05, 0.05, 0.05]);

  const gun = { min: [-0.4, -0.1, -0.03], max: [0.4, 0.1, 0.03] };
  const pieces = [{ model: "w_test", key: "0", offset: [0, 0, 0], rotation: [0, 0, 0, 1], scale: 1 }];
  const realFit = fit.fitPartRecipeFromCatalog("muzzle", gun, pieces, { w_test: real });
  const proxyFit = fit.fitPartRecipeFromCatalog("muzzle", gun, pieces, { w_test: proxy });
  assert.ok(realFit.ok && proxyFit.ok);
  assert.notStrictEqual(realFit.rawScale, proxyFit.rawScale, "real and proxy boxes gave the same scale");
  assert.strictEqual(realFit.uniformScale, realFit.lowScale, "huge real box did not clamp to the low limit");
  assert.strictEqual(realFit.clamped, true);
  assert.strictEqual(realFit.uniformScale, Math.min(realFit.highScale, Math.max(realFit.lowScale, realFit.rawScale)));
  assert.strictEqual(proxyFit.uniformScale, Math.min(proxyFit.highScale, Math.max(proxyFit.lowScale, proxyFit.rawScale)));
  assert.strictEqual(realFit.models[0].boundsSource, "real");
  assert.strictEqual(proxyFit.models[0].boundsSource, "proxy");
  assert.throws(() => fit.boundsFromEntry({ source: "real", min: [0, 0, 0], max: [0, 1, 1] }, "bad"), /real box needs/);
  assert.throws(() => fit.boundsFromEntry({ source: "proxy", dims: [0, 1, 1] }, "bad"), /proxy box needs/);
  assert.throws(() => fit.fitPartRecipeFromCatalog("muzzle", gun, pieces, {}), /missing model catalog entry/);
  return "real box clamped, proxy fallback used, invalid boxes refused";
});

check("viewer coverage counts real and proxy rows and prints the line", () => {
  const catalog = {};
  for (let index = 0; index < 61; index += 1) {
    catalog[`w_test_${index}`] = { source: index < 34 ? "real" : "proxy" };
  }
  const coverage = build.coverageFor(catalog);
  assert.strictEqual(coverage.total, 61);
  assert.strictEqual(coverage.real, 34);
  assert.strictEqual(coverage.proxy, 27);
  assert.strictEqual(coverage.line, "34 of 61 models have real boxes");
  const data = build.buildData();
  assert.strictEqual(data.coverage.total, 61);
  assert.strictEqual(data.coverage.real + data.coverage.proxy, 61);
  assert.strictEqual(data.coverage.line, `${data.coverage.real} of 61 models have real boxes`);
  const real = Object.values(data.modelCatalog).filter((entry) => entry.source === "real").length;
  assert.strictEqual(data.coverage.real, real);
  return data.coverage.line;
});

check("import refuses a dump with no rows", () => {
  assert.throws(() => importer.importBoxes({}, { models: {} }), /no rows array/);
  assert.throws(() => importer.importBoxes({ rows: [] }, {}), /no models object/);
  return "bad dump and catalog shapes are refused";
});

let bad = 0;
for (const result of results) {
  if (!result.ok) bad += 1;
  console.log(
    "model boxes: " + (result.ok ? "ok   " : "FAIL ") + result.name +
      (result.detail ? " (" + result.detail + ")" : "")
  );
}
if (bad) {
  console.error("model boxes: " + bad + " check(s) failed");
  process.exit(1);
}
console.log("model boxes: " + results.length + " checks passed");
