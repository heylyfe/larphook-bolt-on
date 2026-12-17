/* Render a few preview pages to PNG with Node only.
 *
 * Uses the existing pure-JS PNG writer in tools/bolt-on-models/build_icons.js.
 * No browser, no ImageMagick, no Python, no new dependency. The drawings are
 * simplified page previews of the viewer, not browser screenshots.
 */

"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { writePng } = require("../bolt-on-models/build_icons.js");

const FONT = {
  A: ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
  B: ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
  C: ["01110", "10001", "10000", "10000", "10000", "10001", "01110"],
  D: ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
  E: ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
  F: ["11111", "10000", "10000", "11110", "10000", "10000", "10000"],
  G: ["01110", "10001", "10000", "10111", "10001", "10001", "01111"],
  H: ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
  I: ["01110", "00100", "00100", "00100", "00100", "00100", "01110"],
  J: ["00111", "00010", "00010", "00010", "00010", "10010", "01100"],
  K: ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
  L: ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
  M: ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
  N: ["10001", "11001", "10101", "10011", "10001", "10001", "10001"],
  O: ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
  P: ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
  Q: ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
  R: ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
  S: ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
  T: ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
  U: ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
  V: ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
  W: ["10001", "10001", "10001", "10101", "10101", "10101", "01010"],
  X: ["10001", "10001", "01010", "00100", "01010", "10001", "10001"],
  Y: ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
  Z: ["11111", "00001", "00010", "00100", "01000", "10000", "11111"],
  0: ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
  1: ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
  2: ["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
  3: ["11110", "00001", "00001", "01110", "00001", "00001", "11110"],
  4: ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
  5: ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
  6: ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
  7: ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
  8: ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
  9: ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
  " ": ["00000", "00000", "00000", "00000", "00000", "00000", "00000"],
  "'": ["00100", "00100", "01000", "00000", "00000", "00000", "00000"],
  "!": ["00100", "00100", "00100", "00100", "00100", "00000", "00100"],
  ".": ["00000", "00000", "00000", "00000", "00000", "00110", "00110"],
  ",": ["00000", "00000", "00000", "00000", "00110", "00100", "01000"],
  ":": ["00000", "00110", "00110", "00000", "00110", "00110", "00000"],
  "-": ["00000", "00000", "00000", "11111", "00000", "00000", "00000"],
  "_": ["00000", "00000", "00000", "00000", "00000", "00000", "11111"],
  "/": ["00001", "00010", "00010", "00100", "01000", "01000", "10000"],
  "+": ["00000", "00100", "00100", "11111", "00100", "00100", "00000"],
  "(": ["00010", "00100", "01000", "01000", "01000", "00100", "00010"],
  ")": ["01000", "00100", "00010", "00010", "00010", "00100", "01000"],
  "[": ["01110", "01000", "01000", "01000", "01000", "01000", "01110"],
  "]": ["01110", "00010", "00010", "00010", "00010", "00010", "01110"],
  "%": ["11001", "11010", "00010", "00100", "01000", "01011", "10011"],
  "#": ["01010", "01010", "11111", "01010", "11111", "01010", "01010"],
  "=": ["00000", "00000", "11111", "00000", "11111", "00000", "00000"],
  "?": ["01110", "10001", "00001", "00010", "00100", "00000", "00100"],
  ">": ["10000", "01000", "00100", "00010", "00100", "01000", "10000"],
  "<": ["00001", "00010", "00100", "01000", "00100", "00010", "00001"],
  "|": ["00100", "00100", "00100", "00100", "00100", "00100", "00100"],
  "*": ["00000", "10101", "01110", "11111", "01110", "10101", "00000"],
};

class Raster {
  constructor(width, height, bg) {
    this.width = width;
    this.height = height;
    this.data = Buffer.alloc(width * height * 4);
    this.fill(0, 0, width, height, bg || [13, 17, 23, 255]);
  }

  blend(x, y, color) {
    const xi = Math.round(x);
    const yi = Math.round(y);
    if (xi < 0 || yi < 0 || xi >= this.width || yi >= this.height) return;
    const at = (yi * this.width + xi) * 4;
    const alpha = (color[3] === undefined ? 255 : color[3]) / 255;
    if (alpha <= 0) return;
    if (alpha >= 1) {
      this.data[at] = color[0];
      this.data[at + 1] = color[1];
      this.data[at + 2] = color[2];
      this.data[at + 3] = 255;
      return;
    }
    this.data[at] = Math.round(this.data[at] * (1 - alpha) + color[0] * alpha);
    this.data[at + 1] = Math.round(this.data[at + 1] * (1 - alpha) + color[1] * alpha);
    this.data[at + 2] = Math.round(this.data[at + 2] * (1 - alpha) + color[2] * alpha);
    this.data[at + 3] = 255;
  }

  fill(x, y, w, h, color) {
    const x0 = Math.max(0, Math.floor(x));
    const y0 = Math.max(0, Math.floor(y));
    const x1 = Math.min(this.width, Math.ceil(x + w));
    const y1 = Math.min(this.height, Math.ceil(y + h));
    for (let yy = y0; yy < y1; yy += 1) {
      for (let xx = x0; xx < x1; xx += 1) this.blend(xx, yy, color);
    }
  }

  line(x0, y0, x1, y1, color, thickness) {
    const width = thickness || 1;
    const steps = Math.max(1, Math.ceil(Math.hypot(x1 - x0, y1 - y0) * 1.5));
    for (let i = 0; i <= steps; i += 1) {
      const t = i / steps;
      const x = x0 + (x1 - x0) * t;
      const y = y0 + (y1 - y0) * t;
      if (width <= 1) {
        this.blend(x, y, color);
      } else {
        for (let dx = -width; dx <= width; dx += 1) {
          for (let dy = -width; dy <= width; dy += 1) {
            if (dx * dx + dy * dy <= width * width) this.blend(x + dx, y + dy, color);
          }
        }
      }
    }
  }

  polygon(points, fillColor, strokeColor, strokeWidth) {
    if (!points.length) return;
    if (fillColor) {
      let minY = Infinity;
      let maxY = -Infinity;
      points.forEach((p) => {
        minY = Math.min(minY, p[1]);
        maxY = Math.max(maxY, p[1]);
      });
      const yStart = Math.max(0, Math.floor(minY));
      const yEnd = Math.min(this.height - 1, Math.ceil(maxY));
      for (let y = yStart; y <= yEnd; y += 1) {
        const crossings = [];
        for (let i = 0; i < points.length; i += 1) {
          const a = points[i];
          const b = points[(i + 1) % points.length];
          if ((a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y)) {
            const t = (y - a[1]) / (b[1] - a[1]);
            crossings.push(a[0] + (b[0] - a[0]) * t);
          }
        }
        crossings.sort((a, b) => a - b);
        for (let i = 0; i + 1 < crossings.length; i += 2) {
          const x0 = Math.max(0, Math.ceil(crossings[i]));
          const x1 = Math.min(this.width - 1, Math.floor(crossings[i + 1]));
          for (let x = x0; x <= x1; x += 1) this.blend(x, y, fillColor);
        }
      }
    }
    if (strokeColor) {
      for (let i = 0; i < points.length; i += 1) {
        const a = points[i];
        const b = points[(i + 1) % points.length];
        this.line(a[0], a[1], b[0], b[1], strokeColor, strokeWidth || 1);
      }
    }
  }

  text(x, y, text, color, scale) {
    const s = scale || 1;
    const value = String(text === undefined || text === null ? "" : text).toUpperCase();
    let cursor = x;
    for (const ch of value) {
      const glyph = FONT[ch] || FONT["?"];
      for (let row = 0; row < 7; row += 1) {
        for (let col = 0; col < 5; col += 1) {
          if (glyph[row][col] === "1") {
            this.fill(cursor + col * s, y + row * s, s, s, color);
          }
        }
      }
      cursor += 6 * s;
    }
    return cursor - x;
  }

  textWidth(text, scale) {
    return String(text === undefined ? "" : text).length * 6 * (scale || 1);
  }
}

function rgb(hex) {
  const clean = String(hex).replace("#", "");
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
    255,
  ];
}

