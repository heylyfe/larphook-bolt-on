/* Fit maths ported line for line from native/bolt-on-mod/src/shape.rs.
 *
 * The generator and the drift check use this file. Nothing here touches the
 * game or changes runtime behaviour: the viewer only reads the same recipe
 * rows and the same per-slot rules. Units are metres, X forward, Y up, Z width.
 */

/* Wrapped so both classic inline scripts can share one page scope. */
(function () {
"use strict";

const MAX_RECIPE_MODELS = 6;

/* Limits come from native/bolt-on-mod/src/fit_limits.rs. Node reads that file
 * directly; the offline page gets the same parsed table from its data block. */
let SLOT_LIMITS = null;
let DEFAULT_LIMITS = null;

function parseSharedLimits(text) {
  const limits = {};
  for (const match of text.matchAll(/\("([a-z_]+)",\s*([-0-9.]+),\s*([-0-9.]+)\)/g)) {
    limits[match[1]] = [Number(match[2]), Number(match[3])];
  }
  const fallback = text.match(/DEFAULT_SCALE_LIMITS:\s*\(f32,\s*f32\)\s*=\s*\(([-0-9.]+),\s*([-0-9.]+)\)/);
  if (!fallback) throw new Error("DEFAULT_SCALE_LIMITS not found in fit_limits.rs");
  limits.other = [Number(fallback[1]), Number(fallback[2])];
  return limits;
}

function setSlotScaleLimits(limits) {
  if (!limits || !limits.other) throw new Error("slot scale limits need an other entry");
  SLOT_LIMITS = limits;
  DEFAULT_LIMITS = limits.other;
}

function ensureSlotScaleLimits() {
  if (SLOT_LIMITS) return;
  if (typeof require === "function") {
    const fs = require("fs");
    const path = require("path");
    const file = path.join(__dirname, "..", "..", "native", "bolt-on-mod", "src", "fit_limits.rs");
    setSlotScaleLimits(parseSharedLimits(fs.readFileSync(file, "utf8")));
    return;
  }
  throw new Error("slot scale limits were not provided");
}

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

function defaultTint() {
  return [1, 1, 1, 1];
}

function identityRotation() {
  return [0, 0, 0, 1];
}

/* Pure JS port of shape::rotation_axes. Returned as columns, matching Rust. */
function rotationAxes(rotation) {
  let [x, y, z, w] = rotation;
  const length = Math.hypot(x, y, z, w);
  if (!Number.isFinite(length) || length < 1e-8) {
    return [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ];
  }
  x /= length;
  y /= length;
  z /= length;
  w /= length;
  return [
    [1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)],
    [2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w)],
    [2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y)],
  ];
}

function rotateVector(rotation, vector) {
  const axes = rotationAxes(rotation);
  return [
    axes[0][0] * vector[0] + axes[1][0] * vector[1] + axes[2][0] * vector[2],
    axes[0][1] * vector[0] + axes[1][1] * vector[1] + axes[2][1] * vector[2],
    axes[0][2] * vector[0] + axes[1][2] * vector[1] + axes[2][2] * vector[2],
  ];
}

function multiplyQuaternions(left, right) {
  return [
    left[3] * right[0] + left[0] * right[3] + left[1] * right[2] - left[2] * right[1],
    left[3] * right[1] - left[0] * right[2] + left[1] * right[3] + left[2] * right[0],
    left[3] * right[2] + left[0] * right[1] - left[1] * right[0] + left[2] * right[3],
    left[3] * right[3] - left[0] * right[0] - left[1] * right[1] - left[2] * right[2],
  ];
}

function determinant(rows) {
  return (
    rows[0][0] * (rows[1][1] * rows[2][2] - rows[1][2] * rows[2][1]) -
    rows[0][1] * (rows[1][0] * rows[2][2] - rows[1][2] * rows[2][0]) +
    rows[0][2] * (rows[1][0] * rows[2][1] - rows[1][1] * rows[2][0])
  );
}

