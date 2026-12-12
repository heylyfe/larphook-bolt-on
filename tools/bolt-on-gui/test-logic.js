/* Numbers test for logic.js, using the mod's own worked example.
 *
 *   node test-logic.js
 *
 * The expected values are the ones the mod's test
 * `the_shipped_config_prints_a_plan` checks in the game log.
 */

"use strict";

const assert = require("assert");
const path = require("path");
const fs = require("fs");

const { make } = require("./logic.js");
const catalogue = JSON.parse(
  fs.readFileSync(path.join(__dirname, "catalogue.json"), "utf8")
);
const mod = make(catalogue);

const shipped = {
  family: "rifle",
  stance: "aim",
  rounds: 30,
  items: {
    muzzle: "muzzle.suppressor",
    barrel: "barrel.long",
    optic: "optic.reddot",
    underbarrel: "underbarrel.angled",
    magazine: "magazine.extended",
    stock: "stock.heavy",
    ammo: "ammo.subsonic"
  }
};

const stats = mod.plan(shipped);
const expected = {
  damage: 93,
  rate: 100,
  recoil: 60,
  spread: 92,
  range: 91,
  ads: 117,
  reload: 112,
  noise: 28,
  capacity: 150,
  move: 79,
  zoom: 1.2,
  pen: 1,
  rounds: 45,
  price: 3900
};
assert.deepStrictEqual(stats, expected);

assert.strictEqual(
  mod.netLine(stats),
  "net vs stock: damage -7, recoil -40, spread -8, range -9, aim +17, reload +12, noise -72, capacity +50, move -21, zoom +0.20"
);

assert.deepStrictEqual(
  mod.itemChanges(mod.byId["muzzle.suppressor"]),
  ["damage -8", "recoil -12", "range -12", "aim +6", "noise -55", "move -3", "price 1400"]
);
assert.deepStrictEqual(mod.itemChanges(mod.byId["optic.reddot"]), [
  "spread -4",
  "aim -8",
  "move -2",
  "zoom +0.20",
  "price 150"
]);

// The config export must be exactly what the mod reads.
const exported = mod.configText(shipped);
const lines = exported.trimEnd().split("\n");
assert.strictEqual(lines[0], "# Bolt-On loadout. Written by tools/bolt-on-gui.");
assert.strictEqual(lines[1], 'family = "rifle"');
assert.strictEqual(lines[2], "rounds = 30");
assert.strictEqual(lines[3], "");
assert.strictEqual(lines[4], "[items]");
assert.strictEqual(lines[5], 'muzzle = "muzzle.suppressor"');
assert.strictEqual(lines[11], 'ammo = "ammo.subsonic"');
assert.ok(exported.endsWith("\n"));

// Fit rules and conflicts.
assert.strictEqual(mod.fits("barrel.long", "pistol"), false);
assert.strictEqual(mod.fits("barrel.long", "rifle"), true);
assert.strictEqual(mod.fits("magazine.extended", "shotgun"), false);
assert.strictEqual(mod.fits("charm.spent-case", "shotgun"), true);

const bad = {
  family: "rifle",
  stance: "aim",
  rounds: null,
  items: {
    barrel: "barrel.short",
    underbarrel: "underbarrel.bipod",
    magazine: "magazine.drum",
    stock: "stock.folding"
  }
};
const found = mod.conflicts(bad).map((pair) => pair.a + "+" + pair.b);
assert.deepStrictEqual(found, [
  "barrel.short+underbarrel.bipod",
  "magazine.drum+stock.folding"
]);
assert.strictEqual(mod.conflicts(shipped).length, 0);

// Stance changes only the conditional effects.
const braced = mod.plan({ family: "rifle", stance: "braced", rounds: null, items: { underbarrel: "underbarrel.bipod" } });
assert.strictEqual(braced.recoil, 70);
const aim = mod.plan({ family: "rifle", stance: "aim", rounds: null, items: { underbarrel: "underbarrel.bipod" } });
assert.strictEqual(aim.recoil, 100);

const hip = mod.plan({ family: "rifle", stance: "hip", rounds: null, items: { underbarrel: "underbarrel.laser" } });
assert.strictEqual(hip.spread, 82);
assert.strictEqual(hip.move, 99);

// A stock gun with no rounds has no rounds field and no net change.
const bare = mod.plan({ family: "pistol", stance: "aim", rounds: null, items: {} });
assert.strictEqual(bare.damage, 100);
assert.strictEqual("rounds" in bare, false);
assert.strictEqual(mod.netLine(bare), "net vs stock: none");
assert.strictEqual(mod.configText({ family: "pistol", rounds: null, items: {} }).includes("[items]"), false);

console.log("logic matches the mod: shipped rifle", JSON.stringify({
  damage: stats.damage,
  recoil: stats.recoil,
  noise: stats.noise,
  rounds: stats.rounds,
  price: stats.price
}));
console.log("export, conflicts, stance and fit checks pass");

// Compare must equal what fitting the part really does, for every part.
const bases = [
  shipped,
  { family: "rifle", stance: "braced", rounds: 12, items: { optic: "optic.reddot", magazine: "magazine.drum" } },
  { family: "pistol", stance: "hip", rounds: null, items: {} },
  { family: "shotgun", stance: "aim", rounds: 8, items: { charm: "charm.brass-olive" } }
];
let compared = 0;
for (const base of bases) {
  const before = mod.plan(base);
  for (const item of catalogue.items) {
    if (!mod.fits(item.id, base.family)) {
      assert.strictEqual(mod.compare(base, item.id), null, item.id + " must not compare on a " + base.family);
      continue;
    }
    const result = mod.compare(base, item.id);
    const next = Object.assign({}, base, { items: Object.assign({}, base.items) });
    next.items[item.slot] = item.id;
    const planned = mod.plan(next);
    assert.deepStrictEqual(result.after, planned, "compare after " + item.id);
    for (const field of Object.keys(result.delta)) {
      assert.strictEqual(
        result.delta[field],
        planned[field] - before[field],
        "compare delta " + field + " for " + item.id
      );
    }
    const changed = Object.keys(planned).filter((key) => planned[key] !== before[key]);
    assert.deepStrictEqual(
      Object.keys(result.delta).sort(),
      changed.sort(),
      "compare delta fields for " + item.id
    );
    compared += 1;
  }
}
console.log("compare matches the fitted plan: " + compared + " cases");
