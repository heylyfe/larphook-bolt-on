/* Build the offline parts viewer from the same files the mod reads.
 *
 *   node tools/parts-viewer/build.js
 *
 * Reads config-attachment-models.toml, native/bolt-on-mod/src/model_key.rs,
 * native/bolt-on-mod/src/shape.rs through the ported fit rules in fit.js, the
 * part catalogue, the gun registry and the proxy model/gun catalogues.
 *
 * Writes:
 *   tools/parts-viewer/out/index.html       one self-contained offline viewer
 *   docs/preview/parts-58.png               all 58 thumbnails
 *   docs/preview/part-detail-barrel-long.png three views and fit readout
 *   docs/preview/fitted-gun-rifle.png       fitted loadout beside stock gun
 *
 * No dependency beyond Node's standard library. No network, no CDN.
 */

"use strict";

const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");

const fit = require("./fit.js");

const HERE = __dirname;
const ROOT = path.resolve(HERE, "..", "..");
const OUT_DIR = path.join(HERE, "out");
const PREVIEW_DIR = path.join(ROOT, "docs", "preview");
const CONFIG_PATH = path.join(ROOT, "config-attachment-models.toml");
const MODEL_KEY_PATH = path.join(ROOT, "native", "bolt-on-mod", "src", "model_key.rs");
const SHAPE_PATH = path.join(ROOT, "native", "bolt-on-mod", "src", "shape.rs");
const FIT_LIMITS_PATH = path.join(ROOT, "native", "bolt-on-mod", "src", "fit_limits.rs");
const MOD_CONFIG_PATH = path.join(ROOT, "config.toml");
const CATALOGUE_PATH = path.join(ROOT, "tools", "bolt-on-gui", "catalogue.json");
const GUNS_PATH = path.join(ROOT, "assets", "guns", "guns.json");
const STARTERS_PATH = path.join(ROOT, "tools", "bolt-on-gui", "starter-builds.json");
const MODEL_CATALOG_PATH = path.join(HERE, "model-catalog.json");
const GUN_PROXIES_PATH = path.join(HERE, "gun-proxies.json");
const TEMPLATE_PATH = path.join(HERE, "index.template.html");
const STYLE_PATH = path.join(HERE, "style.css");
const CLIENT_PATH = path.join(HERE, "client.js");
const FIT_PATH = path.join(HERE, "fit.js");
const TUNING_PATH = path.join(HERE, "tuning.js");

const SLOTS = ["muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint", "bipod", "bayonet", "flashlight", "grenade_launcher"];

const SLOT_COLORS = {
  muzzle: "#ff6b5e",
  barrel: "#ffb347",
  optic: "#54b8ff",
  underbarrel: "#52d1b8",
  laser: "#ff4d6d",
  magazine: "#c58be8",
  stock: "#8bcf6a",
  ammo: "#f2d45c",
  charm: "#ff8fc7",
  paint: "#a9b4c2",
};

function readText(file) {
  return fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n");
}

function json(file) {
  return JSON.parse(readText(file));
}

/* ------------------------------------------------------------------ TOML rows */

function stripComment(line) {
  let inString = false;
  let escaped = false;
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (ch === "\\" && inString) {
      escaped = true;
      continue;
    }
    if (ch === '"') {
      inString = !inString;
    } else if (ch === "#" && !inString) {
      return line.slice(0, i);
    }
  }
  return line;
}

function bracketBalance(text) {
  let balance = 0;
  let inString = false;
  let escaped = false;
  for (const ch of text) {
    if (escaped) {
      escaped = false;
      continue;
    }
    if (ch === "\\" && inString) {
      escaped = true;
      continue;
    }
    if (ch === '"') {
      inString = !inString;
    } else if (!inString) {
      if (ch === "[" || ch === "{") balance += 1;
      else if (ch === "]" || ch === "}") balance -= 1;
    }
  }
  return balance;
}

