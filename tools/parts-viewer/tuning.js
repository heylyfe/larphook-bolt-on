/* Offline fit editing helpers: parse and write config-attachment-models.toml,
 * clamp recipe values with the mod's shared slot limits, and warn about
 * overlapping recipe boxes or a part that floats away from the gun.
 *
 * Works in Node for tests and inside the single offline HTML page. No network. */

/* Wrapped so both classic inline scripts can share one page scope. */
(function () {
"use strict";

const MAX_RECIPE_MODELS = 6;
const MAX_OFFSET = 0.5;
const OVERLAP_WARN = 0.002;
const FLOAT_WARN = 0.03;

function zeroSmall(value) {
  return Math.abs(value) < 1e-9 ? 0 : value;
}

function clamp(value, low, high) {
  return Math.min(high, Math.max(low, value));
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
    if (ch === '"') inString = !inString;
    else if (ch === "#" && !inString) return line.slice(0, i);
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
    if (ch === '"') inString = !inString;
    else if (!inString) {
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

function numberList(text, expected) {
  const trimmed = text.trim();
  if (!trimmed.startsWith("[") || !trimmed.endsWith("]")) {
    throw new Error("not a number list: " + trimmed);
  }
  const values = splitTopLevel(trimmed.slice(1, -1), ",").map((part) =>
    Number(part.trim().replace(/_/g, ""))
  );
  if (values.length !== expected || values.some((value) => !Number.isFinite(value))) {
    throw new Error("expected " + expected + " finite numbers, got " + trimmed);
  }
  return values;
}

function normalizeQuat(values) {
  const length = Math.hypot(values[0], values[1], values[2], values[3]);
  if (!Number.isFinite(length) || length < 1e-8) {
    throw new Error("rotation quaternion has zero length");
  }
  return values.map((value) => value / length);
}

function parseTint(text) {
  const trimmed = text.trim();
  if (trimmed.startsWith("[")) {
    const parts = splitTopLevel(trimmed.slice(1, -1), ",").map((part) =>
      Number(part.trim().replace(/_/g, ""))
    );
    const values = parts.length === 3 ? [...parts, 1] : parts;
    if (values.length !== 4 || values.some((value) => !Number.isFinite(value))) {
      throw new Error("bad tint " + trimmed);
    }
    return values.map((value) => clamp(value, 0, 1));
  }
  const hex = unquote(trimmed).replace(/^#/, "");
  if (!/^[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(hex)) {
    throw new Error("bad tint " + trimmed);
  }
  const channel = (at) => parseInt(hex.slice(at, at + 2), 16) / 255;
  return [channel(0), channel(2), channel(4), hex.length === 8 ? channel(6) : 1];
}

function defaultSpec() {
  return {
    model: "",
    offset: [0, 0, 0],
    rotation: [0, 0, 0, 1],
    scale: 1,
    tint: [1, 1, 1, 1],
  };
}

function parseInlineSpec(text) {
  const trimmed = text.trim();
  if (!trimmed.startsWith("{") || !trimmed.endsWith("}")) {
    throw new Error("not a recipe model: " + trimmed);
  }
  const spec = defaultSpec();
  for (const field of splitTopLevel(trimmed.slice(1, -1), ",")) {
    const eq = field.indexOf("=");
    if (eq < 0) throw new Error("recipe field has no =: " + field);
    const name = unquote(field.slice(0, eq));
    const value = field.slice(eq + 1).trim();
    if (name === "model") spec.model = unquote(value);
    else if (name === "offset") spec.offset = numberList(value, 3);
    else if (name === "rotation") spec.rotation = normalizeQuat(numberList(value, 4));
    else if (name === "scale") {
      const scale = Number(value.replace(/_/g, ""));
      if (!Number.isFinite(scale) || scale <= 0) {
        throw new Error("recipe scale must be finite and above zero");
      }
      spec.scale = scale;
    } else if (name === "tint") spec.tint = parseTint(value);
    else throw new Error("unknown recipe field " + name);
  }
  if (!spec.model) throw new Error("recipe model row has no model");
  if (spec.model.toLowerCase() === "auto") throw new Error("auto is not a game model");
  return spec;
}

function parseRecipeValue(raw) {
  const trimmed = raw.trim();
  if (trimmed.startsWith("[")) {
    if (!trimmed.endsWith("]")) throw new Error("recipe array has no closing ]");
    const inner = trimmed.slice(1, -1);
    if (!inner.trim()) throw new Error("recipe array is empty");
    const specs = splitTopLevel(inner, ",").filter(Boolean).map(parseInlineSpec);
    if (!specs.length) throw new Error("recipe has no models");
    if (specs.length > MAX_RECIPE_MODELS) {
      throw new Error("recipe has " + specs.length + " models; limit is " + MAX_RECIPE_MODELS);
    }
    return specs;
  }
  const model = unquote(trimmed);
  if (!model) throw new Error("empty model row");
  if (model.toLowerCase() === "auto") throw new Error("auto is not a game model");
  const spec = defaultSpec();
  spec.model = model;
  return [spec];
}

/* Parse [models] and record every row's source line span so an unchanged
 * round-trip returns the exact input text. */
function parseModelsToml(text) {
  const source = String(text).replace(/\r\n/g, "\n");
  const lines = source.split("\n");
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
    if (eq < 0) throw new Error("config line " + (i + 1) + ": row has no =");
    const key = unquote(clean.slice(0, eq));
    let value = clean.slice(eq + 1).trim();
    const lineStart = i;
    while (bracketBalance(value) > 0 && i + 1 < lines.length) {
      i += 1;
      const next = stripComment(lines[i]).trim();
      if (next) value += " " + next;
    }
    rows.push({ key, rawValue: value, recipe: parseRecipeValue(value), lineStart, lineEnd: i });
  }
  if (!rows.length) throw new Error("config has no [models] rows");
  return { source, lines, rows };
}

function formatNumber(value, digits) {
  let number = zeroSmall(Number(value));
  if (!Number.isFinite(number)) number = 0;
  let text = number.toFixed(digits === undefined ? 8 : digits);
  if (text.indexOf(".") !== -1) text = text.replace(/0+$/, "").replace(/\.$/, "");
  return text === "-0" ? "0" : text;
}

function formatList(values, digits) {
  return "[" + values.map((value) => formatNumber(value, digits)).join(", ") + "]";
}

function formatRecipeValue(recipe) {
  return (
    "[" +
    recipe
      .map((spec) => {
        return (
          "{ model = \"" +
          String(spec.model).replace(/"/g, '\\"') +
          "\", offset = " +
          formatList(spec.offset, 6) +
          ", rotation = " +
          formatList(spec.rotation, 7) +
          ", scale = " +
          formatNumber(spec.scale, 6) +
          ", tint = " +
          formatList(spec.tint, 4) +
          " }"
        );
      })
      .join(", ") +
    "]"
  );
}

function sameNumber(left, right) {
  return Math.abs(left - right) < 1e-6;
}

function sameRecipe(left, right) {
  if (!left || !right || left.length !== right.length) return false;
  for (let i = 0; i < left.length; i += 1) {
    const a = left[i];
    const b = right[i];
    if (a.model !== b.model) return false;
    if (!sameNumber(a.scale, b.scale)) return false;
    for (let axis = 0; axis < 3; axis += 1) {
      if (!sameNumber(a.offset[axis], b.offset[axis])) return false;
    }
    for (let axis = 0; axis < 4; axis += 1) {
      if (!sameNumber(a.rotation[axis], b.rotation[axis])) return false;
      if (!sameNumber(a.tint[axis], b.tint[axis])) return false;
    }
  }
  return true;
}

/* Write a complete config-attachment-models.toml. Rows keep their original key
 * order and comments; only changed recipe lines are replaced. Unknown new keys
 * are appended under [models]. */
function writeModelsToml(text, recipes) {
  const parsed = parseModelsToml(text);
  const replacements = new Map();
  const known = new Set();
  for (const row of parsed.rows) {
    known.add(row.key);
    const next = recipes ? recipes[row.key] : undefined;
    if (next && !sameRecipe(row.recipe, next)) {
      replacements.set(row.key, '"' + row.key.replace(/"/g, '\\"') + '" = ' + formatRecipeValue(next));
    }
  }
  const out = [];
  const byStart = new Map(parsed.rows.map((row) => [row.lineStart, row]));
  const trailingNewline = parsed.lines.length && parsed.lines[parsed.lines.length - 1] === "";
  for (let i = 0; i < parsed.lines.length; i += 1) {
    const row = byStart.get(i);
    if (row) {
      out.push(replacements.has(row.key) ? replacements.get(row.key) : parsed.lines.slice(row.lineStart, row.lineEnd + 1).join("\n"));
      i = row.lineEnd;
      continue;
    }
    out.push(parsed.lines[i]);
  }
  const extra = [];
  if (recipes) {
    for (const key of Object.keys(recipes)) {
      if (!known.has(key)) {
        extra.push('"' + key.replace(/"/g, '\\"') + '" = ' + formatRecipeValue(recipes[key]));
      }
    }
  }
  if (extra.length) {
    if (!out.length || out[out.length - 1] !== "") out.push("");
    const end = trailingNewline ? out.length - 1 : out.length;
    out.splice(end, 0, ...extra);
  }
  let result = out.join("\n");
  if (trailingNewline && !result.endsWith("\n")) result += "\n";
  return result;
}

function slotLimitsFor(slot, limits) {
  if (!limits) throw new Error("slot limits are required");
  return limits[slot] || limits.other || [0.25, 2.5];
}

/* Clamp one part recipe so every value is valid for the mod loader and the
 * shared per-slot scale limits. */
function clampRecipe(slot, recipe, limits) {
  const [low, high] = slotLimitsFor(slot, limits);
  return recipe.slice(0, MAX_RECIPE_MODELS).map((spec) => {
    const offset = [0, 1, 2].map((axis) => {
      const value = Number(spec.offset && spec.offset[axis]);
      return Number.isFinite(value) ? clamp(value, -MAX_OFFSET, MAX_OFFSET) : 0;
    });
    let rotation = [0, 1, 2, 3].map((axis) => {
      const value = Number(spec.rotation && spec.rotation[axis]);
      return Number.isFinite(value) ? value : 0;
    });
    if (Math.hypot(rotation[0], rotation[1], rotation[2], rotation[3]) < 1e-8) {
      rotation = [0, 0, 0, 1];
    }
    rotation = normalizeQuat(rotation);
    const rawScale = Number(spec.scale);
    const scale = clamp(Number.isFinite(rawScale) && rawScale > 0 ? rawScale : 1, low, high);
    const tint = [0, 1, 2, 3].map((axis) => {
      const value = Number(spec.tint && spec.tint[axis]);
      return Number.isFinite(value) ? clamp(value, 0, 1) : axis === 3 ? 1 : 0;
    });
    return { model: String(spec.model || ""), offset, rotation, scale, tint };
  });
}

function quaternionFromEulerDegrees(xDeg, yDeg, zDeg) {
  const x = (xDeg * Math.PI) / 360;
  const y = (yDeg * Math.PI) / 360;
  const z = (zDeg * Math.PI) / 360;
  const sx = Math.sin(x), cx = Math.cos(x);
  const sy = Math.sin(y), cy = Math.cos(y);
  const sz = Math.sin(z), cz = Math.cos(z);
  return normalizeQuat([
    sx * cy * cz + cx * sy * sz,
    cx * sy * cz - sx * cy * sz,
    cx * cy * sz + sx * sy * cz,
    cx * cy * cz - sx * sy * sz,
  ]);
}

function eulerDegreesFromQuaternion(q) {
  const [x, y, z, w] = normalizeQuat(q);
  const sinY = clamp(2 * (w * y - z * x), -1, 1);
  const out = [
    Math.atan2(2 * (w * x + y * z), 1 - 2 * (x * x + y * y)),
    Math.asin(sinY),
    Math.atan2(2 * (w * z + x * y), 1 - 2 * (y * y + z * z)),
  ];
  return out.map((radians) => (radians * 180) / Math.PI);
}

function gunShapes(family, families) {
  const b = (families && (families[family] || families.rifle)) || {
    min: [-0.48, -0.10, -0.035],
    max: [0.56, 0.10, 0.035],
  };
  const min = b.min;
  const max = b.max;
  const L = max[0] - min[0];
  const H = max[1] - min[1];
  const W = max[2] - min[2];
  const zc = (min[2] + max[2]) / 2;
  function box(x0, x1, y0, y1, z0, z1) {
    return {
      min: [min[0] + x0 * L, min[1] + y0 * H, zc + z0 * W],
      max: [min[0] + x1 * L, min[1] + y1 * H, zc + z1 * W],
    };
  }
  const shapes = [
    box(0.22, 0.68, 0.34, 0.78, -0.36, 0.36),
    box(0.68, 1.0, 0.43, 0.57, -0.14, 0.14),
    box(0.34, 0.64, 0.78, 1.0, -0.16, 0.16),
    box(0.26, 0.38, 0.0, 0.34, -0.25, 0.25),
    box(0.5, 0.68, 0.0, 0.1, -0.2, 0.2),
    box(0.54, 0.68, 0.2, 0.4, -0.26, 0.26),
  ];
  if (family !== "shotgun") {
    shapes.push(box(0.42, 0.52, 0.0, 0.36, -0.22, 0.22));
  }
  if (family !== "pistol") {
    shapes.push(box(0.0, 0.22, 0.3, 0.72, -0.26, 0.26));
  }
  return shapes;
}

function boxDistance(a, b) {
  let sum = 0;
  for (let axis = 0; axis < 3; axis += 1) {
    const gap = Math.max(a.min[axis] - b.max[axis], b.min[axis] - a.max[axis], 0);
    sum += gap * gap;
  }
  return Math.sqrt(sum);
}

function overlapDepth(a, b) {
  let depth = Infinity;
  for (let axis = 0; axis < 3; axis += 1) {
    depth = Math.min(
      depth,
      Math.min(a.max[axis], b.max[axis]) - Math.max(a.min[axis], b.min[axis])
    );
  }
  return depth;
}

/* Evaluate one edited part with the shared fit port and report box warnings. */
function evaluatePart(part, family, recipe, data, fitApi) {
  const fit = fitApi || (typeof window !== "undefined" && window.BoltOnFit);
  if (!fit) throw new Error("fit module is not loaded");
  const pieces = clampRecipe(part.slot, recipe, data.rules.slotScaleLimits).map((spec) => {
    const box = data.modelCatalog[spec.model];
    if (!box) throw new Error("no model catalog entry for " + spec.model);
    return {
      name: spec.model,
      key: spec.key || "",
      offset: spec.offset,
      rotation: spec.rotation,
      scale: spec.scale,
      tint: spec.tint,
      bounds: { min: box.min, max: box.max },
      boundsSource: box.source,
    };
  });
  try {
    const result = fit.fitPartRecipe(part.slot, data.families[family], pieces);
    const warnings = warningsForFit(result, family, data);
    return { ok: true, fit: result, warnings };
  } catch (error) {
    return { ok: false, error: error.message, warnings: [] };
  }
}

function warningsForFit(fit, family, data) {
  const warnings = [];
  if (fit.clamped) {
    warnings.push(
      "Fit scale clamped to the slot limit (" +
        formatNumber(fit.lowScale, 2) +
        " to " +
        formatNumber(fit.highScale, 2) +
        "). The mod will clamp this too."
    );
  }
  for (let i = 0; i < fit.models.length; i += 1) {
    for (let j = i + 1; j < fit.models.length; j += 1) {
      const a = fit.models[i].worldMin ? { min: fit.models[i].worldMin, max: fit.models[i].worldMax } : fit.models[i];
      const b = fit.models[j].worldMin ? { min: fit.models[j].worldMin, max: fit.models[j].worldMax } : fit.models[j];
      const depth = overlapDepth(a, b);
      if (depth > OVERLAP_WARN) {
        warnings.push(
          "Models " +
            (i + 1) +
            " and " +
            (j + 1) +
            " overlap by " +
            formatNumber(depth * 1000, 1) +
            " mm. Move one away so the part does not sit inside itself."
        );
      }
    }
  }
  const shapes = gunShapes(family, data.families);
  let nearest = Infinity;
  for (const model of fit.models) {
    const box = model.worldMin ? { min: model.worldMin, max: model.worldMax } : model;
    for (const shape of shapes) nearest = Math.min(nearest, boxDistance(box, shape));
  }
  if (Number.isFinite(nearest) && nearest > FLOAT_WARN) {
    warnings.push(
      "Part floats " +
        formatNumber(nearest * 1000, 1) +
        " mm away from the gun proxy. Bring it back toward the slot."
    );
  }
  return warnings;
}

/* ----------------------------------------------------------------- Auto-fit */

function copyRecipe(recipe) {
  return (recipe || []).map((spec) => ({
    model: String(spec.model || ""),
    offset: [0, 1, 2].map((axis) => Number(spec.offset && spec.offset[axis]) || 0),
    rotation: [0, 1, 2, 3].map((axis) => Number(spec.rotation && spec.rotation[axis]) || 0),
    scale: Number(spec.scale) || 1,
    tint: [0, 1, 2, 3].map((axis) => {
      const value = Number(spec.tint && spec.tint[axis]);
      return Number.isFinite(value) ? clamp(value, 0, 1) : axis === 3 ? 1 : 0;
    }),
  }));
}

/* Where a recipe gets its boxes: real boxes from the game dump, proxy
 * estimates, or a mix. A proxy box is always called a guess. */
function boxSource(recipe, data) {
  const catalog = (data && data.modelCatalog) || {};
  let real = 0;
  let proxy = 0;
  const proxyModels = [];
  (recipe || []).forEach((spec) => {
    const entry = catalog[spec.model];
    if (entry && entry.source === "real") {
      real += 1;
    } else {
      proxy += 1;
      if (proxyModels.indexOf(spec.model) === -1) proxyModels.push(spec.model);
    }
  });
  const total = real + proxy;
  const kind = proxy === 0 ? "real" : real === 0 ? "proxy" : "mixed";
  let label = "Real boxes";
  let note = "All model boxes are real boxes from the in-game dump.";
  if (kind === "proxy") {
    label = "Proxy boxes (guess)";
    note =
      "Proxy box for " +
      proxyModels.join(", ") +
      ": this fit is a guess until the dump covers " +
      (proxyModels.length === 1 ? "it" : "them") +
      ".";
  } else if (kind === "mixed") {
    label = "Mixed: " + real + " real, " + proxy + " proxy (guess)";
    note =
      "Proxy box for " +
      proxyModels.join(", ") +
      " (" +
      proxy +
      " of " +
      total +
      " models): those fits are guesses until the dump covers them.";
  }
  return {
    kind,
    real,
    proxy,
    total,
    proxyModels,
    label,
    note,
    guess: proxy > 0,
  };
}

/* The face that mounts to the gun and which way the slot extends from it. */
function placementAxis(slot) {
  switch (slot) {
    case "muzzle":
    case "barrel":
      return { axis: 0, sign: 1 };
    case "stock":
      return { axis: 0, sign: -1 };
    case "optic":
    case "paint":
      return { axis: 1, sign: 1 };
    case "underbarrel":
    case "laser":
    case "magazine":
    case "ammo":
    case "charm":
    case "bipod":
    case "flashlight":
    case "grenade_launcher":
      return { axis: 1, sign: -1 };
    case "bayonet":
      return { axis: 0, sign: 1 };
    default:
      return { axis: 1, sign: 1 };
  }
}

/* Work out recipe values for one part on one gun preview family. Each recipe
 * model is turned to the slot rule and laid in a flush chain from the slot
 * fit point, outward along the slot direction. Real boxes from the game dump
 * drive the lengths; proxy boxes are used only when no real box exists and
 * the result says so. All values pass through the shared clamps. */
function autoFitPart(part, family, data, fitApi, recipeInput) {
  const fit = fitApi || (typeof window !== "undefined" && window.BoltOnFit);
  const emptyBoxes = {
    kind: "none",
    real: 0,
    proxy: 0,
    total: 0,
    proxyModels: [],
    label: "No fit",
    note: "",
    guess: false,
  };
  const failed = (error) => ({
    ok: false,
    error: String(error && error.message ? error.message : error),
    recipe: [],
    clampHits: [],
    warnings: [String(error && error.message ? error.message : error)],
    boxes: emptyBoxes,
    evaluated: { ok: false, error: String(error), warnings: [] },
    family,
    partId: part && part.id ? part.id : "",
    slot: part && part.slot ? part.slot : "",
  });
  try {
    if (!part || !part.id) throw new Error("auto-fit needs a part");
    if (!fit) throw new Error("fit module is not loaded");
    if (!data || !data.families || !data.families[family]) {
      throw new Error("no gun preview family " + family);
    }
    const slot = part.slot || String(part.id).split(".")[0];
    const source = recipeInput || part.recipes || [];
    if (!source.length) throw new Error(part.id + ": recipe has no models");
    if (source.length > MAX_RECIPE_MODELS) {
      throw new Error(part.id + ": recipe has " + source.length + " models; limit is " + MAX_RECIPE_MODELS);
    }
    const gun = data.families[family];
    const limits = slotLimitsFor(slot, data.rules && data.rules.slotScaleLimits);
    const lowLimit = limits[0];
    const highLimit = limits[1];
    const place = placementAxis(slot);

    const oriented = source.map((spec) => {
      const entry = data.modelCatalog && data.modelCatalog[spec.model];
      if (!entry) throw new Error(part.id + ": no model catalog entry for " + spec.model);
      if (!entry.min || !entry.max || entry.min.length !== 3 || entry.max.length !== 3) {
        throw new Error(part.id + ": missing min/max box for " + spec.model);
      }
      const bounds = { min: entry.min.slice(), max: entry.max.slice() };
      const sane = bounds.min.every(Number.isFinite) && bounds.max.every(Number.isFinite) &&
        bounds.max.every((value, axis) => value > bounds.min[axis]);
      if (!sane) throw new Error(part.id + ": bad box for " + spec.model);
      const rotation = fit.slotRotation(slot, bounds);
      const rotated = fit.rotatedBounds(bounds, rotation);
      const tint = [0, 1, 2, 3].map((axis) => {
        const value = Number(spec.tint && spec.tint[axis]);
        return Number.isFinite(value) ? clamp(value, 0, 1) : 1;
      });
      return { model: spec.model, tint, bounds, rotation, rotated };
    });

    function layout(scaleValue) {
      let cursor = 0;
      return oriented.map((piece) => {
        const span = piece.rotated.max[place.axis] - piece.rotated.min[place.axis];
        let lowAxis;
        let highAxis;
        if (place.sign > 0) {
          lowAxis = cursor;
          highAxis = cursor + span * scaleValue;
          cursor = highAxis;
        } else {
          highAxis = cursor;
          lowAxis = cursor - span * scaleValue;
          cursor = lowAxis;
        }
        const offset = [0, 0, 0];
        const mid = (piece.rotated.min[place.axis] + piece.rotated.max[place.axis]) / 2;
        offset[place.axis] = (lowAxis + highAxis) / 2 - mid * scaleValue;
        for (let axis = 0; axis < 3; axis += 1) {
          if (axis === place.axis || (slot === "bayonet" && axis === 1)) continue;
          offset[axis] =
            -((piece.rotated.min[axis] + piece.rotated.max[axis]) / 2) * scaleValue;
        }
        return offset;
      });
    }

    const offsetsAtOne = layout(1);
    let maxOffsetAtOne = 0;
    offsetsAtOne.forEach((offset) => {
      offset.forEach((value) => {
        maxOffsetAtOne = Math.max(maxOffsetAtOne, Math.abs(value));
      });
    });
    const composite = {
      min: [Infinity, Infinity, Infinity],
      max: [-Infinity, -Infinity, -Infinity],
    };
    oriented.forEach((piece, index) => {
      for (let axis = 0; axis < 3; axis += 1) {
        const low = piece.rotated.min[axis] + offsetsAtOne[index][axis];
        const high = piece.rotated.max[axis] + offsetsAtOne[index][axis];
        composite.min[axis] = Math.min(composite.min[axis], low);
        composite.max[axis] = Math.max(composite.max[axis], high);
      }
    });
    if (!composite.min.every(Number.isFinite) || !composite.max.every(Number.isFinite)) {
      throw new Error(part.id + ": auto-fit bounds are not finite");
    }
    let rawUniformAtOne = 1;
    try {
      rawUniformAtOne = fit.computeFit(slot, gun, composite).rawUniform;
    } catch (error) {
      throw new Error(part.id + ": " + error.message);
    }
    let scale = 1;
    if (Number.isFinite(rawUniformAtOne) && rawUniformAtOne > 0) {
      scale = rawUniformAtOne / clamp(rawUniformAtOne, lowLimit, highLimit);
    }
    scale = clamp(scale, lowLimit, highLimit);
    if (maxOffsetAtOne > 0) {
      const offsetCap = MAX_OFFSET / maxOffsetAtOne;
      if (scale > offsetCap) scale = Math.max(lowLimit, Math.min(scale, offsetCap));
    }
    const offsets = layout(scale);
    const clampHits = [];
    oriented.forEach((piece, index) => {
      offsets[index].forEach((value, axis) => {
        if (Math.abs(value) > MAX_OFFSET + 1e-9) {
          clampHits.push(
            "offset " +
              ["X", "Y", "Z"][axis] +
              " " +
              formatNumber(value, 3) +
              " m clamped to " +
              formatNumber(value < 0 ? -MAX_OFFSET : MAX_OFFSET, 3) +
              " m"
          );
        }
      });
      if (scale < lowLimit - 1e-9 || scale > highLimit + 1e-9) {
        clampHits.push(
          "scale " + formatNumber(scale, 3) + " clamped to " + formatNumber(lowLimit, 2) + " to " + formatNumber(highLimit, 2)
        );
      }
    });
    const rawRecipe = oriented.map((piece, index) => ({
      model: piece.model,
      offset: offsets[index],
      rotation: piece.rotation.slice(),
      scale,
      tint: piece.tint.slice(),
    }));
    const recipe = clampRecipe(slot, rawRecipe, data.rules.slotScaleLimits);
    const evaluated = evaluatePart({ id: part.id, slot }, family, recipe, data, fit);
    if (evaluated.ok && evaluated.fit && evaluated.fit.clamped) {
      const hit =
        "fit scale clamped to " +
        formatNumber(evaluated.fit.lowScale, 2) +
        " to " +
        formatNumber(evaluated.fit.highScale, 2);
      if (clampHits.indexOf(hit) === -1) clampHits.push(hit);
    }
    const boxes = boxSource(recipe, data);
    const warnings = [];
    if (boxes.guess) warnings.push(boxes.note);
    if (evaluated.ok) warnings.push(...evaluated.warnings);
    else warnings.push("Fit failed: " + evaluated.error);
    return {
      ok: evaluated.ok,
      error: evaluated.ok ? "" : evaluated.error,
      recipe,
      clampHits,
      warnings,
      boxes,
      evaluated,
      family,
      partId: part.id,
      slot,
    };
  } catch (error) {
    return failed(error);
  }
}

/* Run auto-fit over every part. Only recipes that fit successfully replace
 * their row; other tuned rows stay as they are. */
function autoFitAll(parts, family, recipes, data, fitApi) {
  const base = recipes || {};
  const next = {};
  Object.keys(base).forEach((key) => {
    next[key] = copyRecipe(base[key]);
  });
  const rows = [];
  const counts = { total: 0, real: 0, proxy: 0, mixed: 0, clamped: 0, warned: 0, failed: 0 };
  (parts || []).forEach((part) => {
    const input = base[part.id] || part.recipes || [];
    const result = autoFitPart(part, family, data, fitApi, input);
    counts.total += 1;
    if (!result.ok) {
      counts.failed += 1;
    } else {
      next[part.id] = copyRecipe(result.recipe);
      if (result.boxes.kind === "real") counts.real += 1;
      else if (result.boxes.kind === "proxy") counts.proxy += 1;
      else if (result.boxes.kind === "mixed") counts.mixed += 1;
    }
    if (result.clampHits.length) counts.clamped += 1;
    if (result.warnings.length) counts.warned += 1;
    rows.push({
      id: part.id,
      slot: part.slot || String(part.id).split(".")[0],
      ok: result.ok,
      error: result.error,
      boxKind: result.boxes.kind,
      boxesLabel: result.boxes.label,
      boxesNote: result.boxes.note,
      boxes: result.boxes,
      clampHits: result.clampHits.slice(),
      warnings: result.warnings.slice(),
      recipe: result.recipe,
    });
  });
  return { family, rows, recipes: next, counts };
}

/* Keep one auto-fit result without touching any other part's tuned recipe. */
function withAutoFitRecipe(recipes, partId, recipe) {
  const next = {};
  Object.keys(recipes || {}).forEach((key) => {
    next[key] = copyRecipe(recipes[key]);
  });
  next[partId] = copyRecipe(recipe);
  return next;
}

/* Add or replace one slot line in config.toml [items]. Returns the text and
 * whether it changed, so the editor only downloads config.toml when needed. */
function updateConfigItems(text, partId) {
  const source = String(text).replace(/\r\n/g, "\n");
  const slot = String(partId).split(".")[0];
  const lines = source.split("\n");
  let inItems = false;
  let start = -1;
  let end = lines.length;
  let found = -1;
  for (let i = 0; i < lines.length; i += 1) {
    const clean = stripComment(lines[i]).trim();
    if (clean.startsWith("[")) {
      if (inItems) {
        end = i;
        break;
      }
      if (clean === "[items]") {
        inItems = true;
        start = i;
      }
      continue;
    }
    if (!inItems) continue;
    const eq = clean.indexOf("=");
    if (eq > 0 && clean.slice(0, eq).trim() === slot) found = i;
  }
  const wanted = slot + ' = "' + partId.replace(/"/g, '\\"') + '"';
  if (found !== -1) {
    if (stripComment(lines[found]).trim() === wanted) return { text: source, changed: false };
    lines[found] = wanted;
    return { text: lines.join("\n"), changed: true };
  }
  if (start === -1) return { text: source, changed: false };
  let insertAt = end;
  while (insertAt > start + 1 && lines[insertAt - 1].trim() === "") insertAt -= 1;
  lines.splice(insertAt, 0, wanted);
  return { text: lines.join("\n"), changed: true };
}

const exported = {
  MAX_RECIPE_MODELS,
  MAX_OFFSET,
  OVERLAP_WARN,
  FLOAT_WARN,
  splitTopLevel,
  stripComment,
  parseRecipeValue,
  parseModelsToml,
  writeModelsToml,
  formatNumber,
  formatRecipeValue,
  sameRecipe,
  clampRecipe,
  quaternionFromEulerDegrees,
  eulerDegreesFromQuaternion,
  gunShapes,
  boxSource,
  autoFitPart,
  autoFitAll,
  copyRecipe,
  withAutoFitRecipe,
  placementAxis,
  boxDistance,
  overlapDepth,
  evaluatePart,
  warningsForFit,
  updateConfigItems,
};

if (typeof module !== "undefined" && module.exports) {
  module.exports = exported;
}
if (typeof window !== "undefined") {
  window.BoltOnTuning = exported;
}
})();
