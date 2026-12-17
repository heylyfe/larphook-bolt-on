/* Fail if the offline viewer and the mod's runtime data drift apart.
 *
 *   node tools/parts-viewer/check.js
 *
 * Reads config-attachment-models.toml, native/bolt-on-mod/src/model_key.rs
 * and native/bolt-on-mod/src/shape.rs independently of the generator, then
 * compares the data embedded in tools/parts-viewer/out/index.html against
 * them: part ids, every recipe row, every model name and key, every scale
 * clamp and target factor, and all fitted boxes. Also checks the HTML is
 * self-contained and the docs/preview PNG pages are present.
 *
 * No browser, no server, no extra dependency.
 */

"use strict";

const assert = require("node:assert");
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");

const fit = require("./fit.js");
const tuning = require("./tuning.js");
const tuningTests = require("./test-tuning.js");

const HERE = __dirname;
const ROOT = path.resolve(HERE, "..", "..");
const CONFIG = path.join(ROOT, "config-attachment-models.toml");
const MODEL_KEY = path.join(ROOT, "native", "bolt-on-mod", "src", "model_key.rs");
const SHAPE = path.join(ROOT, "native", "bolt-on-mod", "src", "shape.rs");
const FIT_LIMITS = path.join(ROOT, "native", "bolt-on-mod", "src", "fit_limits.rs");
const EXPORT_FIXTURE = path.join(HERE, "export-fixture.toml");
const CATALOGUE = path.join(ROOT, "tools", "bolt-on-gui", "catalogue.json");
const GUNS = path.join(ROOT, "assets", "guns", "guns.json");
const MODEL_CATALOG = path.join(HERE, "model-catalog.json");
const GUN_PROXIES = path.join(HERE, "gun-proxies.json");
const HTML = path.join(HERE, "out", "index.html");
const PREVIEW = path.join(ROOT, "docs", "preview");

const SLOTS = ["muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint", "bipod", "bayonet", "flashlight", "grenade_launcher"];
const results = [];
const check = (name, ok, detail) => {
  results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
};
const step = (name, run) => {
  try {
    const detail = run();
    check(name, true, detail);
  } catch (error) {
    check(name, false, error.message.split("\n")[0]);
  }
};

const read = (file) => fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n");
const sha256 = (file) => crypto.createHash("sha256").update(read(file)).digest("hex");

/* ---------------------------------------------------------------- independent parsers */

function splitTop(text, separator) {
  const out = [];
  let current = "";
  let depth = 0;
  let quote = false;
  let escaped = false;
  for (const ch of text) {
    if (escaped) {
      current += ch;
      escaped = false;
      continue;
    }
    if (ch === "\\" && quote) {
      current += ch;
      escaped = true;
      continue;
    }
    if (ch === '"') {
      quote = !quote;
      current += ch;
      continue;
    }
    if (!quote) {
      if (ch === "[" || ch === "{") depth += 1;
      if (ch === "]" || ch === "}") depth -= 1;
      if (ch === separator && depth === 0) {
        out.push(current.trim());
        current = "";
        continue;
      }
    }
    current += ch;
  }
  if (current.trim()) out.push(current.trim());
  return out;
}

function noComment(line) {
  let quote = false;
  let escaped = false;
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (escaped) {
      escaped = false;
      continue;
    }
    if (ch === "\\" && quote) {
      escaped = true;
      continue;
    }
    if (ch === '"') quote = !quote;
    else if (ch === "#" && !quote) return line.slice(0, i);
  }
  return line;
}

function countBrackets(text) {
  let depth = 0;
  let quote = false;
  for (const ch of text) {
    if (ch === '"') quote = !quote;
    else if (!quote) {
      if (ch === "[" || ch === "{") depth += 1;
      if (ch === "]" || ch === "}") depth -= 1;
    }
  }
  return depth;
}

function toNumber(text) {
  const value = Number(String(text).trim().replace(/_/g, ""));
  assert.ok(Number.isFinite(value), `not a finite number: ${text}`);
  return value;
}

function parseNumList(text, count) {
  const trimmed = text.trim();
  assert.ok(trimmed.startsWith("[") && trimmed.endsWith("]"), `not a list: ${trimmed}`);
  const values = splitTop(trimmed.slice(1, -1), ",").map(toNumber);
  assert.strictEqual(values.length, count, `expected ${count} numbers in ${trimmed}`);
  return values;
}