const COLORS = {
  bg: [13, 17, 23, 255],
  panel: [21, 28, 39, 255],
  panel2: [27, 36, 50, 255],
  line: [42, 54, 72, 255],
  text: [231, 237, 245, 255],
  muted: [154, 169, 189, 255],
  warn: [255, 210, 122, 255],
  gunFill: [148, 163, 184, 30],
  gunStroke: [96, 112, 137, 255],
  stockFill: [148, 163, 184, 80],
  stockStroke: [168, 183, 202, 255],
};

function gunShapes(data, family) {
  const b = data.families[family] || data.families.rifle;
  const min = b.min;
  const max = b.max;
  const L = max[0] - min[0];
  const H = max[1] - min[1];
  const W = max[2] - min[2];
  const zc = (min[2] + max[2]) / 2;
  const box = (x0, x1, y0, y1, z0, z1) => ({
    min: [min[0] + x0 * L, min[1] + y0 * H, zc + z0 * W],
    max: [min[0] + x1 * L, min[1] + y1 * H, zc + z1 * W],
  });
  const shapes = [
    box(0.22, 0.68, 0.34, 0.78, -0.36, 0.36),
    box(0.68, 1.0, 0.43, 0.57, -0.14, 0.14),
    box(0.34, 0.64, 0.78, 1.0, -0.16, 0.16),
    box(0.26, 0.38, 0.0, 0.34, -0.25, 0.25),
    box(0.50, 0.68, 0.0, 0.10, -0.20, 0.20),
    box(0.54, 0.68, 0.20, 0.40, -0.26, 0.26),
  ];
  if (family !== "shotgun") shapes.push(box(0.42, 0.52, 0.0, 0.36, -0.22, 0.22));
  if (family !== "pistol") shapes.push(box(0.0, 0.22, 0.30, 0.72, -0.26, 0.26));
  return shapes;
}

