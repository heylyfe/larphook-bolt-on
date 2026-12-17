/* Check the editor catalogue against the native plugin and against itself.
 *
 *   node verify.js
 *
 * Reads native/bolt-on-mod/src/catalogue.rs, parses SLOTS, ITEMS, FAMILIES
 * and CONFLICTS, and compares them with catalogue.json. Also checks that
 * index.html carries the same JSON, that the catalogue descriptions and slot
 * counts are valid, that the icon sheet covers every part, and that the page
 * loads no network resource.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const dir = __dirname;
const root = path.resolve(dir, "..", "..");
const nativePath = path.join(root, "native", "bolt-on-mod", "src", "catalogue.rs");
const cataloguePath = path.join(dir, "catalogue.json");
const indexPath = path.join(dir, "index.html");
const appPath = path.join(dir, "app.js");

const problems = [];
const catalogue = JSON.parse(fs.readFileSync(cataloguePath, "utf8"));
const nativeSource = fs.readFileSync(nativePath, "utf8");
const html = fs.readFileSync(indexPath, "utf8");
const app = fs.readFileSync(appPath, "utf8");

const native = parseNativeCatalogue(nativeSource);
if (!native.slots.length) {
  problems.push("native/bolt-on-mod/src/catalogue.rs has no SLOTS");
}
if (!native.items.length) {
  problems.push("native/bolt-on-mod/src/catalogue.rs has no ITEMS");
}

compare("slots", native.slots, catalogue.slots);
for (const item of catalogue.items) {
  if (!item.desc || !String(item.desc).trim()) {
    problems.push(`item has no description: ${item.id}`);
  }
}

// Every mount keeps a usable set of parts; the laser slot and the four newer
// dedicated slots have their own part and stock clear choice, so their
// minimum is two.
const DEDICATED_SLOTS = new Set(["laser", "bipod", "bayonet", "flashlight", "grenade_launcher"]);
const perSlot = new Map(catalogue.slots.map((slot) => [slot, 0]));
for (const item of catalogue.items) {
  if (!perSlot.has(item.slot)) {
    problems.push(`item ${item.id} uses an unknown slot ${item.slot}`);
  }
  perSlot.set(item.slot, (perSlot.get(item.slot) || 0) + 1);
}
for (const [slot, count] of perSlot) {
  const minimum = DEDICATED_SLOTS.has(slot) ? 2 : 6;
  if (count < minimum) {
    problems.push(`${slot} has only ${count} parts, expected at least ${minimum}`);
  }
}

const nativeById = new Map();
for (const item of native.items) {
  if (nativeById.has(item.id)) {
    problems.push(`native catalogue has two items called ${item.id}`);
  }
  nativeById.set(item.id, item);
}
const catalogueById = new Map();
for (const item of catalogue.items) {
  if (catalogueById.has(item.id)) {
    problems.push(`catalogue.json has two items called ${item.id}`);
  }
  catalogueById.set(item.id, item);
  const mod = nativeById.get(item.id);
  if (!mod) {
    problems.push(`catalogue.json has an item the native plugin does not: ${item.id}`);
    continue;
  }
  compare(`${item.id} slot`, mod.slot, item.slot);
  compare(`${item.id} price`, mod.price, item.price);
  compareEffects(item.id, mod.effect, item.effect);
}
for (const item of native.items) {
  if (!catalogueById.has(item.id)) {
    problems.push(`native catalogue has an item catalogue.json does not: ${item.id}`);
  }
}

for (const slot of catalogue.slots) {
  if (!catalogue.families[slot]) {
    problems.push(`no family list for slot ${slot}`);
  } else {
    compare(`${slot} families`, native.families[slot] || [], catalogue.families[slot]);
  }
}
for (const slot of Object.keys(native.families)) {
  if (!catalogue.slots.includes(slot)) {
    problems.push(`native catalogue has families for unknown slot ${slot}`);
  }
}
if (new Set(catalogue.slots).size !== 14 || catalogue.slots.length !== 14) {
  problems.push("slots are not fourteen unique names");
}
compare(
  "conflicts",
  native.conflicts,
  (catalogue.conflicts || []).map((pair) => [pair.a, pair.b]),
);

const embedded = readEmbeddedCatalogue(html);
if (!embedded) {
  problems.push("index.html has no catalogue block");
} else if (JSON.stringify(embedded) !== JSON.stringify(catalogue)) {
  problems.push("index.html holds a stale copy; run node embed.js");
}

if (/\b(fetch|XMLHttpRequest|WebSocket)\b/.test(app)) {
  problems.push("app.js makes a network request");
}
if (/https?:\/\//.test(html.replace(/<!--[\s\S]*?-->/g, ""))) {
  problems.push("index.html links to the network");
}
for (const id of ["family", "stance", "rounds", "slots", "stats", "changes", "net", "export", "copy", "reset"]) {
  if (!html.includes(`id="${id}"`)) {
    problems.push(`index.html has no #${id}`);
  }
}

const iconIndexPath = path.join(root, "assets", "models", "icons", "index.json");
const sheetPath = path.join(root, "assets", "models", "icons", "parts.png");
const builtPath = path.join(dir, "bolt-on-editor.html");
if (!fs.existsSync(iconIndexPath) || !fs.existsSync(sheetPath)) {
  problems.push("the icon sheet is missing; run node tools/bolt-on-models/build_icons.js");
} else {
  const sheet = fs.readFileSync(sheetPath);
  const iconIndex = JSON.parse(fs.readFileSync(iconIndexPath, "utf8"));
  if (sheet.length > 200 * 1024) {
    problems.push(`the icon sheet is ${sheet.length} bytes, over the 200 KB budget`);
  }
  for (const item of catalogue.items) {
    if (!iconIndex.icons.some((icon) => icon.id === item.id)) {
      problems.push(`no picture for ${item.id}`);
    }
  }
  if (!html.includes('id="icon-data"')) {
    problems.push("index.html has no icon-data block");
  }
  if (!html.includes('id="starter-builds"')) {
    problems.push("index.html has no starter-builds block");
  }
  if (!html.includes('id="part-card-desc"')) {
    problems.push("index.html has no description line on the part card");
  }
  if (fs.existsSync(builtPath)) {
    const built = fs.readFileSync(builtPath, "utf8");
    if (!built.includes(sheet.toString("base64"))) {
      problems.push("bolt-on-editor.html has a stale picture sheet; run node build.js");
    }
  }
  console.log(
    `pictures: ${iconIndex.icons.length} parts in one ${Math.round(sheet.length / 1024)} KiB sheet`
  );
}

if (problems.length) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log(
  `catalogue matches native/bolt-on-mod/src/catalogue.rs: ${catalogue.items.length} items, ${catalogue.slots.length} slots`
);
console.log(`index.html carries the same JSON (${JSON.stringify(catalogue).length} bytes)`);
console.log("no network calls in app.js or index.html");

function compare(what, expected, actual) {
  if (JSON.stringify(expected) !== JSON.stringify(actual)) {
    problems.push(`${what} differs: native/source has ${JSON.stringify(expected)}, catalogue has ${JSON.stringify(actual)}`);
  }
}

function compareEffects(id, nativeEffect, catalogueEffect) {
  const nativeKeys = Object.keys(nativeEffect).sort();
  const catalogueKeys = Object.keys(catalogueEffect || {}).sort();
  if (JSON.stringify(nativeKeys) !== JSON.stringify(catalogueKeys)) {
    problems.push(
      `${id}: effect keys are ${JSON.stringify(catalogueKeys)}, the native plugin has ${JSON.stringify(nativeKeys)}`
    );
    return;
  }
  for (const key of nativeKeys) {
    const nativeValue = Number(nativeEffect[key]);
    const catalogueValue = Number(catalogueEffect[key]);
    if (!Number.isFinite(catalogueValue) || Math.abs(nativeValue - catalogueValue) > 1e-6) {
      problems.push(
        `${id}: ${key} is ${catalogueValue}, the native plugin has ${nativeValue}`
      );
    }
  }
}

function readEmbeddedCatalogue(text) {
  const match = text.match(
    /<script type="application\/json" id="catalogue-data">([\s\S]*?)<\/script>/
  );
  if (!match) {
    return null;
  }
  try {
    return JSON.parse(match[1]);
  } catch (error) {
    problems.push(`index.html catalogue is not JSON: ${error.message}`);
    return null;
  }
}

/* ---- reader for the generated Rust catalogue */