function quaternionFromMatrix(rows) {
  const trace = rows[0][0] + rows[1][1] + rows[2][2];
  let x;
  let y;
  let z;
  let w;
  if (trace > 0) {
    const s = Math.sqrt(trace + 1) * 2;
    w = 0.25 * s;
    x = (rows[2][1] - rows[1][2]) / s;
    y = (rows[0][2] - rows[2][0]) / s;
    z = (rows[1][0] - rows[0][1]) / s;
  } else if (rows[0][0] > rows[1][1] && rows[0][0] > rows[2][2]) {
    const s = Math.sqrt(1 + rows[0][0] - rows[1][1] - rows[2][2]) * 2;
    w = (rows[2][1] - rows[1][2]) / s;
    x = 0.25 * s;
    y = (rows[0][1] + rows[1][0]) / s;
    z = (rows[0][2] + rows[2][0]) / s;
  } else if (rows[1][1] > rows[2][2]) {
    const s = Math.sqrt(1 + rows[1][1] - rows[0][0] - rows[2][2]) * 2;
    w = (rows[0][2] - rows[2][0]) / s;
    x = (rows[0][1] + rows[1][0]) / s;
    y = 0.25 * s;
    z = (rows[1][2] + rows[2][1]) / s;
  } else {
    const s = Math.sqrt(1 + rows[2][2] - rows[0][0] - rows[1][1]) * 2;
    w = (rows[1][0] - rows[0][1]) / s;
    x = (rows[0][2] + rows[2][0]) / s;
    y = (rows[1][2] + rows[2][1]) / s;
    z = 0.25 * s;
  }
  const length = Math.hypot(x, y, z, w);
  if (Number.isFinite(length) && length > 1e-8) {
    return [x / length, y / length, z / length, w / length];
  }
  return [0, 0, 0, 1];
}

/* Port of shape::slot_rotation. */
function slotRotation(slot, part) {
  const spans = [
    Math.max(Math.abs(part.max[0] - part.min[0]), 1e-6),
    Math.max(Math.abs(part.max[1] - part.min[1]), 1e-6),
    Math.max(Math.abs(part.max[2] - part.min[2]), 1e-6),
  ];
  const order = [0, 1, 2].sort((a, b) => {
    const diff = spans[b] - spans[a];
    return diff !== 0 ? diff : a - b;
  });
  let srcX;
  let srcY;
  let srcZ;
  if (slot === "charm") {
    [srcX, srcY, srcZ] = [order[2], order[0], order[1]];
  } else if (
    (slot === "underbarrel" || slot === "bipod" || slot === "magazine") &&
    spans[1] >= Math.max(spans[0], spans[2])
  ) {
    const horizontal = spans[0] >= spans[2] ? 0 : 2;
    const depth = spans[0] >= spans[2] ? 2 : 0;
    [srcX, srcY, srcZ] = [horizontal, 1, depth];
  } else {
    [srcX, srcY, srcZ] = [order[0], order[1], order[2]];
  }
  const rows = [
    [0, 0, 0],
    [0, 0, 0],
    [0, 0, 0],
  ];
  rows[0][srcX] = 1;
  rows[1][srcY] = 1;
  rows[2][srcZ] = 1;
  if (determinant(rows) < 0) {
    rows[2][srcZ] = -1;
  }
  return quaternionFromMatrix(rows);
}

function rotatedBounds(part, rotation) {
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (const x of [part.min[0], part.max[0]]) {
    for (const y of [part.min[1], part.max[1]]) {
      for (const z of [part.min[2], part.max[2]]) {
        const point = rotateVector(rotation, [x, y, z]);
        for (let axis = 0; axis < 3; axis += 1) {
          min[axis] = Math.min(min[axis], point[axis]);
          max[axis] = Math.max(max[axis], point[axis]);
        }
      }
    }
  }
  return { min, max };
}