function boundsCorners(box) {
  const out = [];
  for (const x of [box.min[0], box.max[0]]) {
    for (const y of [box.min[1], box.max[1]]) {
      for (const z of [box.min[2], box.max[2]]) out.push([x, y, z]);
    }
  }
  return out;
}

const EDGES = [
  [0, 1], [2, 3], [4, 5], [6, 7],
  [0, 2], [1, 3], [4, 6], [5, 7],
  [0, 4], [1, 5], [2, 6], [3, 7],
];

const VIEWS = {
  side: { label: "LEFT SIDE", u: (p) => p[0], v: (p) => -p[1] },
  top: { label: "TOP", u: (p) => p[0], v: (p) => p[2] },
  front: { label: "FRONT", u: (p) => p[2], v: (p) => -p[1] },
};

function hull2d(points) {
  if (points.length <= 2) return points.slice();
  const pts = points.map((p) => [p[0], p[1]]);
  pts.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const dedup = [];
  pts.forEach((p) => {
    if (!dedup.length || dedup[dedup.length - 1][0] !== p[0] || dedup[dedup.length - 1][1] !== p[1]) dedup.push(p);
  });
  if (dedup.length <= 2) return dedup;
  const cross = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower = [];
  dedup.forEach((p) => {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 0) lower.pop();
    lower.push(p);
  });
  const upper = [];
  for (let i = dedup.length - 1; i >= 0; i -= 1) {
    const p = dedup[i];
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 0) upper.pop();
    upper.push(p);
  }
  lower.pop();
  upper.pop();
  return lower.concat(upper);
}

