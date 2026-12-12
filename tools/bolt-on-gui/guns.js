/* The gun registry, for the build scripts and the tests (Node only).
 *
 * assets/guns/guns.json is the one place a gun is written down. This module
 * reads it, works out each class's average sound, checks it, and writes the
 * two copies the mod and the page carry:
 *
 *   - the GUNS block in main.lua (the Lua sandbox has no JSON decoder and no
 *     `load`, so the data goes in as a table, between two marker lines);
 *   - the `guns` key of catalogue.json, which embed.js puts in the page.
 *
 *   const guns = require("./guns.js");
 *   guns.load();            // guns.json, with the class averages filled in
 *   guns.problems(reg, cat) // what is wrong with it, as sentences
 *   guns.luaBlock(reg)      // the text between the markers in main.lua
 */

"use strict";

const fs = require("node:fs");
const path = require("node:path");

const root = path.resolve(__dirname, "..", "..");
const registryPath = path.join(root, "assets", "guns", "guns.json");
const mainPath = path.join(root, "main.lua");

const START = "-- GUNS:START";
const END = "-- GUNS:END";
const FAMILIES = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];

function round(value, digits) {
  const scale = 10 ** digits;
  return Math.round(value * scale) / scale;
}

function median(list) {
  const sorted = list.slice().sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/// The average of some measured guns: each band share averaged and made to
/// add to one, the centroid averaged, and the decay the median of the decays
/// that were seen to cross -20 dB (a cut-off burst only gives a lower bound).
function average(sounds, ids, basis) {
  const bands = [0, 1, 2, 3].map(
    (band) => sounds.reduce((sum, sound) => sum + sound.bands[band], 0) / sounds.length,
  );
  const total = bands.reduce((sum, value) => sum + value, 0);
  const crossed = sounds.filter((sound) => !sound.decay_censored).map((sound) => sound.decay_ms);
  const decays = crossed.length ? crossed : sounds.map((sound) => sound.decay_ms);
  return {
    bands: bands.map((value) => round(value / total, 4)),
    centroid_hz: Math.round(sounds.reduce((sum, sound) => sum + sound.centroid_hz, 0) / sounds.length),
    decay_ms: Math.round(median(decays)),
    decay_censored: crossed.length === 0,
    basis,
    from: ids,
  };
}

/// Each class's fallback sound. A class with measured guns averages them; a
/// class with none (the thrown items) averages every measured gun, and says
/// so in `basis`.
function fallbacks(registry) {
  const measured = registry.guns.filter((gun) => gun.sound);
  const out = {};
  for (const name of Object.keys(registry.classes)) {
    const own = measured.filter((gun) => gun.class === name);
    const list = own.length ? own : measured;
    out[name] = average(
      list.map((gun) => gun.sound),
      list.map((gun) => gun.id),
      own.length ? "class-average" : "all-measured-average",
    );
  }
  return out;
}

/// guns.json as written, with every class's `sound_fallback` worked out.
function withFallbacks(registry) {
  const next = JSON.parse(JSON.stringify(registry));
  const worked = fallbacks(next);
  for (const name of Object.keys(next.classes)) {
    next.classes[name].sound_fallback = worked[name];
  }
  return next;
}

function read() {
  return JSON.parse(fs.readFileSync(registryPath, "utf8"));
}

function load() {
  return withFallbacks(read());
}

/// Everything wrong with the registry, as sentences. `catalogue` is
/// catalogue.json, for the slot names and the item ids.
function problems(registry, catalogue) {
  const out = [];
  const items = new Set(catalogue.items.map((item) => item.id));
  const slots = new Set(catalogue.slots);
  const ids = new Set();
  for (const [name, group] of Object.entries(registry.classes)) {
    if (group.family !== null && !FAMILIES.includes(group.family)) {
      out.push(`class ${name}: unknown family ${group.family}`);
    }
    for (const slot of group.slots) {
      if (!slots.has(slot)) {
        out.push(`class ${name}: unknown slot ${slot}`);
      } else if (group.family !== null && !catalogue.families[slot].includes(group.family)) {
        out.push(`class ${name}: slot ${slot} is not open to the ${group.family} family`);
      }
    }
    for (const id of group.deny) {
      if (!items.has(id)) {
        out.push(`class ${name}: denies an unknown item ${id}`);
      }
    }
    if (!["carbine", "rifle", "marksman"].includes(group.placeholder)) {
      out.push(`class ${name}: no stand-in model called ${group.placeholder}`);
    }
  }
  for (const gun of registry.guns) {
    if (ids.has(gun.id)) {
      out.push(`two guns are called ${gun.id}`);
    }
    ids.add(gun.id);
    if (FAMILIES.includes(gun.id)) {
      out.push(`gun id ${gun.id} is also a family name, so a fit call could not tell them apart`);
    }
    if (!/^[a-z0-9][a-z0-9-]*$/.test(gun.id)) {
      out.push(`gun id ${gun.id} is not a-z, 0-9 and -`);
    }
    if (!/^[\x20-\x7e]+$/.test(gun.name) || /["\\]/.test(gun.name)) {
      out.push(`gun ${gun.id}: the name must be plain printable ASCII with no quote or backslash`);
    }
    if (!registry.classes[gun.class]) {
      out.push(`gun ${gun.id}: unknown class ${gun.class}`);
    }
    for (const id of gun.deny) {
      if (!items.has(id)) {
        out.push(`gun ${gun.id}: denies an unknown item ${id}`);
      }
    }
    if (gun.sound) {
      const sum = gun.sound.bands.reduce((total, value) => total + value, 0);
      if (gun.sound.bands.length !== 4 || Math.abs(sum - 1) > 0.002) {
        out.push(`gun ${gun.id}: four band shares that add to 1 (they add to ${sum.toFixed(4)})`);
      }
      if (!(gun.sound.centroid_hz > 0) || !(gun.sound.decay_ms > 0)) {
        out.push(`gun ${gun.id}: no centroid or decay`);
      }
      if (!["R1", "R2"].includes(gun.sound.source)) {
        out.push(`gun ${gun.id}: the sound has no source`);
      }
    }
  }
  const cases = registry.sound_cases.map((entry) => entry.case);
  if (!cases.includes(registry.sound_default)) {
    out.push(`the default sound ${registry.sound_default} is not a case`);
  }
  for (const rule of registry.sound_rules) {
    if (!cases.includes(rule.case)) {
      out.push(`a sound rule names an unknown case ${rule.case}`);
    }
    for (const id of rule.items) {
      if (!items.has(id) || !id.startsWith(rule.slot + ".")) {
        out.push(`a sound rule names ${id}, which is not a ${rule.slot} part`);
      }
    }
  }
  for (const name of cases) {
    const rule = registry.sound_transforms[name];
    if (!rule || rule.bands.length !== 4 || !(rule.decay > 0) || !(rule.level > 0)) {
      out.push(`case ${name} has no transform`);
    }
  }
  for (const family of FAMILIES) {
    if (!registry.classes[registry.family_class[family]]) {
      out.push(`family ${family} has no class`);
    }
  }
  return out;
}

// ---- The Lua block

function luaString(text) {
  return JSON.stringify(String(text));
}

function luaNumber(value) {
  if (!Number.isFinite(value)) {
    throw new Error(`not a number: ${value}`);
  }
  return String(value);
}

function luaList(list, write) {
  return "{ " + list.map(write).join(", ") + (list.length ? " }" : "}");
}

function luaSound(sound) {
  if (!sound) {
    return "nil";
  }
  const fields = [
    `bands = ${luaList(sound.bands, luaNumber)}`,
    `centroid_hz = ${luaNumber(sound.centroid_hz)}`,
    `decay_ms = ${luaNumber(sound.decay_ms)}`,
    `decay_censored = ${sound.decay_censored ? "true" : "false"}`,
  ];
  if (sound.basis) {
    fields.push(`basis = ${luaString(sound.basis)}`);
  }
  if (sound.source) {
    fields.push(`source = ${luaString(sound.source)}`);
  }
  return "{ " + fields.join(", ") + " }";
}

/// The GUNS block for main.lua, markers included.
function luaBlock(registry) {
  const lines = [
    START,
    "-- Generated from assets/guns/guns.json by tools/bolt-on-gui/embed.js. Do not",
    "-- edit by hand: change guns.json, then run `node tools/bolt-on-gui/embed.js`.",
    "-- The class table (slots and refused parts) is a judgement, not a fact about",
    "-- the game: docs/GUNS.md gives the reasons. Sound numbers are measured from",
    "-- gameplay video; a gun without them uses its class average, marked as such.",
    "local GUN_CLASSES = {",
  ];
  for (const [name, group] of Object.entries(registry.classes)) {
    lines.push(`    [${luaString(name)}] = {`);
    lines.push(`        name = ${luaString(group.name)},`);
    lines.push(`        family = ${group.family === null ? "nil" : luaString(group.family)},`);
    lines.push(`        placeholder = ${luaString(group.placeholder)},`);
    lines.push(`        slots = ${luaList(group.slots, luaString)},`);
    lines.push(`        deny = ${luaList(group.deny, luaString)},`);
    lines.push(`        sound = ${luaSound(group.sound_fallback)},`);
    lines.push("    },");
  }
  lines.push("}");
  lines.push("");
  lines.push("local GUN_LIST = {");
  for (const gun of registry.guns) {
    lines.push(
      `    { id = ${luaString(gun.id)}, name = ${luaString(gun.name)}, class = ${luaString(gun.class)}, ` +
        `deny = ${luaList(gun.deny, luaString)},`,
    );
    lines.push(`        sound = ${luaSound(gun.sound)} },`);
  }
  lines.push("}");
  lines.push("");
  lines.push("local FAMILY_CLASS = {");
  for (const family of FAMILIES) {
    lines.push(`    ${family} = ${luaString(registry.family_class[family])},`);
  }
  lines.push("}");
  lines.push("");
  lines.push("local SOUND_RULES = {");
  for (const rule of registry.sound_rules) {
    lines.push(
      `    { slot = ${luaString(rule.slot)}, items = ${luaList(rule.items, luaString)}, case = ${luaString(rule.case)} },`,
    );
  }
  lines.push("}");
  lines.push(`local SOUND_DEFAULT = ${luaString(registry.sound_default)}`);
  lines.push("");
  lines.push("-- Fixed rules, not measurements: no recording pairs a gun with and without");
  lines.push("-- the part. docs/SOUNDS.md says why each number is what it is.");
  lines.push("local SOUND_TRANSFORMS = {");
  for (const entry of registry.sound_cases) {
    const rule = registry.sound_transforms[entry.case];
    lines.push(
      `    [${luaString(entry.case)}] = { bands = ${luaList(rule.bands, luaNumber)}, ` +
        `decay = ${luaNumber(rule.decay)}, level = ${luaNumber(rule.level)} },`,
    );
  }
  lines.push("}");
  lines.push(`local BAND_MEANS = ${luaList(registry.band_means_hz, luaNumber)}`);
  lines.push(END);
  return lines.join("\n");
}

/// main.lua with its GUNS block replaced by `block`.
function withBlock(source, block) {
  const from = source.indexOf(START);
  const to = source.indexOf(END);
  if (from === -1 || to === -1 || to < from) {
    throw new Error("main.lua is missing the GUNS:START and GUNS:END markers");
  }
  return source.slice(0, from) + block + source.slice(to + END.length);
}

/// The GUNS block as it stands in main.lua now.
function currentBlock(source) {
  const from = source.indexOf(START);
  const to = source.indexOf(END);
  if (from === -1 || to === -1 || to < from) {
    return null;
  }
  return source.slice(from, to + END.length).replace(/\r\n/g, "\n");
}

module.exports = {
  registryPath,
  mainPath,
  FAMILIES,
  read,
  load,
  fallbacks,
  withFallbacks,
  problems,
  luaBlock,
  withBlock,
  currentBlock,
};