function slotTargetSize(slot, gunSize) {
  const length = Math.max(Math.abs(gunSize[0]), 0.001);
  const height = Math.max(Math.abs(gunSize[1]), 0.001);
  const width = Math.max(Math.abs(gunSize[2]), 0.001);
  switch (slot) {
    case "muzzle":
      return [0.30 * length, 0.26 * height, 0.85 * width];
    case "barrel":
      return [0.34 * length, 0.20 * height, 0.75 * width];
    case "stock":
      return [0.34 * length, 0.36 * height, 0.85 * width];
    case "optic":
      return [0.28 * length, 0.24 * height, 0.85 * width];
    case "underbarrel":
      return [0.20 * length, 0.28 * height, 0.85 * width];
    case "laser":
      return [0.16 * length, 0.24 * height, 0.75 * width];
    case "bipod":
      return [0.16 * length, 0.28 * height, 0.80 * width];
    case "bayonet":
      return [0.26 * length, 0.14 * height, 0.55 * width];
    case "flashlight":
      return [0.14 * length, 0.22 * height, 0.70 * width];
    case "grenade_launcher":
      return [0.24 * length, 0.30 * height, 0.85 * width];
    case "magazine":
      return [0.18 * length, 0.36 * height, 0.85 * width];
    case "ammo":
      return [0.14 * length, 0.16 * height, 0.60 * width];
    case "charm":
      return [0.08 * length, 0.18 * height, 0.50 * width];
    default:
      return [0.22 * length, 0.22 * height, 0.22 * width];
  }
}

/* Port of shape::slot_scale_limits, backed by the shared limits file. */
function slotScaleLimits(slot) {
  ensureSlotScaleLimits();
  return SLOT_LIMITS[slot] || DEFAULT_LIMITS;
}

function fallbackAnchor(bounds, slot) {
  const centre = [
    (bounds.min[0] + bounds.max[0]) / 2,
    (bounds.min[1] + bounds.max[1]) / 2,
    (bounds.min[2] + bounds.max[2]) / 2,
  ];
  const length = bounds.max[0] - bounds.min[0];
  const halfWidth = (bounds.max[2] - bounds.min[2]) / 2;
  switch (slot) {
    case "muzzle":
      return [bounds.max[0], centre[1], centre[2]];
    case "barrel":
      return [bounds.max[0] - length * 0.18, centre[1], centre[2]];
    case "optic":
      return [centre[0], bounds.max[1], centre[2]];
    case "underbarrel":
      return [centre[0] + length * 0.12, bounds.min[1], centre[2]];
    case "laser":
      return [centre[0] + length * 0.07, bounds.min[1], centre[2]];
    case "bipod":
      return [centre[0] + length * 0.10, bounds.min[1], centre[2]];
    case "bayonet":
      return [centre[0] + length * 0.28, bounds.min[1], centre[2]];
    case "flashlight":
      return [centre[0] + length * 0.16, bounds.min[1], centre[2]];
    case "grenade_launcher":
      return [centre[0] + length * 0.20, bounds.min[1], centre[2]];
    case "magazine":
      return [centre[0], bounds.min[1], centre[2]];
    case "stock":
      return [bounds.min[0], centre[1], centre[2]];
    case "ammo":
      return [centre[0] - length * 0.08, bounds.min[1], centre[2] + halfWidth];
    case "charm":
      return [centre[0] - length * 0.22, bounds.min[1], centre[2] + halfWidth];
    default:
      return [centre[0], bounds.max[1], centre[2]];
  }
}