function drawScene(raster, rect, data, options) {
  const view = VIEWS[options.view] || VIEWS.side;
  const family = options.family || "rifle";
  const shapes = gunShapes(data, family);
  const parts = options.parts || [];
  const allPoints = [];
  shapes.forEach((box) => boundsCorners(box).forEach((p) => allPoints.push(p)));
  parts.forEach((entry) => entry.fit.models.forEach((model) => model.corners.forEach((p) => allPoints.push(p))));
  const us = allPoints.map(view.u);
  const vs = allPoints.map(view.v);
  const minU = Math.min(...us);
  const maxU = Math.max(...us);
  const minV = Math.min(...vs);
  const maxV = Math.max(...vs);
  const spanU = Math.max(maxU - minU, 0.01);
  const spanV = Math.max(maxV - minV, 0.01);
  const pad = options.thumb ? 8 : 18;
  const scale = Math.min((rect.w - pad * 2) / spanU, (rect.h - pad * 2) / spanV);
  const midU = (minU + maxU) / 2;
  const midV = (minV + maxV) / 2;
  const centerX = rect.x + rect.w / 2;
  const centerY = rect.y + rect.h / 2;
  const screen = (point) => [
    centerX + (view.u(point) - midU) * scale,
    centerY + (view.v(point) - midV) * scale,
  ];
  if (options.background) {
    raster.fill(rect.x, rect.y, rect.w, rect.h, options.background);
  }
  shapes.forEach((box) => {
    const projected = boundsCorners(box).map(screen);
    const hull = hull2d(projected);
    raster.polygon(
      hull,
      options.stock ? COLORS.stockFill : COLORS.gunFill,
      options.stock ? COLORS.stockStroke : COLORS.gunStroke,
      options.thumb ? 1 : 1,
    );
    if (!options.thumb) {
      EDGES.forEach((edge) => {
        const a = projected[edge[0]];
        const b = projected[edge[1]];
        raster.line(a[0], a[1], b[0], b[1], [148, 163, 184, 40], 0);
      });
    }
  });
  parts.forEach((entry) => {
    const base = rgb(data.slotColors[entry.part.slot] || "#a9b4c2");
    entry.fit.models.forEach((model, index) => {
      const projected = model.corners.map(screen);
      const hull = hull2d(projected);
      raster.polygon(
        hull,
        [base[0], base[1], base[2], options.thumb ? 200 : 170],
        base,
        options.thumb ? 1 : 1,
      );
      if (!options.thumb) {
        EDGES.forEach((edge) => {
          const a = projected[edge[0]];
          const b = projected[edge[1]];
          raster.line(a[0], a[1], b[0], b[1], [255, 255, 255, 110], 0);
        });
      }
      if (!options.thumb && entry.fit.models.length > 1) {
        const cx = projected.reduce((sum, p) => sum + p[0], 0) / projected.length;
        const cy = projected.reduce((sum, p) => sum + p[1], 0) / projected.length;
        raster.fill(cx - 4, cy - 4, 9, 9, [13, 17, 23, 255]);
        raster.text(cx - 2, cy - 3, String(index + 1), COLORS.text, 1);
      }
    });
    if (!options.thumb && entry.fit.anchor) {
      const a = screen(entry.fit.anchor);
      raster.line(a[0] - 5, a[1], a[0] + 5, a[1], base, 1);
      raster.line(a[0], a[1] - 5, a[0], a[1] + 5, base, 1);
    }
  });
}

function panel(raster, x, y, w, h, title, subtitle) {
  raster.fill(x, y, w, h, COLORS.panel);
  raster.fill(x, y, w, 1, COLORS.line);
  raster.fill(x, y + h - 1, w, 1, COLORS.line);
  raster.fill(x, y, 1, h, COLORS.line);
  raster.fill(x + w - 1, y, 1, h, COLORS.line);
  if (title) raster.text(x + 10, y + 9, title, COLORS.text, 1);
  if (subtitle) raster.text(x + 10, y + 21, subtitle, COLORS.muted, 1);
}

function wrapText(raster, x, y, text, color, maxChars, lineHeight) {
  const words = String(text).split(/\s+/);
  let line = "";
  let at = y;
  words.forEach((word) => {
    const test = line ? line + " " + word : word;
    if (test.length > maxChars && line) {
      raster.text(x, at, line, color, 1);
      at += lineHeight || 10;
      line = word;
    } else {
      line = test;
    }
  });
  if (line) {
    raster.text(x, at, line, color, 1);
    at += lineHeight || 10;
  }
  return at;
}

