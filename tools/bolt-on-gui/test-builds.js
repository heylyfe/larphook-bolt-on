/* Tests for saved builds and finishes, with no browser.
 *
 *   node test-builds.js
 *
 * Covers: save, load, rename and delete; the text form round trip; a broken
 * build refused with the saved list unchanged; a finish that changes no stat,
 * price or rule; and the config.toml export read back in.
 */

"use strict";

const assert = require("assert");
const path = require("path");
const fs = require("fs");

const { make } = require("./logic.js");
const finishes = require("./finishes.js");
const builds = require("./builds.js");

const catalogue = JSON.parse(
  fs.readFileSync(path.join(__dirname, "catalogue.json"), "utf8")
);
const mod = make(catalogue);

const ctx = {
  slots: catalogue.slots,
  items: mod.byId,
  finishIds: finishes.ids,
  rifles: ["carbine", "rifle", "marksman"]
};

// A storage that behaves like localStorage, and nothing else.
function memory() {
  const map = new Map();
  return {
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => map.set(key, String(value)),
    map
  };
}

const quiet = {
  name: "Quiet rifle",
  family: "rifle",
  rifle: "rifle",
  stance: "aim",
  rounds: 30,
  items: {
    muzzle: "muzzle.suppressor",
    barrel: "barrel.long",
    optic: "optic.reddot",
    stock: "stock.heavy"
  },
  finishes: {
    muzzle: "matte",
    barrel: "camo",
    optic: "tan",
    stock: "olive"
  }
};

const loud = {
  name: "Loud carbine",
  family: "smg",
  rifle: "carbine",
  stance: "hip",
  rounds: 20,
  items: {
    muzzle: "muzzle.brake",
    magazine: "magazine.extended",
    charm: "charm.brass-olive"
  },
  finishes: {
    muzzle: "steel",
    magazine: "tan"
  }
};

// ---- Save, load, rename, delete.

const storage = memory();
const store = builds.makeStore(storage);

assert.deepStrictEqual(store.list(), [], "a new store is empty");

const first = builds.checkBuild(Object.assign({ id: "b1" }, quiet), ctx);
assert.strictEqual(first.ok, true, first.error);
store.save(first.build);
const second = builds.checkBuild(Object.assign({ id: "b2" }, loud), ctx);
assert.strictEqual(second.ok, true, second.error);
store.save(second.build);

assert.strictEqual(store.list().length, 2, "two builds are saved");
assert.deepStrictEqual(store.list()[0].items, quiet.items, "the parts come back");
assert.deepStrictEqual(store.list()[0].finishes, quiet.finishes, "the finishes come back");
assert.deepStrictEqual(store.list()[1].finishes, loud.finishes, "the second build keeps its own finishes");

// The list survives a reload: a new store reads the same storage.
const again = builds.makeStore(storage);
assert.deepStrictEqual(again.list(), store.list(), "a reload keeps the list");

// Saving the same id again replaces it, it does not add a copy.
store.save(Object.assign({}, store.list()[0], { name: "Quiet rifle 2" }));
assert.strictEqual(store.list().length, 2, "saving an id twice keeps one build");
assert.strictEqual(store.list()[0].name, "Quiet rifle 2");

store.rename("b1", "Back to quiet");
assert.strictEqual(store.list()[0].name, "Back to quiet");
assert.strictEqual(store.list()[0].id, "b1", "rename keeps the id");
assert.deepStrictEqual(store.list()[0].finishes, quiet.finishes, "rename keeps the finishes");

store.remove("b2");
assert.strictEqual(store.list().length, 1, "delete removes one build");
assert.strictEqual(store.list()[0].id, "b1");

// ---- The text form round trip.

const text = builds.serialize(store.list());
const readBack = builds.parseList(text, ctx);
assert.strictEqual(readBack.ok, true, readBack.error);
assert.deepStrictEqual(readBack.builds, store.list(), "the text form round trips");

// A build list that is only an array works too.
const bare = builds.parseList(JSON.stringify([quiet, loud]), ctx);
assert.strictEqual(bare.ok, true, bare.error);
assert.strictEqual(bare.builds.length, 2);
assert.deepStrictEqual(bare.builds[1].finishes, loud.finishes);

// ---- Broken text is refused, and the saved list does not change.

