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
  capacity: 160,
  move: 79,
  zoom: 1.2,
  pen: 1,
  rounds: 48,
  price: 3830
};
assert.deepStrictEqual(stats, expected);

assert.strictEqual(
  mod.netLine(stats),
  "net vs stock: damage -7, recoil -40, spread -8, range -9, aim +17, reload +12, noise -72, capacity +60, move -21, zoom +0.20"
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
assert.strictEqual(mod.fits("magazine.extended", "shotgun"), true);
assert.strictEqual(mod.fits("barrel.long", "shotgun"), true);
assert.strictEqual(mod.fits("laser.dbla", "shotgun"), true);
assert.strictEqual(mod.fits("stock.folding", "shotgun"), true);
assert.strictEqual(mod.fits("underbarrel.angled", "shotgun"), true);
assert.strictEqual(mod.fits("charm.spent-case", "shotgun"), true);
assert.strictEqual(mod.fits("bipod.harris", "shotgun"), false);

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

// Greyed or non-fitting selections contribute no stats, mode, price or conflict.
const unfit = {
  family: "pistol",
  stance: "aim",
  rounds: null,
  items: { barrel: "barrel.long", underbarrel: "underbarrel.bipod" }
};
const unfitPlan = mod.plan(unfit);
assert.strictEqual(unfitPlan.damage, 100);
assert.strictEqual(unfitPlan.price, 0);
assert.strictEqual(mod.chosenItems(unfit).length, 0);
assert.strictEqual(mod.configText(unfit).includes("barrel = "), false);
const mixed = {
  family: "pistol",
  stance: "aim",
  rounds: null,
  items: { muzzle: "muzzle.suppressor", barrel: "barrel.long" }
};
assert.deepStrictEqual(mod.plan(mixed), mod.plan({
  family: "pistol",
  stance: "aim",
  rounds: null,
  items: { muzzle: "muzzle.suppressor" }
}));
const modWithGuns = make(Object.assign({}, catalogue, { guns: require("./guns.js").load() }));
const launcherMix = {
  family: "rifle",
  gun: "deever-tech-glr40",
  stance: "aim",
  rounds: null,
  items: { barrel: "barrel.short", underbarrel: "underbarrel.bipod" }
};
assert.deepStrictEqual(modWithGuns.conflicts(launcherMix), []);
assert.strictEqual(
  modWithGuns.plan(launcherMix).recoil,
  modWithGuns.plan({ family: "rifle", gun: "deever-tech-glr40", stance: "aim", rounds: null, items: { underbarrel: "underbarrel.bipod" } }).recoil
);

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

// ---- Each new part against one neighbour in its slot. The swap must move the
// stats by exactly the difference of the two sheets, and the price by the
// difference of the two prices.
const swaps = {
  "barrel.match": "barrel.heavy",
  "optic.micro": "optic.reddot",
  "magazine.belt": "magazine.extended",
  "stock.skeleton": "stock.heavy",
  "charm.paracord": "charm.spent-case",
  "charm.dogtag": "charm.brass-olive",
  "charm.medal": "charm.brass-olive",
  "charm.shell": "charm.spent-case",
  "paint.ranger": "paint.worn",
  "paint.desert": "paint.worn",
  "paint.night": "paint.olive",
  "paint.rust": "paint.olive",
  "bipod.harris": "bipod.none",
  "bayonet.blade": "bayonet.none",
  "flashlight.torch": "flashlight.none",
  "grenade_launcher.m203": "grenade_launcher.none"
};

let swapsChecked = 0;
for (const id of Object.keys(swaps)) {
  const other = swaps[id];
  const item = mod.byId[id];
  const old = mod.byId[other];
  assert.ok(item, "the catalogue has no " + id);
  assert.ok(old, "the catalogue has no " + other);
  assert.strictEqual(item.slot, old.slot, id + " and " + other + " share a slot");

  const base = {
    family: "rifle",
    stance: "aim",
    rounds: 20,
    items: { [item.slot]: other }
  };
  const result = mod.compare(base, id);
  assert.ok(result, id + " must compare against " + other);
  assert.strictEqual(
    result.delta.price,
    item.price - old.price,
    "the price change for " + id + " against " + other
  );

  for (const field of ["damage", "rate", "recoil", "spread", "range", "ads", "reload", "noise", "capacity", "move"]) {
    const want = (item.effect[field] || 0) - (old.effect[field] || 0);
    assert.strictEqual(
      result.delta[field] || 0,
      want,
      field + " change for " + id + " against " + other
    );
  }
  if ("zoom" in item.effect || "zoom" in old.effect) {
    const from = "zoom" in old.effect ? old.effect.zoom : 1;
    const to = "zoom" in item.effect ? item.effect.zoom : from;
    assert.strictEqual(result.delta.zoom || 0, to - from, "zoom change for " + id);
  }
  swapsChecked += 1;
}
console.log("new parts: " + swapsChecked + " swaps against a neighbour in the slot");

assert.deepStrictEqual(mod.itemChanges(mod.byId["bipod.harris"]), [
  "recoil -4", "spread -8", "aim +8", "move -5", "price 400"
]);
assert.deepStrictEqual(mod.itemChanges(mod.byId["bayonet.blade"]), [
  "recoil -2", "aim +2", "move -1", "price 150"
]);
assert.deepStrictEqual(mod.itemChanges(mod.byId["flashlight.torch"]), [
  "move -2", "price 150"
]);
assert.deepStrictEqual(mod.itemChanges(mod.byId["grenade_launcher.m203"]), [
  "recoil -6", "aim +8", "move -5", "price 700"
]);
const allNew = mod.plan({
  family: "rifle",
  stance: "aim",
  rounds: null,
  items: {
    bipod: "bipod.harris",
    bayonet: "bayonet.blade",
    flashlight: "flashlight.torch",
    grenade_launcher: "grenade_launcher.m203"
  }
});
console.log("new slot items: bipod, bayonet, flashlight and launcher deltas pass");