function drawPartsPage(data) {
  const parts = data.parts;
  const columns = 4;
  const rows = Math.ceil(parts.length / columns);
  const cardW = 284;
  const cardH = 124;
  const gap = 10;
  const left = 16;
  const top = 112;
  const width = left * 2 + columns * cardW + (columns - 1) * gap;
  const height = top + rows * (cardH + gap) + 68;
  const raster = new Raster(width, height, COLORS.bg);
  raster.text(left, 22, "BOLT-ON PARTS VIEWER", COLORS.text, 2);
  raster.text(left, 48, "ALL 54 PARTS - ONE THUMBNAIL EACH ON A PLAIN RIFLE PROXY OUTLINE", COLORS.muted, 1);
  raster.text(left, 64, "COLOR BY SLOT - " + data.coverage.line.toUpperCase() + " - OFFLINE PREVIEW FROM THE MOD'S FIT DATA", COLORS.warn, 1);
  raster.text(left, 86, "PARTS: " + parts.length + "  SLOTS: " + data.slots.length + "  FAMILY: RIFLE PROXY  RENDERED WITH NODE PNG WRITER", COLORS.muted, 1);

  parts.forEach((part, index) => {
    const col = index % columns;
    const row = Math.floor(index / columns);
    const x = left + col * (cardW + gap);
    const y = top + row * (cardH + gap);
    raster.fill(x, y, cardW, cardH, COLORS.panel);
    raster.fill(x, y, cardW, 1, COLORS.line);
    raster.fill(x, y + cardH - 1, cardW, 1, COLORS.line);
    raster.fill(x, y, 1, cardH, COLORS.line);
    raster.fill(x + cardW - 1, y, 1, cardH, COLORS.line);
    drawScene(raster, { x: x + 6, y: y + 8, w: 128, h: 88 }, data, {
      family: "rifle",
      view: "side",
      thumb: true,
      background: [11, 16, 24, 255],
      parts: [{ part, fit: part.fits.rifle }],
    });
    const color = rgb(data.slotColors[part.slot] || "#a9b4c2");
    raster.fill(x + 140, y + 11, 8, 8, color);
    raster.text(x + 153, y + 11, part.slot, color, 1);
    raster.text(x + 140, y + 26, part.id, COLORS.text, 1);
    raster.text(x + 140, y + 39, part.recipes.length + (part.recipes.length === 1 ? " MODEL" : " MODELS"), COLORS.muted, 1);
    raster.text(x + 140, y + 52, part.recipes[0].model, COLORS.muted, 1);
    const fit = part.fits.rifle;
    raster.text(x + 140, y + 68, "SCALE X" + fit.uniformScale.toFixed(2), color, 1);
    raster.text(x + 140, y + 81, "FLUSH " + (fit.flushDistance * 1000).toFixed(2) + " MM", COLORS.muted, 1);
    raster.text(x + 140, y + 94, "OFFSET " + fit.localOrigin.map((v) => (v * 1000).toFixed(0)).join(",") + " MM", COLORS.muted, 1);
    raster.text(x + 10, y + cardH - 17, "PART DETAIL >>", COLORS.muted, 1);
  });
  raster.text(left, height - 45, "ACCURACY: " + data.coverage.real + " OF " + data.coverage.total + " USED MODEL BOXES ARE REAL; " + data.coverage.proxy + " ARE PROXIES. GUN BOXES ARE PROXIES.", COLORS.warn, 1);
  raster.text(left, height - 29, "FIT MATHS MATCHES SHAPE.RS; SCALE, OFFSET AND FLUSH ARE INDICATIVE, NOT IN-GAME MEASUREMENTS.", COLORS.muted, 1);
  return raster;
}