const before = JSON.stringify(store.list());
const broken = [
  ["", "the text is empty"],
  ["not json at all", "the text is not a build list"],
  ["{}", "the text has no build list in it"],
  ['{"version":1,"builds":[]}', "the build list in the text is empty"],
  ['{"version":9,"builds":[{"name":"x","family":"rifle"}]}', "different version"],
  ['{"version":1,"builds":[{"family":"rifle"}]}', "no name"],
  ['{"version":1,"builds":[{"name":"x","family":"tank"}]}', "no known gun family"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","stance":"prone"}]}', "no known stance"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","rounds":0}]}', "magazine size"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","items":{"scope":"optic.reddot"}}]}', "unknown mount"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","items":{"muzzle":"muzzle.nope"}}]}', "unknown part"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","items":{"muzzle":"optic.reddot"}}]}', "puts optic.reddot on the muzzle"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","items":{"muzzle":"muzzle.brake"},"finishes":{"muzzle":"chrome"}}]}', "unknown finish"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","items":{},"finishes":{"muzzle":"tan"}}]}', "which has no part"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle","items":"muzzle"}]}', "no part list"],
  ['{"version":1,"builds":[{"name":"x","family":"rifle"},{"name":"y","family":"tank"}]}', "build 2"]
];
for (const [source, expected] of broken) {
  const result = builds.parseList(source, ctx);
  assert.strictEqual(result.ok, false, "must refuse: " + source);
  assert.ok(result.error.length > 0, "the refusal is one line");
  assert.ok(
    result.error.toLowerCase().includes(expected.toLowerCase()),
    `"${result.error}" should mention ${expected}`
  );
  assert.ok(!result.error.includes("\n"), "the refusal is one line, not a stack");
  assert.strictEqual(JSON.stringify(store.list()), before, "a refused text leaves the list alone");
}

// ---- A finish changes no stat, no price and no rule.

const plainState = {
  family: quiet.family,
  stance: quiet.stance,
  rounds: quiet.rounds,
  items: quiet.items
};
const paintedState = Object.assign({}, plainState, { finishes: quiet.finishes });

assert.deepStrictEqual(mod.plan(paintedState), mod.plan(plainState), "a finish changes no stat or price");
assert.strictEqual(mod.plan(paintedState).price, mod.plan(plainState).price, "a finish changes no price");
assert.deepStrictEqual(
  mod.conflicts(paintedState).map((pair) => pair.a + "+" + pair.b),
  mod.conflicts(plainState).map((pair) => pair.a + "+" + pair.b),
  "a finish changes no rule"
);
assert.strictEqual(
  mod.configText(paintedState).split("[finishes]")[0].trimEnd(),
  mod.configText(plainState).trimEnd(),
  "a finish changes nothing above the finishes table"
);
for (const item of catalogue.items) {
  const withPaint = mod.compare(paintedState, item.id);
  const without = mod.compare(plainState, item.id);
  assert.deepStrictEqual(withPaint, without, "compare ignores finishes: " + item.id);
}

// The finish helpers keep only what is real.
assert.deepStrictEqual(
  finishes.normalize({ muzzle: "tan", barrel: "chrome", optic: "stock", stock: "olive" }, quiet.items),
  { muzzle: "tan", stock: "olive" },
  "normalize drops unknown finishes, stock finishes and empty mounts"
);
assert.deepStrictEqual(finishes.all(quiet.items, "camo"), {
  muzzle: "camo",
  barrel: "camo",
  optic: "camo",
  stock: "camo"
});
assert.deepStrictEqual(finishes.all(quiet.items, "stock"), {}, "a stock finish is no finish");
assert.strictEqual(finishes.paints().length, 5, "five finishes paint a part");

// ---- The export carries the finishes, and reads back the same.

const exported = mod.configText(paintedState);
assert.ok(exported.includes("[finishes]"), "the export has a finishes table");
assert.ok(exported.includes('muzzle = "matte"'), "the export names the finish");
assert.ok(exported.includes('barrel = "camo"'), "the export names every finish");

const parsed = builds.parseConfig(exported);
assert.strictEqual(parsed.family, quiet.family);
assert.strictEqual(parsed.rounds, quiet.rounds);
assert.deepStrictEqual(parsed.items, quiet.items, "the items read back");
assert.deepStrictEqual(parsed.finishes, quiet.finishes, "the finishes read back");

const rebuilt = builds.checkBuild(
  {
    name: "From config",
    family: parsed.family,
    stance: "aim",
    rounds: parsed.rounds,
    items: parsed.items,
    finishes: parsed.finishes
  },
  ctx
);
assert.strictEqual(rebuilt.ok, true, rebuilt.error);
assert.deepStrictEqual(rebuilt.build.items, quiet.items);
assert.deepStrictEqual(rebuilt.build.finishes, quiet.finishes);

// A build with no finish writes no finishes table.
assert.ok(!mod.configText(plainState).includes("[finishes]"), "no finishes, no table");

// ---- The one-line summary.

assert.strictEqual(builds.summary(quiet, ctx), "Rifle · 4 parts · 3,000");
assert.strictEqual(builds.summary(loud, ctx), "Smg · 3 parts · 890");
assert.strictEqual(
  builds.summary({ family: "pistol", items: {} }, ctx),
  "Pistol · 0 parts · 0"
);

console.log("builds: save, load, rename, delete and the text round trip pass");
console.log(`builds: ${broken.length} broken texts refused, the saved list unchanged`);
console.log("builds: a finish changes no stat, price or rule");
console.log("builds: config.toml carries the finishes and reads back the same");
