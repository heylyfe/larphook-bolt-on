/* The gun registry and the per-gun fit rules, in Node, with no browser.
 *
 *   node test-fit.js           check
 *   node test-fit.js --write   rewrite fit-fixture.json after a rule change
 *
 * logic.js (the editor) carries the fit rule and the shot-sound rule. This
 * test runs the editor's copy over every gun and every part and compares the
 * result with fit-fixture.json, the fixture the editor rules are checked
 * against. The native BBC-mods plugin has its own Rust tests for the same
 * guns, parts and sound cases.
 *
 * It also checks the registry itself, that the generated copy in index.html
 * is fresh, that a family-only call still answers exactly as before, that
 * config.toml lists the same 59 guns and slot rules, and the
 * named cases: no optic, barrel, magazine or stock on a launcher, no magazine
 * on any revolver, charm and paint only on the stun gun, a choke and suppressor
 * on shotguns, and a normal rifle build unchanged.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const guns = require("./guns.js");
const { make } = require("./logic.js");
const { pageRegistry } = (() => {
  // embed.js writes files when it is run; only its helper is wanted here.
  const copy = JSON.parse(JSON.stringify(guns.load()));
  delete copy.about;
  delete copy.sources;
  return { pageRegistry: () => copy };
})();

const dir = __dirname;
const root = path.resolve(dir, "..", "..");
const fixturePath = path.join(dir, "fit-fixture.json");
const write = process.argv.includes("--write");

const catalogue = JSON.parse(fs.readFileSync(path.join(dir, "catalogue.json"), "utf8"));
const registry = guns.load();
catalogue.guns = registry;
const mod = make(catalogue);

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
}

// The loadouts the sound fixture is worked out for: one per case, and the
// mixes whose order matters.
const LOADOUTS = [
  {},
  { muzzle: "muzzle.suppressor" },
  { muzzle: "muzzle.oilcan" },
  { muzzle: "muzzle.compensator" },
  { muzzle: "muzzle.brake" },
  { muzzle: "muzzle.flashhider" },
  { barrel: "barrel.long" },
  { muzzle: "muzzle.suppressor", barrel: "barrel.long" },
  { muzzle: "muzzle.flashhider", barrel: "barrel.long" },
  { muzzle: "muzzle.none", barrel: "barrel.none" },
];
const LOADOUT_CASES = [
  "shot.plain",
  "shot.suppressed",
  "shot.suppressed",
  "shot.compensated",
  "shot.compensated",
  "shot.plain",
  "shot.long-barrel",
  "shot.suppressed",
  "shot.long-barrel",
  "shot.plain",
];

// ---- The registry

const problems = guns.problems(registry, catalogue);
check("guns.json has no problem", problems.length === 0, problems.join("; "));
const badClass = JSON.parse(JSON.stringify(registry));
badClass.classes.shotgun.slots.push("bipod");
const badProblems = guns.problems(badClass, catalogue);
check(
  "a class that lists a new slot its family forbids is reported",
  badProblems.some((line) => line.includes("shotgun") && line.includes("bipod")),
  badProblems.join("; ")
);
check("59 guns, every name on the list", registry.guns.length === 59, registry.guns.length);
const perClass = {};
for (const gun of registry.guns) {
  perClass[gun.class] = (perClass[gun.class] || 0) + 1;
}
check(
  "the nine classes and their counts",
  JSON.stringify(perClass) ===
    JSON.stringify({
      pistol: 10,
      revolver: 5,
      smg: 8,
      "assault-rifle": 12,
      shotgun: 12,
      sniper: 5,
      "machine-gun": 2,
      launcher: 4,
      stun: 1,
    }),
  JSON.stringify(perClass)
);
const measured = registry.guns.filter((gun) => gun.sound);
check("54 guns carry measured sound numbers", measured.length === 54, measured.length);
check(
  "every measured gun names its round (R1 or R2)",
  measured.every((gun) => gun.sound.source === "R1" || gun.sound.source === "R2")
);
const unmeasured = registry.guns.filter((gun) => !gun.sound).map((gun) => gun.id);
check(
  "the five guns with no recording have null sound numbers",
  unmeasured.join() ===
    [
      "arras-flasher",
      "generic-pistol",
      "generic-assault-rifle",
      "generic-shotgun",
      "arras-bullhead",
    ].join(),
  unmeasured.join(" ")
);
for (const id of unmeasured) {
  const gun = mod.gun(id);
  const own = registry.guns.some((entry) => entry.class === gun.class && entry.sound);
  check(
    `${id}: falls back to an average and says so`,
    gun.sound && gun.basis === (own ? "class-average" : "all-measured-average"),
    gun.basis
  );
}
const stored = fs.readFileSync(guns.registryPath, "utf8");
check(
  "guns.json carries the class averages it would be written with",
  stored === JSON.stringify(guns.withFallbacks(guns.read()), null, 2) + "\n",
  "run node embed.js"
);

// ---- The generated page copy is fresh

const index = fs.readFileSync(path.join(dir, "index.html"), "utf8");
const embedded = (index.match(/<script type="application\/json" id="gun-registry">([\s\S]*?)<\/script>/) || [])[1];
check(
  "index.html carries the same registry",
  embedded !== undefined && embedded === JSON.stringify(pageRegistry()),
  "run node embed.js"
);

// ---- Family-only calls answer exactly as before

let familyDiffers = 0;
let wordsDiffer = 0;
for (const item of catalogue.items) {
  for (const family of guns.FAMILIES) {
    const old = catalogue.families[item.slot].includes(family);
    if (mod.fits(item.id, family) !== old) {
      familyDiffers += 1;
    }
    const why = mod.refusal(item.id, family);
    if ((old && why !== null) || (!old && why !== `${item.id} does not fit a ${family}`)) {
      wordsDiffer += 1;
    }
  }
}
check("a family call fits what the family table fits, for every part", familyDiffers === 0, familyDiffers);
check("a family refusal keeps its old words", wordsDiffer === 0, wordsDiffer);

// ---- Per gun

const classOf = (gun) => registry.classes[gun.class];
const allSlots = catalogue.slots;
const launcherSlots = ["muzzle", "underbarrel", "ammo", "charm", "paint"];
const stunSlots = ["charm", "paint"];
const launchers = registry.guns.filter((gun) => gun.class === "launcher");
const stunGuns = registry.guns.filter((gun) => gun.class === "stun");
const revolvers = registry.guns.filter((gun) => gun.class === "revolver");
check("four launchers", launchers.length === 4, launchers.length);
check(
  "a launcher takes no optic, barrel, magazine or stock part",
  launchers.every((gun) =>
    catalogue.items.every((item) =>
      launcherSlots.includes(item.slot)
        ? mod.fits(item.id, gun.id)
        : mod.refusal(item.id, gun.id) ===
          `${item.id} does not fit the ${gun.name} (launcher): no ${item.slot} slot`
    )
  ),
  launchers.map((gun) => gun.id).join(" ")
);
check(
  "a launcher still takes muzzle, underbarrel, ammo, charm and paint",
  launchers.every((gun) =>
    ["muzzle.suppressor", "muzzle.choke", "underbarrel.bipod", "ammo.ap", "charm.dogtag", "paint.olive"].every(
      (id) => mod.fits(id, gun.id)
    )
  )
);
check(
  "no revolver takes a magazine part, not even the standard one",
  revolvers.length === 5 &&
    revolvers.every((gun) =>
      catalogue.items.every((item) =>
        item.slot === "magazine"
          ? !mod.fits(item.id, gun.id) &&
            mod.refusal(item.id, gun.id) ===
              `${item.id} does not fit the ${gun.name} (revolver): no magazine slot`
          : mod.fits(item.id, gun.id) === classOf(gun).slots.includes(item.slot)
      )
    )
);
check(
  "a pistol in the same family still takes a magazine",
  mod.fits("magazine.extended", "klose-k17") && mod.fits("magazine.extended", "pistol")
);
check(
  "shotguns take a suppressor and the new choke",
  catalogue.items.some((item) => item.id === "muzzle.choke") &&
    registry.guns
      .filter((gun) => gun.class === "shotgun")
      .every((gun) => mod.fits("muzzle.suppressor", gun.id) && mod.fits("muzzle.choke", gun.id))
);
check(
  "the stun gun takes charm and paint only",
  stunGuns.length === 1 &&
    catalogue.items.every((item) =>
      stunSlots.includes(item.slot)
        ? mod.fits(item.id, "coil-shocker")
        : mod.refusal(item.id, "coil-shocker") ===
          `${item.id} does not fit the Coil Shocker (stun): no ${item.slot} slot`
    )
);
const baseSlots = [
  "muzzle", "barrel", "optic", "underbarrel", "laser", "magazine",
  "stock", "ammo", "charm", "paint",
];
const expectedClassSlots = {
  "assault-rifle": allSlots.slice(),
  smg: allSlots.slice(),
  shotgun: [...baseSlots, "bayonet", "flashlight", "grenade_launcher"],
  sniper: [...baseSlots, "bipod", "bayonet", "flashlight"],
  "machine-gun": [...baseSlots, "bipod", "flashlight"],
  pistol: [...baseSlots, "flashlight"],
  revolver: [...baseSlots.filter((slot) => slot !== "magazine"), "flashlight"],
  launcher: launcherSlots.slice(),
  stun: stunSlots.slice(),
};
const classMismatch = registry.guns.filter((gun) => {
  const expected = expectedClassSlots[gun.class];
  return (
    !expected ||
    JSON.stringify(classOf(gun).slots) !== JSON.stringify(expected) ||
    catalogue.items.some((item) => expected.includes(item.slot) !== mod.fits(item.id, gun.id))
  );
});
check(
  "every gun takes every part in its class slots and no others",
  allSlots.length === 14 && classMismatch.length === 0,
  classMismatch.map((gun) => gun.id).join(" ")
);
const newSlotFamilies = {
  bipod: ["smg", "rifle", "sniper", "lmg"],
  bayonet: ["smg", "rifle", "sniper", "shotgun"],
  flashlight: ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"],
  grenade_launcher: ["smg", "rifle", "shotgun"],
};
for (const [slot, allowed] of Object.entries(newSlotFamilies)) {
  const items = catalogue.items.filter((item) => item.slot === slot);
  const ok =
    items.length >= 2 &&
    guns.FAMILIES.every((family) =>
      items.every((item) => mod.fits(item.id, family) === allowed.includes(family))
    );
  check(`${slot}: family rule matches the supported family list`, ok, allowed.join(" "));
}
check(
  "every gun uses the same slot table as config.toml",
  (() => {
    const text = fs.readFileSync(path.join(root, "config.toml"), "utf8").replace(/\r\n/g, "\n");
    const section = (name) => {
      const start = text.indexOf("[" + name + "]\n");
      if (start === -1) return "";
      const rest = text.slice(start + name.length + 3);
      const next = rest.search(/^\[/m);
      return next === -1 ? rest : rest.slice(0, next);
    };
    const configGuns = [];
    for (const line of section("guns").split("\n")) {
      const match = line.match(/^"([^"]+)"\s*=\s*"([^"]+)"/);
      if (match) configGuns.push([match[1], match[2]]);
    }
    const configSlots = {};
    for (const line of section("gun_slots").split("\n")) {
      const match = line.match(/^([a-z-]+)\s*=\s*(\[[^\]]*\])/);
      if (match) configSlots[match[1]] = JSON.parse(match[2]);
    }
    const names = configGuns.map((pair) => pair[0]);
    const byName = new Map(registry.guns.map((gun) => [gun.name, gun]));
    return (
      configGuns.length === 59 &&
      new Set(names).size === 59 &&
      names.every((name) => byName.has(name)) &&
      configGuns.every(
        ([name, cls]) =>
          byName.get(name).class === cls &&
          JSON.stringify(configSlots[cls]) === JSON.stringify(classOf(byName.get(name)).slots)
      )
    );
  })()
);
check("an unknown part is refused for a gun too", mod.refusal("muzzle.nope", "duke-556") === "no item muzzle.nope");

// A normal rifle build: the shipped config.toml loadout and the rifle starter
// builds plan the same stats on an assault rifle as on the rifle family.
const starters = JSON.parse(fs.readFileSync(path.join(dir, "starter-builds.json"), "utf8")).builds;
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
    ammo: "ammo.subsonic",
  },
};
for (const build of [shipped].concat(starters.filter((entry) => entry.family === "rifle"))) {
  const name = build.name || "the shipped config.toml";
  const onGun = Object.assign({}, build, { gun: "duke-556" });
  const everyFits = Object.values(build.items).every((id) => mod.fits(id, "rifle") && mod.fits(id, "duke-556"));
  check(
    `${name}: every part fits the rifle family and the Duke 556`,
    everyFits,
    Object.values(build.items).filter((id) => !mod.fits(id, "duke-556")).join(" ")
  );
  check(
    `${name}: the same stats on the Duke 556 as on the rifle family`,
    JSON.stringify(mod.plan(build)) === JSON.stringify(mod.plan(onGun))
  );
}
check(
  "the target is the gun when one is picked, the family when not",
  mod.targetOf({ family: "rifle", gun: "duke-556" }) === "duke-556" &&
    mod.targetOf({ family: "rifle", gun: null }) === "rifle" &&
    mod.targetOf({ family: "rifle", gun: "no-such-gun" }) === "rifle"
);
const configWithGun = mod.configText({ family: "rifle", gun: "duke-556", stance: "aim", rounds: 30, items: {} });
check("config.toml names the gun when one is picked", /\ngun = "duke-556"\n/.test(configWithGun), configWithGun);
check(
  "config.toml has no gun line when none is picked",
  !/\ngun = /.test(mod.configText({ family: "rifle", stance: "aim", rounds: 30, items: {} }))
);

// ---- The sound rule

check(
  "the rule table picks the case the old code picked, for every loadout",
  LOADOUTS.every((loadout, at) => mod.soundCase(loadout) === LOADOUT_CASES[at]),
  LOADOUTS.map((loadout) => mod.soundCase(loadout)).join(" ")
);
const allTargets = registry.guns.map((gun) => gun.id).concat(guns.FAMILIES);
let badSum = 0;
for (const target of allTargets) {
  for (const loadout of LOADOUTS) {
    const sound = mod.soundTarget(target, loadout);
    const sum = sound.bands.reduce((total, value) => total + value, 0);
    if (Math.abs(sum - 1) > 1e-9 || !(sound.decay_ms > 0) || !(sound.centroid_hz > 0)) {
      badSum += 1;
    }
  }
}
check("every gun and family gives a sound whose shares add to one", badSum === 0, badSum);
const plainDuke = mod.soundTarget("duke-556", {});
check(
  "a plain shot on a measured gun is its measurement, unchanged",
  plainDuke.case === "shot.plain" &&
    plainDuke.basis === "measured" &&
    plainDuke.centroid_hz === 907 &&
    plainDuke.decay_ms === 150 &&
    plainDuke.bands.every((value, at) => Math.abs(value - [0.616, 0.2237, 0.0793, 0.081][at] / 1.0) < 1e-3)
);
const quiet = mod.soundTarget("duke-556", { muzzle: "muzzle.suppressor" });
check(
  "a suppressor darkens and shortens the measured shot by the fixed rule",
  quiet.case === "shot.suppressed" &&
    quiet.centroid_hz < plainDuke.centroid_hz &&
    quiet.decay_ms < plainDuke.decay_ms &&
    quiet.level < 1,
  `${Math.round(quiet.centroid_hz)} Hz, ${quiet.decay_ms} ms, level ${quiet.level}`
);

// ---- The fixture both rule copies are held to

const fixture = {
  about:
    "Written by node tools/bolt-on-gui/test-fit.js --write from logic.js. test-fit.js checks logic.js against it.",
  items: catalogue.items.map((item) => item.id),
  fits: {},
  loadouts: LOADOUTS,
  cases: LOADOUT_CASES,
  sounds: {},
};
const CASE_LOADOUT = {
  "shot.plain": {},
  "shot.suppressed": { muzzle: "muzzle.suppressor" },
  "shot.compensated": { muzzle: "muzzle.compensator" },
  "shot.long-barrel": { barrel: "barrel.long" },
};
for (const target of allTargets) {
  fixture.fits[target] = catalogue.items.map((item) => (mod.fits(item.id, target) ? "1" : "0")).join("");
  fixture.sounds[target] = registry.sound_cases.map((entry) => mod.soundTarget(target, CASE_LOADOUT[entry.case]));
}
const text =
  "{\n" +
  Object.keys(fixture)
    .map((key) => {
      if (key === "fits" || key === "sounds") {
        const rows = Object.keys(fixture[key]).map(
          (target) => `    ${JSON.stringify(target)}: ${JSON.stringify(fixture[key][target])}`
        );
        return `  ${JSON.stringify(key)}: {\n${rows.join(",\n")}\n  }`;
      }
      return `  ${JSON.stringify(key)}: ${JSON.stringify(fixture[key])}`;
    })
    .join(",\n") +
  "\n}\n";
if (write) {
  fs.writeFileSync(fixturePath, text);
  console.log(`fit: wrote ${path.relative(root, fixturePath)} (${text.length} bytes)`);
}
const onDisk = fs.existsSync(fixturePath) ? fs.readFileSync(fixturePath, "utf8") : "";
check(
  "logic.js gives exactly the fixture the editor checks against",
  onDisk === text,
  onDisk ? "the editor's rules changed: run node test-fit.js --write" : "no fixture: run node test-fit.js --write"
);

// ---- The decision table, so a run shows the rules and not only pass/fail

console.log("fit: class          family   " + "slots".padEnd(62) + "refused parts");
for (const [name, group] of Object.entries(registry.classes)) {
  console.log(
    "fit: " +
      name.padEnd(15) +
      String(group.family).padEnd(9) +
      (group.slots.join(" ") || "(none)").padEnd(62) +
      (group.deny.join(" ") || "-")
  );
}

let bad = 0;
for (const result of results) {
  if (!result.ok) {
    bad += 1;
  }
  console.log("fit: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail && !result.ok ? " (" + result.detail + ")" : ""));
}
if (bad) {
  console.error(`fit: ${bad} check(s) failed`);
  process.exit(1);
}
console.log(`fit: ${results.length} checks, ${registry.guns.length} guns x ${catalogue.items.length} parts agree with the fixture`);