function drawDetailPage(data) {
  const part = data.parts.find((entry) => entry.id === "barrel.long") || data.parts[0];
  const family = "rifle";
  const fit = part.fits[family];
  const width = 1200;
  const height = 900;
  const raster = new Raster(width, height, COLORS.bg);
  raster.text(16, 18, "PART DETAIL: " + part.id, COLORS.text, 2);
  raster.text(16, 44, part.displayName.toUpperCase() + "  SLOT: " + part.slot.toUpperCase() + "  " + part.recipes.length + " MODELS  RIFLE PROXY GUN", COLORS.muted, 1);
  raster.text(16, 58, "THREE ORTHOGRAPHIC VIEWS AND ONE ASSEMBLED LOADOUT VIEW; EACH RECIPE MODEL IS DRAWN AS ITS OWN BOX.", COLORS.muted, 1);

  const views = ["side", "top", "front"];
  views.forEach((view, index) => {
    const x = 16 + index * 272;
    const y = 82;
    panel(raster, x, y, 260, 232, VIEWS[view].label, "X FORWARD / Y UP / Z WIDTH");
    drawScene(raster, { x: x + 8, y: y + 32, w: 244, h: 190 }, data, {
      family,
      view,
      background: [11, 16, 24, 255],
      parts: [{ part, fit, highlighted: true }],
    });
  });

  panel(raster, 16, 330, 804, 290, "ASSEMBLED LOADOUT ON RIFLE PROXY (THIS PART INCLUDED)", "THE WHOLE SELECTED LOADOUT WITH BARREL.LONG IN THE BARREL SLOT");
  const gun = data.guns.find((entry) => entry.id === data.defaultGun) || data.guns[0];
  const starter = data.starterBuilds.find((build) => build.id === data.defaultStarter) || data.starterBuilds[0];
  const loadout = Object.assign({}, starter.items || {});
  const entries = [];
  data.slots.forEach((slot) => {
    const id = slot === part.slot ? part.id : loadout[slot];
    const selected = data.parts.find((entry) => entry.id === id);
    if (!selected || !partFits(selected, gun)) return;
    entries.push({ part: selected, fit: selected.fits[gun.family] });
  });
  drawScene(raster, { x: 24, y: 364, w: 788, h: 244 }, data, {
    family: gun.family,
    view: "side",
    background: [11, 16, 24, 255],
    parts: entries,
  });

  panel(raster, 836, 82, 348, 538, "FIT READOUT", "FAMILY: RIFLE PROXY GUN BOX");
  let y = 114;
  const color = rgb(data.slotColors[part.slot]);
  raster.text(852, y, "SCALE", COLORS.muted, 1);
  raster.text(852, y + 16, "X" + fit.uniformScale.toFixed(4), COLORS.text, 2);
  raster.text(852, y + 42, "RAW X" + fit.rawScale.toFixed(4) + "  CLAMP " + fit.lowScale.toFixed(2) + "-" + fit.highScale.toFixed(2), COLORS.muted, 1);
  y += 70;
  raster.text(852, y, "OFFSET FROM ANCHOR", COLORS.muted, 1);
  raster.text(852, y + 16, fit.localOrigin.map((v) => (v * 1000).toFixed(1) + " MM").join(", "), COLORS.text, 1);
  raster.text(852, y + 30, "[" + fit.localOrigin.map((v) => v.toFixed(3)).join(", ") + "] M", COLORS.muted, 1);
  y += 58;
  raster.text(852, y, "FLUSH DISTANCE", COLORS.muted, 1);
  raster.text(852, y + 16, (fit.flushDistance * 1000).toFixed(3) + " MM", COLORS.text, 2);
  raster.text(852, y + 42, "MOUNTING FACE GAP ON " + (fit.flushAxis === 0 ? "X" : "Y") + " AXIS", COLORS.muted, 1);
  y += 72;
  raster.text(852, y, "MODEL BOXES", COLORS.muted, 1);
  y += 16;
  fit.models.forEach((model, index) => {
    const box = data.modelCatalog[model.name] || {};
    raster.fill(852, y + 2, 7, 7, color);
    raster.text(864, y, (index + 1) + ". " + model.name, COLORS.text, 1);
    raster.text(864, y + 13, (box.source || "proxy").toUpperCase() + " BOX  " + (box.group || "?"), COLORS.muted, 1);
    raster.text(864, y + 26, "KEY 0X" + model.key + "  SCALE X" + model.scale[0].toFixed(3), COLORS.muted, 1);
    y += 46;
  });
  raster.text(852, y + 4, "TINT IS PREVIEW-ONLY; GAME TINT IS A NO-OP HOOK.", COLORS.warn, 1);

  panel(raster, 16, 636, 804, 196, "RECIPE MODELS", "EVERY RECIPE MODEL IS ITS OWN BOX; OFFSET, ROTATION AND SCALE STAY VISIBLE");
  let my = 670;
  fit.models.forEach((model, index) => {
    const spec = part.recipes[index];
    raster.text(30, my, (index + 1) + ". " + model.name + "  KEY 0X" + model.key, COLORS.text, 1);
    raster.text(30, my + 14, "OFFSET [" + spec.offset.join(", ") + "] M  ROT [" + spec.rotation.map((v) => v.toFixed(4)).join(", ") + "]", COLORS.muted, 1);
    raster.text(30, my + 28, "RECIPE SCALE X" + spec.scale.toFixed(3) + "  FITTED SCALE X" + model.scale[0].toFixed(3) + "  ORIGIN " + model.localOrigin.map((v) => (v * 1000).toFixed(1)).join(",") + " MM", COLORS.muted, 1);
    my += 50;
  });

  raster.text(16, 858, "ACCURACY: " + data.coverage.line.toUpperCase() + ". GUN BOXES ARE PROXIES. FIT MATHS PORTS SHAPE.RS; THE NUMBERS ARE NOT IN-GAME MEASUREMENTS.", COLORS.warn, 1);
  raster.text(16, 874, "TINT IS DRAWN IN THE VIEWER FOR ORIENTATION; THE GAME HAS NO VERIFIED TINT CALL.", COLORS.muted, 1);
  return raster;
}