function parseNativeCatalogue(text) {
  const result = { slots: [], items: [], families: {}, conflicts: [] };
  const slotsMatch = text.match(/pub const SLOTS:\s*\[&str;\s*\d+\]\s*=\s*\[([\s\S]*?)\];/);
  if (slotsMatch) {
    result.slots = [...slotsMatch[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  }
  for (const line of text.split(/\r?\n/)) {
    const item = line.match(
      /^\s*Item \{\s*id:\s*"([^"]+)",\s*slot:\s*"([^"]+)",\s*price:\s*(-?\d+),\s*effect:\s*&\[(.*?)\]\s*\},?\s*$/
    );
    if (item) {
      const effect = {};
      for (const pair of item[4].matchAll(/\(\s*"([^"]+)"\s*,\s*(-?[\d.]+)\s*\)/g)) {
        effect[pair[1]] = Number(pair[2]);
      }
      result.items.push({
        id: item[1],
        slot: item[2],
        price: Number(item[3]),
        effect,
      });
    }
  }
  const familiesMatch = text.match(
    /pub const FAMILIES:\s*&\[\(&str,\s*&\[&str\]\)\]\s*=\s*&\[\n([\s\S]*?)\n\];/
  );
  if (familiesMatch) {
    for (const row of familiesMatch[1].matchAll(
      /\(\s*"([^"]+)"\s*,\s*&\[(.*?)\]\s*\),?/g
    )) {
      result.families[row[1]] = [...row[2].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
    }
  }
  const conflictsMatch = text.match(
    /pub const CONFLICTS:\s*&\[\(&str,\s*&str\)\]\s*=\s*&\[\n([\s\S]*?)\n\];/
  );
  if (conflictsMatch) {
    for (const row of conflictsMatch[1].matchAll(
      /\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\),?/g
    )) {
      result.conflicts.push([row[1], row[2]]);
    }
  }
  return result;
}