/* Port of shape::compute_fit. */
function computeFit(slot, gun, part) {
  const gunSize = [
    Math.max(Math.abs(gun.max[0] - gun.min[0]), 0.001),
    Math.max(Math.abs(gun.max[1] - gun.min[1]), 0.001),
    Math.max(Math.abs(gun.max[2] - gun.min[2]), 0.001),
  ];
  const rotation = slotRotation(slot, part);
  const rotated = rotatedBounds(part, rotation);
  const rotatedSize = [
    Math.max(Math.abs(rotated.max[0] - rotated.min[0]), 0.001),
    Math.max(Math.abs(rotated.max[1] - rotated.min[1]), 0.001),
    Math.max(Math.abs(rotated.max[2] - rotated.min[2]), 0.001),
  ];
  const target = slotTargetSize(slot, gunSize);
  const rawUniform = Math.min(
    target[0] / rotatedSize[0],
    target[1] / rotatedSize[1],
    target[2] / rotatedSize[2],
  );
  if (!Number.isFinite(rawUniform) || rawUniform <= 0) {
    throw new Error("part bounds cannot be scaled sensibly to the gun box");
  }
  const [minScale, maxScale] = slotScaleLimits(slot);
  const uniform = clamp(rawUniform, minScale, maxScale);
  const scale = [uniform, uniform, uniform];
  const center = [
    ((rotated.min[0] + rotated.max[0]) / 2) * scale[0],
    ((rotated.min[1] + rotated.max[1]) / 2) * scale[1],
    ((rotated.min[2] + rotated.max[2]) / 2) * scale[2],
  ];
  const origin = [-center[0], -center[1], -center[2]];
  switch (slot) {
    case "muzzle":
    case "barrel":
      origin[0] = -rotated.min[0] * scale[0];
      break;
    case "stock":
      origin[0] = -rotated.max[0] * scale[0];
      break;
    case "optic":
    case "paint":
      origin[1] = -rotated.min[1] * scale[1];
      break;
    case "underbarrel":
    case "laser":
    case "magazine":
    case "ammo":
    case "charm":
    case "bipod":
    case "flashlight":
    case "grenade_launcher":
      origin[1] = -rotated.max[1] * scale[1];
      break;
    case "bayonet":
      origin[0] = -rotated.min[0] * scale[0];
      origin[1] = -rotated.max[1] * scale[1];
      break;
    default:
      break;
  }
  return {
    rotation,
    scale,
    localOrigin: origin,
    size: [
      rotatedSize[0] * scale[0],
      rotatedSize[1] * scale[1],
      rotatedSize[2] * scale[2],
    ],
    rawUniform,
    uniformScale: uniform,
    lowScale: minScale,
    highScale: maxScale,
    clamped: uniform !== rawUniform,
    target,
  };
}

function isSaneBounds(bounds) {
  return (
    bounds &&
    bounds.min.length === 3 &&
    bounds.max.length === 3 &&
    bounds.min.every(Number.isFinite) &&
    bounds.max.every(Number.isFinite) &&
    bounds.max.every((value, axis) => value > bounds.min[axis])
  );
}

/* Read the model box from one model-catalog.json row. A row with
 * source "real" must carry finite min/max with max > min on every axis and is
 * used unchanged. A proxy row is sized from its positive dims and centred on
 * the origin. Any missing or invalid box throws; nothing is invented. */
function boundsFromEntry(entry, label) {
  const name = label || "model";
  if (!entry || typeof entry !== "object") {
    throw new Error(`${name}: missing model catalog entry`);
  }
  if (entry.source === "real") {
    if (!isSaneBounds(entry)) {
      throw new Error(`${name}: real box needs finite min/max and max > min on every axis`);
    }
    return { source: "real", min: entry.min.slice(), max: entry.max.slice() };
  }
  if (entry.source === "proxy" || entry.source === undefined) {
    const dims = entry.dims;
    if (
      !Array.isArray(dims) ||
      dims.length !== 3 ||
      dims.some((value) => !Number.isFinite(value) || value <= 0)
    ) {
      throw new Error(`${name}: proxy box needs three positive finite dims`);
    }
    return {
      source: "proxy",
      min: [-dims[0] / 2, -dims[1] / 2, -dims[2] / 2],
      max: [dims[0] / 2, dims[1] / 2, dims[2] / 2],
    };
  }
  throw new Error(`${name}: bad box source ${entry.source}`);
}