function unquote(text) {
  const value = text.trim();
  if (value.startsWith('"') && value.endsWith('"')) {
    return value.slice(1, -1).replace(/\\"/g, '"').replace(/\\\\/g, "\\");
  }
  return value;
}

/* Read [models] from the same TOML subset runtime's parse_attachment_model_table
 * accepts. Returns part id -> raw row value in file order. */
function parseModelTable(text) {
  const lines = text.split("\n");
  const rows = [];
  let inModels = false;
  for (let i = 0; i < lines.length; i += 1) {
    const clean = stripComment(lines[i]).trim();
    if (!clean) continue;
    if (clean.startsWith("[")) {
      inModels = clean === "[models]";
      continue;
    }
    if (!inModels) continue;
    const eq = clean.indexOf("=");
    if (eq < 0) continue;
    const key = unquote(clean.slice(0, eq));
    let value = clean.slice(eq + 1).trim();
    while (bracketBalance(value) > 0 && i + 1 < lines.length) {
      i += 1;
      const next = stripComment(lines[i]).trim();
      if (next) value += " " + next;
    }
    rows.push([key, value]);
  }
  return rows;
}

function splitTopLevel(text, separator) {
  const parts = [];
  let current = "";
  let depth = 0;
  let inString = false;
  let escaped = false;
  for (const ch of text) {
    if (escaped) {
      current += ch;
      escaped = false;
      continue;
    }
    if (ch === "\\" && inString) {
      current += ch;
      escaped = true;
      continue;
    }
    if (ch === '"') {
      inString = !inString;
      current += ch;
      continue;
    }
    if (!inString) {
      if (ch === "[" || ch === "{") depth += 1;
      else if (ch === "]" || ch === "}") depth -= 1;
      if (ch === separator && depth === 0) {
        parts.push(current.trim());
        current = "";
        continue;
      }
    }
    current += ch;
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

function numberList(text, expected) {
  const trimmed = text.trim();
  if (!trimmed.startsWith("[") || !trimmed.endsWith("]")) {
    throw new Error(`not a number list: ${trimmed}`);
  }
  const values = splitTopLevel(trimmed.slice(1, -1), ",").map((part) =>
    Number(part.trim().replace(/_/g, ""))
  );
  if (values.length !== expected || values.some((value) => !Number.isFinite(value))) {
    throw new Error(`expected ${expected} finite numbers, got ${trimmed}`);
  }
  return values;
}

function parseTint(text) {
  const trimmed = text.trim();
  if (trimmed.startsWith("[")) {
    const inner = trimmed.slice(1, -1);
    const parts = splitTopLevel(inner, ",").map((part) => Number(part.trim()));
    const values = parts.length === 3 ? [...parts, 1] : parts;
    if (values.length !== 4 || values.some((value) => !Number.isFinite(value))) {
      throw new Error(`bad tint ${trimmed}`);
    }
    return values.map((value) => Math.min(1, Math.max(0, value)));
  }
  const hex = unquote(trimmed).replace(/^#/, "");
  if ((hex.length === 6 || hex.length === 8) && /^[0-9a-fA-F]+$/.test(hex)) {
    const channel = (start) => parseInt(hex.slice(start, start + 2), 16) / 255;
    return [channel(0), channel(2), channel(4), hex.length === 8 ? channel(6) : 1];
  }
  throw new Error(`bad tint ${trimmed}`);
}

function normalizeQuaternion(values) {
  const length = Math.hypot(values[0], values[1], values[2], values[3]);
  if (!Number.isFinite(length) || length < 1e-8) {
    throw new Error("rotation quaternion has zero length");
  }
  return values.map((value) => value / length);
}

function parseRecipeRow(raw) {
  const trimmed = raw.trim();
  if (trimmed.startsWith("[")) {
    if (!trimmed.endsWith("]")) throw new Error("recipe array has no closing ]");
    const inner = trimmed.slice(1, -1);
    if (!inner.trim()) throw new Error("recipe array is empty");
    const specs = splitTopLevel(inner, ",").filter(Boolean).map(parseInlineSpec);
    if (!specs.length) throw new Error("recipe has no models");
    if (specs.length > fit.MAX_RECIPE_MODELS) {
      throw new Error(`recipe has ${specs.length} models; limit is ${fit.MAX_RECIPE_MODELS}`);
    }
    return specs;
  }
  const model = unquote(trimmed);
  if (!model) throw new Error("empty model row");
  if (model.toLowerCase() === "auto") throw new Error("auto is not a game model");
  return [
    {
      model,
      offset: [0, 0, 0],
      rotation: fit.identityRotation(),
      scale: 1,
      tint: fit.defaultTint(),
    },
  ];
}

function parseInlineSpec(text) {
  const trimmed = text.trim();
  if (!trimmed.startsWith("{") || !trimmed.endsWith("}")) {
    throw new Error(`not a recipe model: ${trimmed}`);
  }
  const spec = {
    model: "",
    offset: [0, 0, 0],
    rotation: fit.identityRotation(),
    scale: 1,
    tint: fit.defaultTint(),
  };
  for (const field of splitTopLevel(trimmed.slice(1, -1), ",")) {
    const eq = field.indexOf("=");
    if (eq < 0) throw new Error(`recipe field has no =: ${field}`);
    const name = unquote(field.slice(0, eq));
    const value = field.slice(eq + 1).trim();
    if (name === "model") {
      spec.model = unquote(value);
    } else if (name === "offset") {
      spec.offset = numberList(value, 3);
    } else if (name === "rotation") {
      spec.rotation = normalizeQuaternion(numberList(value, 4));
    } else if (name === "scale") {
      const scale = Number(value.replace(/_/g, ""));
      if (!Number.isFinite(scale) || scale <= 0) {
        throw new Error("recipe scale must be finite and above zero");
      }
      spec.scale = scale;
    } else if (name === "tint") {
      spec.tint = parseTint(value);
    } else {
      throw new Error(`unknown recipe field ${name}`);
    }
  }
  if (!spec.model) throw new Error("recipe model row has no model");
  if (spec.model.toLowerCase() === "auto") throw new Error("auto is not a game model");
  return spec;
}

/* ----------------------------------------------------------- runtime sources */

function parseRuntimeModelNames() {
  const text = readText(MODEL_KEY_PATH);
  const block = text.match(/pub const GAME_MODEL_NAMES: &\[&str\] = &\[([\s\S]*?)\];/);
  if (!block) throw new Error("GAME_MODEL_NAMES not found in model_key.rs");
  return [...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
}

function parseRuntimeModelGroups() {
  const text = readText(MODEL_KEY_PATH);
  const block = text.match(/pub const MODEL_CATALOG: &\[CatalogGroup\] = &\[([\s\S]*?)\n\];/);
  if (!block) throw new Error("MODEL_CATALOG not found in model_key.rs");
  const groups = {};
  const pattern = /CatalogGroup\s*\{\s*group:\s*ModelGroup::([A-Za-z0-9_]+),\s*names:\s*&\[([\s\S]*?)\],\s*\}/g;
  for (const match of block[1].matchAll(pattern)) {
    const group = match[1];
    for (const name of [...match[2].matchAll(/"([^"]+)"/g)].map((entry) => entry[1])) {
      groups[name] = group;
    }
  }
  return groups;
}

/* MurmurHash3_x64_128 low 64 bits, matching model_key::model_key64. */
function modelKey64(name) {
  const MASK = (1n << 64n) - 1n;
  const C1 = 0x87c37b91114253d5n;
  const C2 = 0x4cf5ad432745937fn;
  const rotl = (value, amount) => ((value << amount) | (value >> (64n - amount))) & MASK;
  const fmix = (value) => {
    let v = value;
    v ^= v >> 33n;
    v = (v * 0xff51afd7ed558ccdn) & MASK;
    v ^= v >> 33n;
    v = (v * 0xc4ceb9fe1a85ec53n) & MASK;
    v ^= v >> 33n;
    return v & MASK;
  };
  const folded = [];
  for (const ch of Buffer.from(name, "utf8")) {
    if (ch >= 65 && ch <= 90) folded.push(ch + 32);
    else if (ch === 92) folded.push(47);
    else folded.push(ch);
  }
  const data = Buffer.from(folded);
  let h1 = 0n;
  let h2 = 0n;
  const full = Math.floor(data.length / 16);
  for (let chunk = 0; chunk < full; chunk += 1) {
    let k1 = data.readBigUInt64LE(chunk * 16);
    let k2 = data.readBigUInt64LE(chunk * 16 + 8);
    k1 = (k1 * C1) & MASK;
    k1 = rotl(k1, 31n);
    k1 = (k1 * C2) & MASK;
    h1 ^= k1;
    h1 = rotl(h1, 27n);
    h1 = (h1 + h2) & MASK;
    h1 = (h1 * 5n + 0x52dce729n) & MASK;
    k2 = (k2 * C2) & MASK;
    k2 = rotl(k2, 33n);
    k2 = (k2 * C1) & MASK;
    h2 ^= k2;
    h2 = rotl(h2, 31n);
    h2 = (h2 + h1) & MASK;
    h2 = (h2 * 5n + 0x38495ab5n) & MASK;
  }
  let k1 = 0n;
  let k2 = 0n;
  const tail = data.subarray(full * 16);
  for (let index = 0; index < tail.length; index += 1) {
    if (index < 8) k1 |= BigInt(tail[index]) << BigInt(8 * index);
    else k2 |= BigInt(tail[index]) << BigInt(8 * (index - 8));
  }
  if (tail.length) {
    if (tail.length > 8) {
      k2 = (k2 * C2) & MASK;
      k2 = rotl(k2, 33n);
      k2 = (k2 * C1) & MASK;
      h2 ^= k2;
    }
    k1 = (k1 * C1) & MASK;
    k1 = rotl(k1, 31n);
    k1 = (k1 * C2) & MASK;
    h1 ^= k1;
  }
  const len = BigInt(data.length);
  h1 ^= len;
  h2 ^= len;
  h1 = (h1 + h2) & MASK;
  h2 = (h2 + h1) & MASK;
  h1 = fmix(h1);
  h2 = fmix(h2);
  return (h1 + h2) & MASK;
}

function keyHex(name) {
  return modelKey64(name).toString(16).toUpperCase().padStart(16, "0");
}

function parseRuntimeFitConstants() {
  const text = readText(SHAPE_PATH);
  const limitsText = readText(FIT_LIMITS_PATH);
  const targetBlock = text.match(/pub fn slot_target_size\(slot: &str, gun_size: \[f32; 3\]\) -> \[f32; 3\] \{([\s\S]*?)\n\}/);
  if (!targetBlock) throw new Error("target-size table not found in shape.rs");
  const limits = {};
  for (const match of limitsText.matchAll(/\("([a-z_]+)",\s*([-0-9.]+),\s*([-0-9.]+)\)/g)) {
    limits[match[1]] = [Number(match[2]), Number(match[3])];
  }
  const fallback = limitsText.match(/DEFAULT_SCALE_LIMITS:\s*\(f32,\s*f32\)\s*=\s*\(([-0-9.]+),\s*([-0-9.]+)\)/);
  if (!fallback) throw new Error("DEFAULT_SCALE_LIMITS not found in fit_limits.rs");
  limits.other = [Number(fallback[1]), Number(fallback[2])];
  const targets = {};
  for (const match of targetBlock[1].matchAll(/"([a-z_]+)"\s*=>\s*\[([^\]]+)\]/g)) {
    const values = match[2].split(",").map((part) => {
      const number = part.trim().match(/^([0-9.]+)\s*\*\s*(length|height|width)$/);
      if (!number) throw new Error(`bad slot_target_size arm: ${part}`);
      return { factor: Number(number[1]), axis: number[2] };
    });
    targets[match[1]] = values;
  }
  const targetFallback = targetBlock[1].match(/_\s*=>\s*\[([^\]]+)\]/);
  if (targetFallback) {
    targets.other = targetFallback[1].split(",").map((part) => {
      const number = part.trim().match(/^([0-9.]+)\s*\*\s*(length|height|width)$/);
      if (!number) throw new Error(`bad slot_target_size default: ${part}`);
      return { factor: Number(number[1]), axis: number[2] };
    });
  }
  const maxRecipe = text.match(/MAX_RECIPE_MODELS/);
  void maxRecipe;
  return { limits, targets };
}

function parseRuntimeMaxRecipe() {
  const text = readText(MODEL_KEY_PATH);
  const match = text.match(/pub const MAX_RECIPE_MODELS:\s*usize\s*=\s*(\d+);/);
  if (!match) throw new Error("MAX_RECIPE_MODELS not found in model_key.rs");
  return Number(match[1]);
}

/* Count used model boxes that are real vs proxy for the viewer coverage line. */
function coverageFor(modelCatalog, usedNames) {
  const names = usedNames ? [...usedNames] : Object.keys(modelCatalog);
  let real = 0;
  for (const name of names) {
    const entry = modelCatalog[name];
    if (entry && entry.source === "real") real += 1;
  }
  const total = names.length;
  return {
    total,
    real,
    proxy: total - real,
    line: `${real} of ${total} models have real boxes`,
  };
}

/* Build the rows the viewer shows, with keys and per-family fits. */
function buildData() {
  const runtimeNames = parseRuntimeModelNames();
  const runtimeNameSet = new Set(runtimeNames);
  const runtimeGroups = parseRuntimeModelGroups();
  const runtimeFit = parseRuntimeFitConstants();
  const maxRecipeModels = parseRuntimeMaxRecipe();

  const rawCatalog = json(MODEL_CATALOG_PATH);
  const modelCatalog = {};
  for (const [name, entry] of Object.entries(rawCatalog.models)) {
    const box = fit.boundsFromEntry(entry, name);
    const min = box.min;
    const max = box.max;
    const dims = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    modelCatalog[name] = {
      source: box.source,
      group: entry.group,
      runtimeGroup: runtimeGroups[name] || "Unknown",
      dims,
      min,
      max,
      note: entry.note || "",
    };
  }

  const gunProxies = json(GUN_PROXIES_PATH).families;
  const families = {};
  for (const [name, proxy] of Object.entries(gunProxies)) {
    families[name] = {
      min: proxy.min.slice(),
      max: proxy.max.slice(),
      label: proxy.label,
    };
  }

  const catalogue = json(CATALOGUE_PATH);
  const itemById = new Map(catalogue.items.map((item) => [item.id, item]));
  const guns = json(GUNS_PATH);
  const starters = json(STARTERS_PATH);

  const rows = parseModelTable(readText(CONFIG_PATH));
  const parts = rows.map(([id, raw]) => {
    const specRows = parseRecipeRow(raw);
    const item = itemById.get(id);
    const slot = id.split(".")[0];
    const recipe = specRows.map((spec) => {
      if (!runtimeNameSet.has(spec.model)) {
        throw new Error(`${id}: ${spec.model} is not in GAME_MODEL_NAMES`);
      }
      const box = modelCatalog[spec.model];
      if (!box) throw new Error(`${id}: no model catalog entry for ${spec.model}`);
      return {
        model: spec.model,
        key: keyHex(spec.model),
        offset: spec.offset.slice(),
        rotation: spec.rotation.slice(),
        scale: spec.scale,
        tint: spec.tint.slice(),
      };
    });
    const fits = {};
    for (const [familyName, gun] of Object.entries(families)) {
      try {
        const result = fit.fitPartRecipe(
          slot,
          gun,
          recipe.map((spec) => {
            const box = modelCatalog[spec.model];
            return {
              name: spec.model,
              key: spec.key,
              offset: spec.offset,
              rotation: spec.rotation,
              scale: spec.scale,
              tint: spec.tint,
              bounds: { min: box.min, max: box.max },
              boundsSource: box.source,
            };
          }),
        );
        fits[familyName] = result;
      } catch (error) {
        fits[familyName] = { ok: false, error: error.message };
      }
    }
    return {
      id,
      slot,
      displayName: item ? item.name : id,
      description: item ? item.desc || "" : "",
      price: item ? item.price : 0,
      recipes: recipe,
      fits,
    };
  });

  const gunList = guns.guns.map((entry) => {
    const group = guns.classes[entry.class];
    const family = group.family || (entry.class === "stun" ? "pistol" : "shotgun");
    return {
      id: entry.id,
      name: entry.name,
      className: entry.class,
      classLabel: group.name,
      family,
      familyIsProxy: !group.family,
      slots: group.slots.slice(),
      deny: group.deny.concat(entry.deny || []),
    };
  });

  const usedModels = new Set();
  for (const part of parts) {
    for (const spec of part.recipes) usedModels.add(spec.model);
  }
  const coverage = coverageFor(modelCatalog, usedModels);

  const slotLimits = {};
  for (const slot of SLOTS) {
    slotLimits[slot] = runtimeFit.limits[slot] || runtimeFit.limits.other;
  }
  slotLimits.other = runtimeFit.limits.other;
  const targetFactors = {};
  for (const slot of SLOTS) {
    targetFactors[slot] = runtimeFit.targets[slot] || runtimeFit.targets.other;
  }

  return {
    schema: 1,
    about:
      "Offline preview built from config-attachment-models.toml, model_key.rs, shape.rs and model-catalog.json. Model boxes answer to catalog source=real when imported from the in-game box dump, otherwise they are proxies; gun boxes are proxies. The fit maths matches the mod, but scale and offset readouts are not in-game measurements.",
    generatedFrom: {
      config_sha256: crypto.createHash("sha256").update(readText(CONFIG_PATH)).digest("hex"),
      model_key_sha256: crypto.createHash("sha256").update(readText(MODEL_KEY_PATH)).digest("hex"),
      shape_sha256: crypto.createHash("sha256").update(readText(SHAPE_PATH)).digest("hex"),
      fit_limits_sha256: crypto.createHash("sha256").update(readText(FIT_LIMITS_PATH)).digest("hex"),
    },
    rules: {
      maxRecipeModels,
      slotScaleLimits: slotLimits,
      slotTargetFactors: targetFactors,
      maxRecipeModelsRuntime: parseRuntimeMaxRecipe(),
    },
    slots: SLOTS,
    slotColors: SLOT_COLORS,
    // Raw shipped files let the offline fit editor import, edit and export
    // without a server. The first line of the config export is ready to drop in.
    configFile: readText(CONFIG_PATH),
    configTomlFile: readText(MOD_CONFIG_PATH),
    coverage,
    families,
    modelCatalog,
    parts,
    guns: gunList,
    classes: Object.fromEntries(
      Object.entries(guns.classes).map(([key, value]) => [
        key,
        { name: value.name, family: value.family, slots: value.slots, deny: value.deny },
      ]),
    ),
    starterBuilds: starters.builds,
    defaultGun: "hillinger-m306",
    defaultStarter: "starter-quiet",
  };
}

function roundDeep(value, digits = 6) {
  if (typeof value === "number") {
    if (!Number.isFinite(value)) return value;
    const factor = 10 ** digits;
    return Math.round(value * factor) / factor;
  }
  if (Array.isArray(value)) return value.map((entry) => roundDeep(entry, digits));
  if (value && typeof value === "object") {
    const out = {};
    for (const [key, entry] of Object.entries(value)) out[key] = roundDeep(entry, digits);
    return out;
  }
  return value;
}

function buildHtml(data) {
  const template = readText(TEMPLATE_PATH);
  const style = readText(STYLE_PATH);
  const client = readText(CLIENT_PATH);
  const fitJs = readText(FIT_PATH);
  const tuning = readText(TUNING_PATH);
  const compact = JSON.stringify(roundDeep(data, 8)).replace(/</g, "\\u003c");
  let html = template;
  html = html.replace("/*__STYLE__*/", () => style);
  html = html.replace("/*__DATA__*/", () => compact);
  html = html.replace("/*__FIT__*/", () => fitJs);
  html = html.replace("/*__TUNING__*/", () => tuning);
  html = html.replace("/*__CLIENT__*/", () => client);
  const external = html.match(/(?:src|href)\s*=\s*["'][^"'#]+\.(?:js|css|png|jpg|json)/g);
  if (external) throw new Error(`viewer still links to external files: ${external.join(", ")}`);
  if (/https?:\/\//.test(html)) throw new Error("viewer contains an external URL");
  return html;
}

function build() {
  const data = buildData();
  const html = buildHtml(data);
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const outFile = path.join(OUT_DIR, "index.html");
  fs.writeFileSync(outFile, html.replace(/\r\n/g, "\n"));
  const pngs = require("./png.js").buildPreviews(data, PREVIEW_DIR);
  return { data, html, outFile, pngs };
}

if (require.main === module) {
  const result = build();
  console.log(
    `wrote ${path.relative(ROOT, result.outFile)} (${result.html.length} bytes, ` +
      `${result.data.parts.length} parts, ${result.data.parts.reduce((sum, part) => sum + part.recipes.length, 0)} recipe models)`
  );
  for (const entry of result.pngs) {
    console.log(`wrote ${path.relative(ROOT, entry.file)} (${entry.bytes} bytes, ${entry.width}x${entry.height})`);
  }
}

module.exports = {
  build,
  buildData,
  buildHtml,
  parseModelTable,
  parseRecipeRow,
  parseRuntimeModelNames,
  parseRuntimeModelGroups,
  parseRuntimeFitConstants,
  parseRuntimeMaxRecipe,
  coverageFor,
  modelKey64,
  keyHex,
  ROOT,
  HERE,
  OUT_DIR,
  PREVIEW_DIR,
  CONFIG_PATH,
  MODEL_KEY_PATH,
  SHAPE_PATH,
  FIT_LIMITS_PATH,
  CATALOGUE_PATH,
  GUNS_PATH,
  STARTERS_PATH,
  MODEL_CATALOG_PATH,
  GUN_PROXIES_PATH,
  SLOTS,
  SLOT_COLORS,
};