function parseTint(text) {
  const trimmed = text.trim();
  if (trimmed.startsWith("[")) {
    const raw = splitTop(trimmed.slice(1, -1), ",").map(toNumber);
    const values = raw.length === 3 ? [...raw, 1] : raw;
    assert.strictEqual(values.length, 4, `bad tint ${trimmed}`);
    return values.map((value) => Math.min(1, Math.max(0, value)));
  }
  const hex = trimmed.replace(/^"|"$/g, "").replace(/^#/, "");
  assert.ok(/^[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(hex), `bad tint ${trimmed}`);
  const channel = (at) => parseInt(hex.slice(at, at + 2), 16) / 255;
  return [channel(0), channel(2), channel(4), hex.length === 8 ? channel(6) : 1];
}

function normalizeQuat(values) {
  const length = Math.hypot(values[0], values[1], values[2], values[3]);
  assert.ok(Number.isFinite(length) && length >= 1e-8, "zero rotation quaternion");
  return values.map((value) => value / length);
}

function parseConfig() {
  const lines = read(CONFIG).split("\n");
  const rows = [];
  let active = false;
  for (let i = 0; i < lines.length; i += 1) {
    const clean = noComment(lines[i]).trim();
    if (!clean) continue;
    if (clean.startsWith("[")) {
      active = clean === "[models]";
      continue;
    }
    if (!active) continue;
    const eq = clean.indexOf("=");
    assert.ok(eq > 0, `bad config row: ${clean}`);
    const key = clean.slice(0, eq).trim().replace(/^"|"$/g, "");
    let raw = clean.slice(eq + 1).trim();
    while (countBrackets(raw) > 0 && i + 1 < lines.length) {
      i += 1;
      const next = noComment(lines[i]).trim();
      if (next) raw += " " + next;
    }
    let recipe;
    if (raw.startsWith("[")) {
      assert.ok(raw.endsWith("]"), `${key}: recipe array has no closing ]`);
      const inner = raw.slice(1, -1);
      const objects = splitTop(inner, ",").filter(Boolean);
      assert.ok(objects.length > 0, `${key}: recipe array is empty`);
      assert.ok(objects.length <= 6, `${key}: recipe has ${objects.length} models, limit is 6`);
      recipe = objects.map((object) => {
        assert.ok(object.startsWith("{") && object.endsWith("}"), `${key}: bad recipe item ${object}`);
        const spec = {
          model: "",
          offset: [0, 0, 0],
          rotation: [0, 0, 0, 1],
          scale: 1,
          tint: [1, 1, 1, 1],
        };
        for (const field of splitTop(object.slice(1, -1), ",")) {
          const at = field.indexOf("=");
          assert.ok(at > 0, `${key}: recipe field without =`);
          const name = field.slice(0, at).trim();
          const value = field.slice(at + 1).trim();
          if (name === "model") spec.model = value.replace(/^"|"$/g, "");
          else if (name === "offset") spec.offset = parseNumList(value, 3);
          else if (name === "rotation") spec.rotation = normalizeQuat(parseNumList(value, 4));
          else if (name === "scale") spec.scale = toNumber(value);
          else if (name === "tint") spec.tint = parseTint(value);
          else assert.fail(`${key}: unknown field ${name}`);
        }
        assert.ok(spec.model && spec.model.toLowerCase() !== "auto", `${key}: empty or auto model`);
        assert.ok(spec.scale > 0, `${key}: scale must be above zero`);
        return spec;
      });
    } else {
      const model = raw.replace(/^"|"$/g, "");
      assert.ok(model && model.toLowerCase() !== "auto", `${key}: bad single model`);
      recipe = [{
        model,
        offset: [0, 0, 0],
        rotation: [0, 0, 0, 1],
        scale: 1,
        tint: [1, 1, 1, 1],
      }];
    }
    rows.push({ id: key, recipe });
  }
  return rows;
}

function parseRuntimeNames() {
  const text = read(MODEL_KEY);
  const block = text.match(/pub const GAME_MODEL_NAMES: &\[&str\] = &\[([\s\S]*?)\];/);
  assert.ok(block, "GAME_MODEL_NAMES not found");
  const names = [...block[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  assert.strictEqual(names.length, 76, "GAME_MODEL_NAMES changed length");
  return new Set(names);
}

function parseRuntimeCatalogGroups() {
  const text = read(MODEL_KEY);
  const block = text.match(/pub const MODEL_CATALOG: &\[CatalogGroup\] = &\[([\s\S]*?)\n\];/);
  assert.ok(block, "MODEL_CATALOG not found");
  const map = new Map();
  const pattern = /CatalogGroup\s*\{\s*group:\s*ModelGroup::([A-Za-z0-9_]+),\s*names:\s*&\[([\s\S]*?)\],\s*\}/g;
  for (const match of block[1].matchAll(pattern)) {
    for (const name of [...match[2].matchAll(/"([^"]+)"/g)].map((entry) => entry[1])) {
      assert.ok(!map.has(name), `duplicate MODEL_CATALOG entry ${name}`);
      map.set(name, match[1]);
    }
  }
  return map;
}

function parseRuntimeFitRules() {
  const text = read(SHAPE);
  const limitsText = read(FIT_LIMITS);
  const limits = {};
  for (const match of limitsText.matchAll(/\("([a-z_]+)",\s*([-0-9.]+),\s*([-0-9.]+)\)/g)) {
    limits[match[1]] = [toNumber(match[2]), toNumber(match[3])];
  }
  const defaultLimit = limitsText.match(/DEFAULT_SCALE_LIMITS:\s*\(f32,\s*f32\)\s*=\s*\(([^,]+),\s*([^)]+)\)/);
  assert.ok(defaultLimit, "DEFAULT_SCALE_LIMITS not found");
  limits.other = [toNumber(defaultLimit[1]), toNumber(defaultLimit[2])];
  assert.ok(text.includes("crate::fit_limits::SLOT_SCALE_LIMITS"), "shape.rs does not read fit_limits.rs");

  const targetBody = text.match(/pub fn slot_target_size\(slot: &str, gun_size: \[f32; 3\]\) -> \[f32; 3\] \{([\s\S]*?)\n\}/);
  assert.ok(targetBody, "slot_target_size not found");
  const parseArm = (raw) => {
    const parts = raw.split(",");
    assert.strictEqual(parts.length, 3, `target arm needs 3 factors: ${raw}`);
    return parts.map((part) => {
      const match = part.trim().match(/^([0-9.]+)\s*\*\s*(length|height|width)$/);
      assert.ok(match, `bad target factor: ${part}`);
      return { factor: Number(match[1]), axis: match[2] };
    });
  };
  const targets = {};
  for (const match of targetBody[1].matchAll(/"([a-z_]+)"\s*=>\s*\[([^\]]+)\]/g)) {
    targets[match[1]] = parseArm(match[2]);
  }
  const defaultTarget = targetBody[1].match(/_\s*=>\s*\[([^\]]+)\]/);
  assert.ok(defaultTarget, "slot_target_size default not found");
  targets.other = parseArm(defaultTarget[1]);

  const maxMatch = read(MODEL_KEY).match(/pub const MAX_RECIPE_MODELS:\s*usize\s*=\s*(\d+);/);
  assert.ok(maxMatch, "MAX_RECIPE_MODELS not found");
  return { limits, targets, maxRecipeModels: Number(maxMatch[1]) };
}

/* Independent MurmurHash3_x64_128 low 64 bits for model keys. */
function murmurModelKey(name) {
  const MASK = (1n << 64n) - 1n;
  const C1 = 0x87c37b91114253d5n;
  const C2 = 0x4cf5ad432745937fn;
  const rotl = (v, n) => ((v << n) | (v >> (64n - n))) & MASK;
  const fmix = (v) => {
    let x = v;
    x ^= x >> 33n;
    x = (x * 0xff51afd7ed558ccdn) & MASK;
    x ^= x >> 33n;
    x = (x * 0xc4ceb9fe1a85ec53n) & MASK;
    x ^= x >> 33n;
    return x & MASK;
  };
  const bytes = [];
  for (const b of Buffer.from(name, "utf8")) {
    if (b >= 65 && b <= 90) bytes.push(b + 32);
    else if (b === 92) bytes.push(47);
    else bytes.push(b);
  }
  const data = Buffer.from(bytes);
  let h1 = 0n;
  let h2 = 0n;
  const blocks = Math.floor(data.length / 16);
  for (let i = 0; i < blocks; i += 1) {
    let k1 = data.readBigUInt64LE(i * 16);
    let k2 = data.readBigUInt64LE(i * 16 + 8);
    k1 = (rotl((k1 * C1) & MASK, 31n) * C2) & MASK;
    h1 ^= k1;
    h1 = rotl(h1, 27n);
    h1 = (h1 + h2) & MASK;
    h1 = (h1 * 5n + 0x52dce729n) & MASK;
    k2 = (rotl((k2 * C2) & MASK, 33n) * C1) & MASK;
    h2 ^= k2;
    h2 = rotl(h2, 31n);
    h2 = (h2 + h1) & MASK;
    h2 = (h2 * 5n + 0x38495ab5n) & MASK;
  }
  let k1 = 0n;
  let k2 = 0n;
  const tail = data.subarray(blocks * 16);
  for (let i = 0; i < tail.length; i += 1) {
    if (i < 8) k1 |= BigInt(tail[i]) << BigInt(8 * i);
    else k2 |= BigInt(tail[i]) << BigInt(8 * (i - 8));
  }
  if (tail.length) {
    if (tail.length > 8) {
      k2 = (rotl((k2 * C2) & MASK, 33n) * C1) & MASK;
      h2 ^= k2;
    }
    k1 = (rotl((k1 * C1) & MASK, 31n) * C2) & MASK;
    h1 ^= k1;
  }
  const len = BigInt(data.length);
  h1 ^= len;
  h2 ^= len;
  h1 = (h1 + h2) & MASK;
  h2 = (h2 + h1) & MASK;
  return (fmix(h1) + fmix(h2)) & MASK;
}

function keyHex(name) {
  return murmurModelKey(name).toString(16).toUpperCase().padStart(16, "0");
}

const close = (a, b, tolerance) => Math.abs(a - b) <= (tolerance === undefined ? 1e-4 : tolerance);
const sameArray = (a, b, tolerance) =>
  Array.isArray(a) && Array.isArray(b) && a.length === b.length &&
  a.every((value, index) => close(value, b[index], tolerance));
const sameVecList = (a, b, tolerance) =>
  Array.isArray(a) && Array.isArray(b) && a.length === b.length &&
  a.every((row, index) => sameArray(row, b[index], tolerance));

/* ---------------------------------------------------------------- read generated output */

let htmlText = "";
let viewer = null;
let configRows = [];
let runtimeNames = new Set();
let runtimeGroups = new Map();
let runtimeRules = null;
let modelCatalogFile = {};
let gunProxies = {};

step("generated viewer exists and is self-contained", () => {
  assert.ok(fs.existsSync(HTML), "run node tools/parts-viewer/build.js first");
  htmlText = read(HTML);
  assert.ok(!/<script[^>]+\bsrc\s*=/i.test(htmlText), "script src link found");
  assert.ok(!/<link[^>]+\bhref\s*=/i.test(htmlText), "external link tag found");
  assert.ok(!/https?:\/\//i.test(htmlText), "external URL found");
  const match = htmlText.match(/<script type="application\/json" id="viewer-data">([\s\S]*?)<\/script>/);
  assert.ok(match, "viewer-data block missing");
  viewer = JSON.parse(match[1]);
  assert.ok(htmlText.includes("All 58 parts"), "parts page label missing");
  assert.ok(htmlText.includes("Fitted gun"), "gun page label missing");
  assert.ok(htmlText.includes("Offline fit editor"), "fit editor label missing");
  assert.ok(htmlText.includes("Download config-attachment-models.toml"), "fit export button missing");
  assert.ok(htmlText.includes("Import config-attachment-models.toml"), "fit import button missing");
  assert.ok(htmlText.includes("Auto-fit all parts"), "auto-fit all button missing");
  assert.ok(htmlText.includes("Keep it"), "auto-fit keep button missing");
  assert.ok(htmlText.includes("Proxy box for "), "proxy box guess note missing");
  assert.ok(htmlText.includes("hillinger-m306") || viewer.guns.some((g) => g.id === viewer.defaultGun), "default gun missing");
  return htmlText.length + " bytes, " + match[1].length + " data bytes, no external link";
});

step("viewer source hashes match runtime files", () => {
  assert.ok(viewer && viewer.generatedFrom, "no generatedFrom block");
  assert.strictEqual(viewer.generatedFrom.config_sha256, sha256(CONFIG), "config-attachment-models.toml changed; rebuild the viewer");
  assert.strictEqual(viewer.generatedFrom.model_key_sha256, sha256(MODEL_KEY), "model_key.rs changed; rebuild the viewer");
  assert.strictEqual(viewer.generatedFrom.shape_sha256, sha256(SHAPE), "shape.rs changed; rebuild the viewer");
  assert.strictEqual(viewer.generatedFrom.fit_limits_sha256, sha256(FIT_LIMITS), "fit_limits.rs changed; rebuild the viewer");
  return "config, model_key.rs, shape.rs and fit_limits.rs hashes match";
});

step("runtime sources parse", () => {
  configRows = parseConfig();
  runtimeNames = parseRuntimeNames();
  runtimeGroups = parseRuntimeCatalogGroups();
  runtimeRules = parseRuntimeFitRules();
  modelCatalogFile = JSON.parse(read(MODEL_CATALOG));
  gunProxies = JSON.parse(read(GUN_PROXIES)).families;
  return configRows.length + " config rows, " + runtimeNames.size + " game model names, " +
    Object.keys(runtimeRules.limits).length + " scale limit rows";
});

/* ---------------------------------------------------------------- part ids and recipes */

step("viewer has the same 58 part ids as config and catalogue", () => {
  assert.ok(viewer, "viewer missing");
  const configIds = configRows.map((row) => row.id);
  const viewerIds = viewer.parts.map((part) => part.id);
  assert.strictEqual(configIds.length, 58, `config has ${configIds.length} rows, expected 58`);
  assert.strictEqual(viewerIds.length, 58, `viewer has ${viewerIds.length} parts, expected 58`);
  assert.deepStrictEqual(viewerIds, configIds, "part ids or order differ");
  assert.strictEqual(new Set(viewerIds).size, 58, "duplicate part id in viewer");
  const catalogue = JSON.parse(read(CATALOGUE));
  const byId = new Map(catalogue.items.map((item) => [item.id, item]));
  for (const id of configIds) {
    const item = byId.get(id);
    assert.ok(item, `config part ${id} is not in catalogue.json`);
    assert.strictEqual(Boolean(item.default), false, `config part ${id} is a stock/default item`);
    assert.strictEqual(id.split(".")[0], item.slot, `part ${id} slot does not match its id`);
  }
  for (const part of viewer.parts) {
    const item = byId.get(part.id);
    assert.ok(item, `viewer part ${part.id} is not in catalogue.json`);
    assert.strictEqual(part.slot, item.slot, `${part.id}: wrong slot`);
    assert.strictEqual(part.displayName, item.name, `${part.id}: display name differs from catalogue`);
  }
  const stockWithModels = catalogue.items.filter((item) => item.default && configIds.includes(item.id));
  assert.strictEqual(stockWithModels.length, 0, "stock rows must not be in the viewer fitted list");
  return "58 ids equal config + catalogue non-stock parts";
});

step("viewer recipes equal config rows field for field", () => {
  const byViewer = new Map(viewer.parts.map((part) => [part.id, part]));
  let totalModels = 0;
  let composites = 0;
  for (const row of configRows) {
    const part = byViewer.get(row.id);
    assert.ok(part, `missing viewer part ${row.id}`);
    assert.ok(Array.isArray(part.recipes), `${row.id}: no recipes`);
    assert.strictEqual(part.recipes.length, row.recipe.length, `${row.id}: recipe length differs`);
    assert.ok(part.recipes.length <= runtimeRules.maxRecipeModels, `${row.id}: recipe exceeds MAX_RECIPE_MODELS`);
    if (part.recipes.length > 1) composites += 1;
    totalModels += part.recipes.length;
    row.recipe.forEach((expected, index) => {
      const actual = part.recipes[index];
      assert.strictEqual(actual.model, expected.model, `${row.id}[${index}]: model name differs`);
      assert.ok(sameArray(actual.offset, expected.offset, 1e-9), `${row.id}[${index}]: offset differs`);
      assert.ok(sameArray(actual.rotation, expected.rotation, 1e-7), `${row.id}[${index}]: rotation differs`);
      assert.ok(close(actual.scale, expected.scale, 1e-9), `${row.id}[${index}]: scale differs`);
      assert.ok(sameArray(actual.tint, expected.tint, 1e-7), `${row.id}[${index}]: tint differs`);
    });
  }
  assert.strictEqual(totalModels, 101, `expected 101 recipe models, got ${totalModels}`);
  assert.strictEqual(composites, 24, `expected 24 composite recipes, got ${composites}`);
  assert.strictEqual(viewer.rules.maxRecipeModels, runtimeRules.maxRecipeModels, "MAX_RECIPE_MODELS differs from model_key.rs");
  return `${totalModels} recipe models in ${composites} composite recipes, cap ${runtimeRules.maxRecipeModels}`;
});

/* ---------------------------------------------------------------- model names and keys */

step("every recipe model name is a runtime game model and has a matching key", () => {
  assert.strictEqual(keyHex("w_at_pi_suppressor_01"), "70E99EEAABEE0EC2", "MurmurHash3 model key check failed");
  const used = new Set();
  for (const part of viewer.parts) {
    for (const spec of part.recipes) {
      used.add(spec.model);
      assert.ok(runtimeNames.has(spec.model), `${part.id}: ${spec.model} is not in GAME_MODEL_NAMES`);
      assert.strictEqual(spec.key, keyHex(spec.model), `${part.id}: key mismatch for ${spec.model}`);
      assert.ok(spec.model.toLowerCase() !== "auto", `${part.id}: auto is not a game model`);
    }
  }
  for (const row of configRows) {
    for (const spec of row.recipe) {
      assert.ok(runtimeNames.has(spec.model), `${row.id}: config model ${spec.model} is not in GAME_MODEL_NAMES`);
    }
  }
  assert.strictEqual(used.size, 65, `expected 65 distinct used game models, got ${used.size}`);
  return used.size + " distinct game models, all in GAME_MODEL_NAMES with matching keys";
});

step("model box catalog covers exactly the used game models and matches runtime groups", () => {
  assert.ok(viewer, "viewer missing");
  const used = new Set();
  viewer.parts.forEach((part) => part.recipes.forEach((spec) => used.add(spec.model)));
  const catalogKeys = Object.keys(viewer.modelCatalog).sort();
  assert.deepStrictEqual(catalogKeys, [...used].sort(), "viewer model catalog keys differ from used models");
  assert.deepStrictEqual(Object.keys(modelCatalogFile.models).sort(), [...used].sort(), "model-catalog.json keys differ from used models");
  let real = 0;
  let proxy = 0;
  for (const name of used) {
    const entry = viewer.modelCatalog[name];
    assert.ok(entry, `missing catalog entry for ${name}`);
    assert.ok(entry.source === "proxy" || entry.source === "real", `${name}: bad source ${entry.source}`);
    if (entry.source === "real") real += 1;
    else proxy += 1;
    assert.ok(Array.isArray(entry.min) && entry.min.length === 3 && entry.min.every(Number.isFinite), `${name}: bad min`);
    assert.ok(Array.isArray(entry.max) && entry.max.length === 3 && entry.max.every(Number.isFinite), `${name}: bad max`);
    for (let axis = 0; axis < 3; axis += 1) {
      assert.ok(entry.max[axis] > entry.min[axis], `${name}: zero or negative box on axis ${axis}`);
      const fileEntry = modelCatalogFile.models[name];
      assert.ok(sameArray(entry.min, fileEntry.source === "real" ? fileEntry.min : fileEntry.dims.map((d) => -d / 2), 1e-9), `${name}: viewer min differs from catalog file`);
      assert.ok(sameArray(entry.max, fileEntry.source === "real" ? fileEntry.max : fileEntry.dims.map((d) => d / 2), 1e-9), `${name}: viewer max differs from catalog file`);
    }
    assert.ok(runtimeGroups.has(name), `${name}: not in runtime MODEL_CATALOG`);
    assert.strictEqual(entry.group, runtimeGroups.get(name), `${name}: group differs from runtime MODEL_CATALOG`);
    assert.strictEqual(entry.runtimeGroup, runtimeGroups.get(name), `${name}: runtime group copy differs`);
  }
  assert.ok(viewer.coverage, "viewer coverage block missing");
  assert.strictEqual(viewer.coverage.total, used.size, `coverage total differs from used models`);
  assert.strictEqual(viewer.coverage.real, real, `coverage real differs from catalog`);
  assert.strictEqual(viewer.coverage.proxy, proxy, `coverage proxy differs from catalog`);
  assert.strictEqual(viewer.coverage.line, `${real} of ${used.size} models have real boxes`, "coverage line differs");
  return `${used.size} catalog boxes: ${real} real, ${proxy} proxy; ${viewer.coverage.line}`;
});

step("fit helper uses real boxes when present and proxy boxes otherwise", () => {
  const realEntry = { source: "real", min: [-0.2, -0.03, -0.04], max: [0.3, 0.05, 0.02] };
  const realBox = fit.boundsFromEntry(realEntry, "test.real");
  assert.strictEqual(realBox.source, "real", "real box source changed");
  assert.ok(sameArray(realBox.min, realEntry.min, 1e-12) && sameArray(realBox.max, realEntry.max, 1e-12), "real box min/max changed");
  const proxyBox = fit.boundsFromEntry({ source: "proxy", dims: [0.1, 0.2, 0.3] }, "test.proxy");
  assert.strictEqual(proxyBox.source, "proxy", "proxy box source changed");
  assert.ok(sameArray(proxyBox.min, [-0.05, -0.1, -0.15], 1e-12) && sameArray(proxyBox.max, [0.05, 0.1, 0.15], 1e-12), "proxy box differs from dims");
  assert.throws(() => fit.boundsFromEntry({ source: "real", min: [0, 0, 0], max: [0, 1, 1] }, "bad.real"), /real box needs/, "bad real box was accepted");
  assert.throws(() => fit.boundsFromEntry({ source: "proxy" }, "bad.proxy"), /proxy box needs/, "bad proxy box was accepted");
  const gun = { min: [-0.4, -0.1, -0.03], max: [0.4, 0.1, 0.03] };
  const pieces = [{ model: "test.real", key: "0", offset: [0, 0, 0], rotation: [0, 0, 0, 1], scale: 1 }];
  const realFit = fit.fitPartRecipeFromCatalog("muzzle", gun, pieces, { "test.real": realEntry });
  const proxyFit = fit.fitPartRecipeFromCatalog("muzzle", gun, pieces, { "test.real": { source: "proxy", dims: [0.25, 0.1, 0.08] } });
  assert.ok(realFit.ok && proxyFit.ok, "catalog fit failed");
  assert.ok(realFit.rawScale !== proxyFit.rawScale, "real and proxy boxes gave the same raw scale");
  assert.strictEqual(realFit.uniformScale, Math.min(realFit.highScale, Math.max(realFit.lowScale, realFit.rawScale)), "real fit clamp differs");
  assert.strictEqual(proxyFit.uniformScale, Math.min(proxyFit.highScale, Math.max(proxyFit.lowScale, proxyFit.rawScale)), "proxy fit clamp differs");
  assert.strictEqual(realFit.models[0].boundsSource, "real", "real fit source differs");
  assert.strictEqual(proxyFit.models[0].boundsSource, "proxy", "proxy fit source differs");
  return "real and proxy catalog boxes fit with the same clamp";
});

/* ---------------------------------------------------------------- rules and fit data */

step("viewer scale clamps and target factors equal shape.rs", () => {
  assert.ok(viewer && viewer.rules, "viewer rules missing");
  const limits = viewer.rules.slotScaleLimits;
  const targets = viewer.rules.slotTargetFactors;
  for (const slot of SLOTS) {
    const expectedLimit = runtimeRules.limits[slot] || runtimeRules.limits.other;
    const expectedTarget = runtimeRules.targets[slot] || runtimeRules.targets.other;
    assert.ok(limits[slot], `viewer missing clamp for ${slot}`);
    assert.ok(sameArray(limits[slot], expectedLimit, 1e-9), `${slot}: clamp differs: viewer ${limits[slot]} vs shape.rs ${expectedLimit}`);
    assert.ok(targets[slot], `viewer missing target factors for ${slot}`);
    assert.strictEqual(targets[slot].length, 3, `${slot}: target factors need 3 axes`);
    targets[slot].forEach((entry, axis) => {
      assert.strictEqual(entry.factor, expectedTarget[axis].factor, `${slot}[${axis}]: target factor differs`);
      assert.strictEqual(entry.axis, expectedTarget[axis].axis, `${slot}[${axis}]: target axis differs`);
    });
  }
  assert.ok(sameArray(limits.other, runtimeRules.limits.other, 1e-9), "fallback clamp differs from fit_limits.rs");
  assert.deepStrictEqual(Object.keys(limits).filter((key) => key !== "other").sort(), SLOTS.slice().sort(), "unexpected scale-limit slots");
  assert.deepStrictEqual(Object.keys(targets).sort(), SLOTS.slice().sort(), "unexpected target-factor slots");
  return "14 per-slot clamp pairs plus fallback, and 14 target-size triples match fit_limits.rs and shape.rs";
});

step("viewer family boxes equal gun-proxies.json", () => {
  const families = viewer.families;
  assert.deepStrictEqual(Object.keys(families).sort(), Object.keys(gunProxies).sort(), "family set differs");
  for (const [name, proxy] of Object.entries(gunProxies)) {
    assert.ok(sameArray(families[name].min, proxy.min, 1e-9), `${name}: min differs from gun-proxies.json`);
    assert.ok(sameArray(families[name].max, proxy.max, 1e-9), `${name}: max differs from gun-proxies.json`);
  }
  return Object.keys(families).length + " proxy gun families";
});

step("every stored fit obeys the runtime clamp, flush and model transforms", () => {
  const familyNames = Object.keys(gunProxies);
  let total = 0;
  let maxFlush = 0;
  let clamped = 0;
  for (const part of viewer.parts) {
    assert.deepStrictEqual(Object.keys(part.fits).sort(), familyNames.slice().sort(), `${part.id}: family fits differ`);
    const [low, high] = viewer.rules.slotScaleLimits[part.slot];
    for (const family of familyNames) {
      const stored = part.fits[family];
      assert.ok(stored && stored.ok, `${part.id} / ${family}: fit failed: ${stored && stored.error}`);
      total += 1;
      assert.ok(Number.isFinite(stored.rawScale) && stored.rawScale > 0, `${part.id}/${family}: bad raw scale`);
      const expectedUniform = Math.min(high, Math.max(low, stored.rawScale));
      assert.ok(close(stored.uniformScale, expectedUniform, 1e-9), `${part.id}/${family}: uniform scale does not match runtime clamp`);
      assert.ok(close(stored.lowScale, low, 1e-9) && close(stored.highScale, high, 1e-9), `${part.id}/${family}: stored clamp differs from shape.rs`);
      assert.strictEqual(stored.clamped, stored.uniformScale !== stored.rawScale, `${part.id}/${family}: clamp flag wrong`);
      if (stored.clamped) clamped += 1;
      assert.ok(Number.isFinite(stored.flushDistance) && stored.flushDistance < 1e-4, `${part.id}/${family}: mounting face is not flush (${stored.flushDistance})`);
      maxFlush = Math.max(maxFlush, stored.flushDistance);
      assert.strictEqual(stored.models.length, part.recipes.length, `${part.id}/${family}: model count differs`);
      stored.models.forEach((model, index) => {
        const recipe = part.recipes[index];
        assert.strictEqual(model.name, recipe.model, `${part.id}/${family}[${index}]: model name differs`);
        assert.strictEqual(model.key, recipe.key, `${part.id}/${family}[${index}]: model key differs`);
        assert.ok(sameArray(model.offset, recipe.offset, 1e-9), `${part.id}/${family}[${index}]: input offset differs`);
        assert.ok(sameArray(model.tint, recipe.tint, 1e-7), `${part.id}/${family}[${index}]: tint differs`);
        assert.ok(close(model.scale[0], stored.uniformScale * recipe.scale, 1e-6), `${part.id}/${family}[${index}]: model scale differs`);
        const quatLen = Math.hypot(...model.rotation);
        assert.ok(Math.abs(quatLen - 1) < 1e-4, `${part.id}/${family}[${index}]: final rotation not unit length`);
        const box = viewer.modelCatalog[model.name];
        assert.ok(sameArray(model.bounds.min, box.min, 1e-9), `${part.id}/${family}[${index}]: model box min differs from catalog`);
        assert.ok(sameArray(model.bounds.max, box.max, 1e-9), `${part.id}/${family}[${index}]: model box max differs from catalog`);
        assert.strictEqual(model.boundsSource, box.source, `${part.id}/${family}[${index}]: bounds source differs from catalog`);
        assert.strictEqual(model.corners.length, 8, `${part.id}/${family}[${index}]: expected 8 corners`);
        const cmin = [Infinity, Infinity, Infinity];
        const cmax = [-Infinity, -Infinity, -Infinity];
        model.corners.forEach((corner) => {
          for (let axis = 0; axis < 3; axis += 1) {
            assert.ok(Number.isFinite(corner[axis]), `${part.id}/${family}[${index}]: non-finite corner`);
            cmin[axis] = Math.min(cmin[axis], corner[axis]);
            cmax[axis] = Math.max(cmax[axis], corner[axis]);
          }
        });
        assert.ok(sameArray(cmin, model.worldMin, 1e-4), `${part.id}/${family}[${index}]: worldMin does not match corners`);
        assert.ok(sameArray(cmax, model.worldMax, 1e-4), `${part.id}/${family}[${index}]: worldMax does not match corners`);
      });
      const anchor = stored.anchor;
      assert.ok(Array.isArray(anchor) && anchor.length === 3, `${part.id}/${family}: no anchor`);
      let worldMin = [Infinity, Infinity, Infinity];
      let worldMax = [-Infinity, -Infinity, -Infinity];
      stored.models.forEach((model) => {
        for (let axis = 0; axis < 3; axis += 1) {
          worldMin[axis] = Math.min(worldMin[axis], model.worldMin[axis]);
          worldMax[axis] = Math.max(worldMax[axis], model.worldMax[axis]);
        }
      });
      assert.ok(sameArray(worldMin, stored.worldMin, 1e-4), `${part.id}/${family}: stored worldMin differs from models`);
      assert.ok(sameArray(worldMax, stored.worldMax, 1e-4), `${part.id}/${family}: stored worldMax differs from models`);
    }
  }
  return `${total} fits (${viewer.parts.length} parts x ${familyNames.length} families), ${clamped} clamped, worst flush ${maxFlush.toExponential(2)} m`;
});

step("stored fits equal a fresh run of the ported shape rules", () => {
  let checked = 0;
  const familyBoxes = {};
  for (const [name, proxy] of Object.entries(gunProxies)) {
    familyBoxes[name] = { min: proxy.min, max: proxy.max };
  }
  for (const part of viewer.parts) {
    for (const [family, gun] of Object.entries(familyBoxes)) {
      const expected = fit.fitPartRecipe(
        part.slot,
        gun,
        part.recipes.map((spec) => {
          const box = viewer.modelCatalog[spec.model];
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
      const stored = part.fits[family];
      assert.ok(close(stored.uniformScale, expected.uniformScale, 1e-5), `${part.id}/${family}: scale drift`);
      assert.ok(close(stored.rawScale, expected.rawScale, 1e-5), `${part.id}/${family}: raw scale drift`);
      assert.ok(sameArray(stored.anchor, expected.anchor, 1e-6), `${part.id}/${family}: anchor drift`);
      assert.ok(sameArray(stored.localOrigin, expected.localOrigin, 1e-5), `${part.id}/${family}: local origin drift`);
      assert.ok(sameArray(stored.worldMin, expected.worldMin, 1e-4), `${part.id}/${family}: world min drift`);
      assert.ok(sameArray(stored.worldMax, expected.worldMax, 1e-4), `${part.id}/${family}: world max drift`);
      assert.ok(close(stored.flushDistance, expected.flushDistance, 1e-4), `${part.id}/${family}: flush drift`);
      expected.models.forEach((model, index) => {
        const got = stored.models[index];
        assert.strictEqual(got.corners.length, model.corners.length, `${part.id}/${family}[${index}]: corner count drift`);
        model.corners.forEach((corner, point) => {
          assert.ok(sameArray(corner, got.corners[point], 1e-4), `${part.id}/${family}[${index}]: corners drift`);
        });
        assert.ok(sameArray(model.localOrigin, got.localOrigin, 1e-5), `${part.id}/${family}[${index}]: origin drift`);
      });
      checked += 1;
    }
  }
  return checked + " stored fits match a fresh port of shape.rs";
});

step("gun registry copy matches assets/guns/guns.json", () => {
  const file = JSON.parse(read(GUNS));
  assert.strictEqual(viewer.guns.length, file.guns.length, "gun count differs");
  assert.strictEqual(viewer.guns.length, 59, "expected 59 guns");
  const byId = new Map(viewer.guns.map((gun) => [gun.id, gun]));
  for (const entry of file.guns) {
    const gun = byId.get(entry.id);
    assert.ok(gun, `missing gun ${entry.id}`);
    const group = file.classes[entry.class];
    assert.strictEqual(gun.className, entry.class, `${entry.id}: class differs`);
    assert.strictEqual(gun.name, entry.name, `${entry.id}: name differs`);
    assert.deepStrictEqual(gun.slots, group.slots, `${entry.id}: slots differ`);
    assert.deepStrictEqual(gun.deny, group.deny.concat(entry.deny || []), `${entry.id}: deny list differs`);
    assert.strictEqual(gun.family, group.family || (entry.class === "stun" ? "pistol" : "shotgun"), `${entry.id}: proxy family differs`);
  }
  assert.ok(byId.has(viewer.defaultGun), "default gun is not in the registry");
  return "59 guns match guns.json";
});

step("preview PNGs are in docs/preview and carry the expected pages", () => {
  const expected = [
    ["parts-58.png", 1198, 2190],
    ["part-detail-barrel-long.png", 1200, 900],
    ["fitted-gun-rifle.png", 1200, 860],
  ];
  const notes = [];
  for (const [name, width, height] of expected) {
    const file = path.join(PREVIEW, name);
    assert.ok(fs.existsSync(file), `missing ${name}; run node tools/parts-viewer/build.js`);
    const png = fs.readFileSync(file);
    assert.ok(png.length > 5000, `${name}: file too small (${png.length} bytes)`);
    assert.ok(png.slice(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])), `${name}: not a PNG`);
    assert.strictEqual(png.readUInt32BE(16), width, `${name}: width differs`);
    assert.strictEqual(png.readUInt32BE(20), height, `${name}: height differs`);
    notes.push(name + " " + width + "x" + height);
  }
  return notes.join(", ");
});

step("editor window screenshot and offline box fixture are present", () => {
  const editorPng = path.join(PREVIEW, "editor-window-1280x720.png");
  assert.ok(fs.existsSync(editorPng), "missing editor-window-1280x720.png; run cargo test --manifest-path native/bolt-on-mod/Cargo.toml");
  const png = fs.readFileSync(editorPng);
  assert.ok(png.length > 10000, `editor-window PNG too small (${png.length} bytes)`);
  assert.ok(png.slice(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])), "editor-window PNG signature");
  assert.strictEqual(png.readUInt32BE(16), 1280, "editor-window PNG width");
  assert.strictEqual(png.readUInt32BE(20), 720, "editor-window PNG height");
  fit.setSlotScaleLimits(fit.parseSharedLimits(read(FIT_LIMITS)));
  const gun = { min: [-0.15, -0.062, -0.023], max: [0.462, 0.045, 0.023] };
  const bounds = { min: [-0.12, -0.03, -0.03], max: [0.13, 0.03, 0.03] };
  const fixture = read(path.join(ROOT, "native", "bolt-on-mod", "tests", "editor-offline-fixture.txt"));
  let checked = 0;
  for (const line of fixture.split("\n")) {
    if (!line.trim() || line.startsWith("#")) continue;
    const [slot, item, ...values] = line.split(/\s+/);
    const expected = fit.fitPartRecipe(slot, gun, [
      { name: "fixture_model", key: 1, offset: [0, 0, 0], rotation: [0, 0, 0, 1], scale: 1, tint: [1, 1, 1, 1], bounds },
    ]);
    const actual = values.map(Number);
    assert.strictEqual(actual.length, 6, `${slot} ${item}: six box values`);
    assert.ok(sameArray(actual.slice(0, 3), expected.worldMin, 1e-5), `${slot} ${item}: offline min drift`);
    assert.ok(sameArray(actual.slice(3, 6), expected.worldMax, 1e-5), `${slot} ${item}: offline max drift`);
    checked += 1;
  }
  assert.strictEqual(checked, 13, "offline fixture row count");
  return `editor-window-1280x720.png 1280x720, ${checked} offline boxes match fit.js`;
});

step("auto-fit table has a readable narrow block layout under 1000 px", () => {
  const html = read(HTML);
  assert.ok(html.includes('class="table-wrap auto-wide"'), "wide auto-fit table wrapper missing");
  assert.ok(html.includes('class="auto-narrow"'), "narrow auto-fit block list missing");
  assert.ok(html.includes("@media (max-width: 1000px)"), "1000 px breakpoint missing");
  assert.ok(html.includes(".auto-table .auto-wide { display: none; }"), "wide table is not hidden under 1000 px");
  assert.ok(html.includes(".auto-narrow { display: grid;"), "narrow block list is not shown under 1000 px");
  for (const label of ["Slot:", "Boxes:", "Clamp:", "Warning:"]) {
    assert.ok(html.includes('class="auto-label">' + label), `narrow label missing: ${label}`);
  }
  return "wide table kept, one block per part with Slot/Boxes/Clamp/Warning lines under 1000 px";
});

tuningTests.install(step);

let bad = 0;
for (const result of results) {
  if (!result.ok) bad += 1;
  console.log(
    "viewer: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : "")
  );
}
if (bad) {
  console.error("viewer: " + bad + " check(s) failed");
  process.exit(1);
}
console.log("viewer: " + results.length + " checks passed, no drift");