function cornersOfBounds(bounds) {
  const out = [];
  for (const x of [bounds.min[0], bounds.max[0]]) {
    for (const y of [bounds.min[1], bounds.max[1]]) {
      for (const z of [bounds.min[2], bounds.max[2]]) {
        out.push([x, y, z]);
      }
    }
  }
  return out;
}

/* Port of shape::fit_part_recipe_checked plus the world-space corners and the
 * flush gap that placed_model_bounds and model_contact_local expose. */
function fitPartRecipe(slot, gun, pieces) {
  if (!pieces.length) {
    throw new Error("recipe has no models");
  }
  if (pieces.length > MAX_RECIPE_MODELS) {
    throw new Error(`recipe has ${pieces.length} models; the limit is ${MAX_RECIPE_MODELS}`);
  }
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (const piece of pieces) {
    if (!isSaneBounds(piece.bounds)) {
      throw new Error(`recipe model ${piece.name} has invalid bounds`);
    }
    if (!piece.offset.every(Number.isFinite)) {
      throw new Error(`recipe model ${piece.name} has invalid offset`);
    }
    if (!piece.rotation.every(Number.isFinite)) {
      throw new Error(`recipe model ${piece.name} has invalid rotation`);
    }
    if (!Number.isFinite(piece.scale) || piece.scale <= 0) {
      throw new Error(`recipe model ${piece.name} has invalid scale`);
    }
    const rotated = rotatedBounds(piece.bounds, piece.rotation);
    for (let axis = 0; axis < 3; axis += 1) {
      const low = rotated.min[axis] * piece.scale + piece.offset[axis];
      const high = rotated.max[axis] * piece.scale + piece.offset[axis];
      min[axis] = Math.min(min[axis], low);
      max[axis] = Math.max(max[axis], high);
    }
  }
  const composite = { min, max };
  if (!isSaneBounds(composite)) {
    throw new Error("recipe combined bounds are finite or have zero size");
  }
  const fit = computeFit(slot, gun, composite);
  const uniform = fit.scale[0];
  const anchor = fallbackAnchor(gun, slot);
  const models = pieces.map((piece) => {
    const rotatedOffset = rotateVector(fit.rotation, piece.offset);
    const localOrigin = [
      fit.localOrigin[0] + uniform * rotatedOffset[0],
      fit.localOrigin[1] + uniform * rotatedOffset[1],
      fit.localOrigin[2] + uniform * rotatedOffset[2],
    ];
    let rotation = multiplyQuaternions(fit.rotation, piece.rotation);
    const length = Math.hypot(rotation[0], rotation[1], rotation[2], rotation[3]);
    if (length > 1e-8 && Number.isFinite(length)) {
      rotation = rotation.map((value) => value / length);
    } else {
      rotation = fit.rotation.slice();
    }
    const scale = uniform * piece.scale;
    const origin = [
      anchor[0] + localOrigin[0],
      anchor[1] + localOrigin[1],
      anchor[2] + localOrigin[2],
    ];
    const corners = cornersOfBounds(piece.bounds).map((corner) => {
      const turned = rotateVector(rotation, corner);
      return [
        origin[0] + turned[0] * scale,
        origin[1] + turned[1] * scale,
        origin[2] + turned[2] * scale,
      ];
    });
    const worldMin = [Infinity, Infinity, Infinity];
    const worldMax = [-Infinity, -Infinity, -Infinity];
    for (const corner of corners) {
      for (let axis = 0; axis < 3; axis += 1) {
        worldMin[axis] = Math.min(worldMin[axis], corner[axis]);
        worldMax[axis] = Math.max(worldMax[axis], corner[axis]);
      }
    }
    return {
      name: piece.name,
      key: piece.key,
      offset: piece.offset.slice(),
      rotation,
      localOrigin,
      scale: [scale, scale, scale],
      tint: piece.tint ? piece.tint.slice() : defaultTint(),
      boundsSource: piece.boundsSource || "proxy",
      bounds: { min: piece.bounds.min.slice(), max: piece.bounds.max.slice() },
      corners,
      worldMin,
      worldMax,
    };
  });
  const worldMin = [Infinity, Infinity, Infinity];
  const worldMax = [-Infinity, -Infinity, -Infinity];
  for (const model of models) {
    for (let axis = 0; axis < 3; axis += 1) {
      worldMin[axis] = Math.min(worldMin[axis], model.worldMin[axis]);
      worldMax[axis] = Math.max(worldMax[axis], model.worldMax[axis]);
    }
  }
  /* The mounting face is the part of the composite touching the slot bone on
   * the placement axis. Its signed gap from the anchor is the flush distance. */
  let flushAxis = 1;
  let flushSign = 1;
  switch (slot) {
    case "muzzle":
    case "barrel":
      flushAxis = 0;
      flushSign = 1;
      break;
    case "stock":
      flushAxis = 0;
      flushSign = -1;
      break;
    case "optic":
    case "paint":
      flushAxis = 1;
      flushSign = 1;
      break;
    case "underbarrel":
    case "laser":
    case "magazine":
    case "ammo":
    case "charm":
    case "bipod":
    case "flashlight":
    case "grenade_launcher":
      flushAxis = 1;
      flushSign = -1;
      break;
    case "bayonet":
      flushAxis = 0;
      flushSign = 1;
      break;
    default:
      break;
  }
  let face = flushSign > 0 ? worldMin[flushAxis] : worldMax[flushAxis];
  const flushDistance = Math.abs(face - anchor[flushAxis]);
  const contact = [
    (worldMin[0] + worldMax[0]) / 2 - anchor[0],
    (worldMin[1] + worldMax[1]) / 2 - anchor[1],
    (worldMin[2] + worldMax[2]) / 2 - anchor[2],
  ];
  void flushAxis;
  return {
    ok: true,
    anchor,
    rotation: fit.rotation,
    size: fit.size,
    localOrigin: fit.localOrigin,
    rawScale: fit.rawUniform,
    uniformScale: fit.uniformScale,
    lowScale: fit.lowScale,
    highScale: fit.highScale,
    clamped: fit.clamped,
    targetSize: fit.target,
    flushAxis: slot === "muzzle" || slot === "barrel" || slot === "stock" ? 0 : 1,
    flushDistance,
    face,
    contact,
    worldMin,
    worldMax,
    models,
  };
}

/* Fit one recipe using the catalog's real boxes when present and proxy boxes
 * otherwise. The scale clamp and flush rule are the same as fitPartRecipe. */
function fitPartRecipeFromCatalog(slot, gun, pieces, catalog) {
  const withBoxes = pieces.map((piece) => {
    const name = piece.model || piece.name;
    const box = boundsFromEntry(catalog && catalog[name], name);
    return {
      ...piece,
      name,
      bounds: { min: box.min, max: box.max },
      boundsSource: box.source,
    };
  });
  return fitPartRecipe(slot, gun, withBoxes);
}

const exported = {
  MAX_RECIPE_MODELS,
  parseSharedLimits,
  setSlotScaleLimits,
  boundsFromEntry,
  fitPartRecipeFromCatalog,
  rotationAxes,
  rotateVector,
  multiplyQuaternions,
  slotRotation,
  rotatedBounds,
  slotTargetSize,
  slotScaleLimits,
  fallbackAnchor,
  computeFit,
  fitPartRecipe,
  isSaneBounds,
  defaultTint,
  identityRotation,
};

if (typeof module !== "undefined" && module.exports) {
  module.exports = exported;
}
if (typeof window !== "undefined") {
  window.BoltOnFit = exported;
}
})();
