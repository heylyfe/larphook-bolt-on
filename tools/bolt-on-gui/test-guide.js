/* Tests for the player guide, with no browser.
 *
 *   node test-guide.js
 *
 * Covers: the guide builds into one file under the size budget, it carries no
 * external link and no script, every part in the catalogue has a row with its
 * picture, its price and its change, every mount has a heading the overview can
 * jump to, the stamp carries the version from native/bolt-on-mod/Cargo.toml and a date, and the
 * gallery shows one picture per starter build with its parts and its price.
 */

"use strict";

const assert = require("assert");
const fs = require("fs");
const path = require("path");

const catalogue = JSON.parse(fs.readFileSync(path.join(__dirname, "catalogue.json"), "utf8"));
const starters = require("./starters.js").load();
const icons = require("./icons.js").load();
const info = require("./build-info.js");
const LOGIC = require("./logic.js");

const ROOT = path.resolve(__dirname, "..", "..");
const GUIDE = path.join(__dirname, "guide.html");
const SHOT_DIR = path.join(ROOT, "shots", "guide");
const BUDGET = 1_200_000;

assert.ok(fs.existsSync(GUIDE), "guide.html is missing; run node build-guide.js");
const html = fs.readFileSync(GUIDE, "utf8");
const mod = LOGIC.make(catalogue);

const esc = (value) =>
  String(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
const money = (value) => String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ",");

// ---- One file, small enough, with nothing from outside.
assert.ok(html.length < BUDGET, `the guide is ${html.length} bytes, over the ${BUDGET} budget`);
for (const bad of ["http://", "https://", 'src="/', "@import"]) {
  assert.ok(!html.includes(bad), "the guide carries an external reference: " + bad);
}
assert.ok(!/<script/i.test(html), "the guide needs no script");
assert.ok(html.includes("<!DOCTYPE html>"), "a whole page");

// ---- Shot sounds: the guide may name them, but then it must say the game has
// none. The screen says the same thing, and neither may pretend otherwise.
assert.ok(/Shot sounds/.test(html), "the guide has no shot sounds section");
assert.ok(
  /cannot play a sound in the game/i.test(html),
  "the guide talks about shot sounds but does not say the game has no sound"
);
assert.ok(
  /no audio hook|no sound in the game/i.test(html),
  "the guide has no line about the missing audio hook"
);
assert.ok(
  /saved with the build only|nothing in the game changes/i.test(html),
  "the guide does not say the picked sound stays in the build"
);

// ---- The stamp: the package version and a build day.
const stamp = html.match(/Bolt-On (\d+\.\d+\.\d+[^<]*?) \u00b7 built (\d{4}-\d{2}-\d{2})/);
assert.ok(stamp, "the guide has no version and build day in the corner");
assert.strictEqual(stamp[1].trim(), info.version(), "the guide version matches native/bolt-on-mod/Cargo.toml");
assert.strictEqual(stamp[2], info.date(), "the guide carries the build day");

// ---- Every part: one row, with its picture, its price and its change.
const rows = html.match(/data-part="[^"]+"/g) || [];
assert.strictEqual(
  rows.length,
  catalogue.items.length,
  `the guide lists ${rows.length} parts, the catalogue has ${catalogue.items.length}`
);
const seen = new Set();
for (const item of catalogue.items) {
  const row = html.match(
    new RegExp('<tr data-part="' + item.id.replace(/[.]/g, "\\.") + '">([\\s\\S]*?)</tr>')
  );
  assert.ok(row, "no row for " + item.id);
  const body = row[1];
  assert.ok(body.includes(esc(item.name)), item.id + " row has no name");
  assert.ok(body.includes(money(item.price)), item.id + " row has no price");
  assert.ok(body.includes('class="p-icon"'), item.id + " row has no picture");
  const rect = icons.icons[item.id];
  const scale = 44 / icons.cell;
  const position =
    "background-position:" + Math.round(-rect.x * scale) + "px " + Math.round(-rect.y * scale) + "px";
  assert.ok(body.includes(position), item.id + " row draws another part's picture");
  if (Object.keys(item.effect || {}).length) {
    assert.ok(!body.includes("no stat change"), item.id + " has an effect but the row says none");
  } else {
    assert.ok(body.includes("no stat change"), item.id + " changes nothing but the row says it does");
  }
  assert.ok(!seen.has(item.id), "two rows for " + item.id);
  seen.add(item.id);
}

// ---- One block per mount, and the overview can jump to each one.
for (const slot of catalogue.slots) {
  assert.ok(html.includes('id="slot-' + slot + '"'), "no block for the mount " + slot);
  assert.ok(html.includes('href="#slot-' + slot + '"'), "the overview does not link to " + slot);
}

// ---- The picture sheet is the one in the repo, so the rows are current.
assert.ok(
  html.includes(icons.sheet),
  "the guide carries a stale picture sheet; run node build-guide.js"
);

// ---- The gallery: one real picture per starter, with its parts and its price.
const manifest = JSON.parse(fs.readFileSync(path.join(SHOT_DIR, "index.json"), "utf8"));
assert.deepStrictEqual(
  manifest.shots.map((shot) => shot.id),
  starters.builds.map((build) => build.id),
  "the gallery has one picture per starter build"
);
let pictures = 0;
for (const build of starters.builds) {
  const shot = manifest.shots.find((entry) => entry.id === build.id);
  const file = path.join(SHOT_DIR, shot.file);
  assert.ok(fs.existsSync(file), "no picture for " + build.id + ": " + shot.file);
  const png = fs.readFileSync(file);
  assert.ok(png.slice(1, 4).equals(Buffer.from("PNG")), shot.file + " is not a PNG");
  assert.strictEqual(png.readUInt32BE(16), shot.width, shot.file + " width");
  assert.strictEqual(png.readUInt32BE(20), shot.height, shot.file + " height");
  assert.ok(html.includes(png.toString("base64")), "the guide does not carry " + shot.file);
  assert.ok(html.includes(esc(build.name)), "the gallery has no name for " + build.name);

  let price = 0;
  for (const slot of catalogue.slots) {
    const id = build.items[slot];
    if (!id) {
      continue;
    }
    assert.ok(mod.byId[id], build.name + " names a part that does not exist: " + id);
    price += mod.byId[id].price;
    assert.ok(
      html.includes(esc(mod.byId[id].name)),
      "the gallery does not name " + mod.byId[id].name + " under " + build.name
    );
  }
  assert.strictEqual(shot.price, price, build.name + " price");
  assert.ok(html.includes(money(price)), "the gallery has no price for " + build.name);
  pictures += 1;
}

console.log(
  `guide: ${catalogue.items.length} parts in ${catalogue.slots.length} mounts, ${html.length} bytes, ` +
    `under the ${BUDGET} budget, no external link, no script`
);
console.log(`guide: stamp "${info.text()}", the same version as native/bolt-on-mod/Cargo.toml`);
console.log(`guide: ${pictures} gallery pictures from the real screen, ${manifest.shots[0].width}x${manifest.shots[0].height}`);