function partFits(part, gun) {
  return gun.slots.includes(part.slot) && !gun.deny.includes(part.id);
}

function drawGunPage(data) {
  const width = 1200;
  const height = 860;
  const raster = new Raster(width, height, COLORS.bg);
  const gun = data.guns.find((entry) => entry.id === data.defaultGun) || data.guns[0];
  const starter = data.starterBuilds.find((build) => build.id === data.defaultStarter) || data.starterBuilds[0];
  const loadout = Object.assign({}, starter.items || {});
  const entries = [];
  data.slots.forEach((slot) => {
    if (gun.slots.indexOf(slot) === -1) return;
    const id = loadout[slot];
    const part = data.parts.find((entry) => entry.id === id);
    if (!part || !partFits(part, gun)) return;
    entries.push({ part, fit: part.fits[gun.family] });
  });

  raster.text(16, 18, "FITTED GUN BESIDE STOCK SILHOUETTE", COLORS.text, 2);
  raster.text(16, 44, gun.name.toUpperCase() + "  CLASS: " + gun.classLabel.toUpperCase() + "  FIT FAMILY: " + data.families[gun.family].label.toUpperCase() + " PROXY", COLORS.muted, 1);
  raster.text(16, 58, "WHOLE LOADOUT ON THE LEFT; STOCK GUN WITH NO PARTS ON THE RIGHT. CLICK ANY PART FOR ITS THREE VIEWS AND READOUT.", COLORS.muted, 1);

  panel(raster, 16, 82, 572, 430, "FITTED LOADOUT", entries.length + " PARTS - WHOLE SELECTED LOADOUT");
  drawScene(raster, { x: 28, y: 112, w: 548, h: 378 }, data, {
    family: gun.family,
    view: "side",
    background: [11, 16, 24, 255],
    parts: entries,
  });
  panel(raster, 612, 82, 572, 430, "STOCK GUN SILHOUETTE", "NO PARTS - STOCK SHAPE KEPT");
  drawScene(raster, { x: 624, y: 112, w: 548, h: 378 }, data, {
    family: gun.family,
    view: "side",
    stock: true,
    background: [11, 16, 24, 255],
    parts: [],
  });

  panel(raster, 16, 530, 1168, 286, "FITTED SET AND FIT READOUT", "SCALE, OFFSET AND FLUSH BESIDE EACH FITTED PART");
  let x = 28;
  let y = 566;
  entries.forEach((entry, index) => {
    if (index > 0 && index % 3 === 0) {
      x = 28;
      y += 74;
    }
    const fit = entry.fit;
    const color = rgb(data.slotColors[entry.part.slot] || "#a9b4c2");
    raster.fill(x, y, 6, 54, color);
    raster.text(x + 14, y, entry.part.id, COLORS.text, 1);
    raster.text(x + 14, y + 14, "SLOT " + entry.part.slot + "  " + fit.models.length + " MODEL(S)  " + data.coverage.line.toUpperCase(), color, 1);
    raster.text(x + 14, y + 28, "SCALE X" + fit.uniformScale.toFixed(2) + "  OFFSET " + fit.localOrigin.map((v) => (v * 1000).toFixed(0)).join(",") + " MM", COLORS.muted, 1);
    raster.text(x + 14, y + 42, "FLUSH " + (fit.flushDistance * 1000).toFixed(2) + " MM", COLORS.muted, 1);
    x += 380;
  });
  raster.text(16, 830, "ACCURACY: ALL GAME MODEL BOXES AND ALL SIX GUN BOXES ARE PROXIES; FIT MATHS MATCHES SHAPE.RS BUT READOUTS ARE NOT IN-GAME MEASUREMENTS.", COLORS.warn, 1);
  return raster;
}

function writePage(raster, file) {
  const png = writePng(raster.width, raster.height, raster.data);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, png);
  return { file, bytes: png.length, width: raster.width, height: raster.height };
}

function buildPreviews(data, outDir) {
  fs.mkdirSync(outDir, { recursive: true });
  return [
    writePage(drawPartsPage(data), path.join(outDir, "parts-54.png")),
    writePage(drawDetailPage(data), path.join(outDir, "part-detail-barrel-long.png")),
    writePage(drawGunPage(data), path.join(outDir, "fitted-gun-rifle.png")),
  ];
}

module.exports = { buildPreviews, drawPartsPage, drawDetailPage, drawGunPage, Raster };
