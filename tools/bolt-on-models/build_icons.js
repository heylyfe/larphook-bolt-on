/* Draw one small picture per part and pack them into one image sheet.
 *
 *   node tools/bolt-on-models/build_icons.js
 *
 * Reads every part model in assets/models/, draws it in a plain three-quarter
 * view with a fixed three-light rig, and writes:
 *
 *   assets/models/icons/parts.png   the sheet, one cell per part
 *   assets/models/icons/index.json  the rectangle of each part in the sheet
 *
 * Everything is made here, in code: the .glb reader comes from the viewer, the
 * rasteriser and the PNG writer are below. No outside tool is used, so the same
 * model files always give the same bytes.
 *
 * Usage:
 *   node build_icons.js                 write the sheet into the repo
 *   node build_icons.js --out DIR       write it into DIR instead, for a test
 *   node build_icons.js --cell 80       a different cell size, in pixels
 */

"use strict";

const fs = require("fs");
const path = require("path");
const zlib = require("zlib");

const viewer = require(path.resolve(__dirname, "..", "bolt-on-gui", "viewer.js"));

const ROOT = path.resolve(__dirname, "..", "..");
const INDEX_FILE = path.join(ROOT, "assets", "models", "index.json");
const MODEL_DIR = path.join(ROOT, "tools", "bolt-on-models", "preview");
const ICON_DIR = path.join(ROOT, "assets", "models", "icons");

const CELL = 96; // pixels per part in the sheet
const COLUMNS = 8;
const SUPERSAMPLE = 3; // rendered at 3x, then box-filtered down
const YAW = -0.52; // the same three-quarter angle the screen opens on
const PITCH = 0.26;
const FILL_FRACTION = 0.86; // the part takes this much of the cell

// The three lights of the screen, in the same directions.
const KEY = normalize([-0.45, 0.82, 0.58]);
const FILL = normalize([0.55, -0.05, 0.8]);
const RIM = normalize([0.5, 0.35, -0.8]);

function normalize(v) {
  const length = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / length, v[1] / length, v[2] / length];
}

function dot(a, b) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function cross(a, b) {
  return [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0]
  ];
}

/// The tone curve the screen uses, so an icon and the gun agree. The ambient
/// lift is a little higher than the screen, so a black part still reads small.
function shade(n, normal, base, position) {
  const facing = dot(normal, n) < 0 ? [-normal[0], -normal[1], -normal[2]] : normal;
  const key = Math.max(dot(facing, KEY), 0);
  const wrap = Math.max(dot(facing, normalize([KEY[0] + 0.3, KEY[1], KEY[2]])), 0) * 0.24;
  const fill = Math.max(dot(facing, FILL), 0) * 0.4;
  const hemi = 0.5 + 0.5 * facing[1];
  const ambient = 0.46 + 0.3 * hemi;
  const half = normalize([KEY[0] + n[0], KEY[1] + n[1], KEY[2] + n[2]]);
  const spec = Math.pow(Math.max(dot(facing, half), 0), 34) * 0.4;
  const rim = Math.pow(1 - Math.max(dot(facing, n), 0), 3) * Math.max(dot(facing, RIM), 0);

  const light = ambient + key * 0.88 + fill + wrap;
  const color = [0, 1, 2].map((axis) => {
    let value = base[axis] * light;
    value += [0.58, 0.7, 0.95][axis] * rim * 0.62;
    value += [0.96, 0.98, 1.0][axis] * spec;
    value = (value / (value + 0.72)) * 1.62;
    return Math.pow(Math.min(Math.max(value, 0), 1), 0.72);
  });
  return color;
}

/** Rasterise one mesh into a CELLxCELL RGBA tile, straight alpha, dark-free. */
function drawCell(mesh, cell, supersample) {
  const size = cell * supersample;
  const count = mesh.positions.length / 3;

  const centre = [
    (mesh.min[0] + mesh.max[0]) / 2,
    (mesh.min[1] + mesh.max[1]) / 2,
    (mesh.min[2] + mesh.max[2]) / 2
  ];
  const dir = [
    Math.sin(YAW) * Math.cos(PITCH),
    Math.sin(PITCH),
    Math.cos(YAW) * Math.cos(PITCH)
  ];
  const right = normalize(cross([0, 1, 0], dir));
  const up = cross(dir, right);

  // Fit the part to the cell by what it covers on screen, not by its longest
  // side, so a long part and a small part both fill their cell.
  let wide = 0;
  let tall = 0;
  for (let i = 0; i < count; i++) {
    const p = [
      mesh.positions[i * 3] - centre[0],
      mesh.positions[i * 3 + 1] - centre[1],
      mesh.positions[i * 3 + 2] - centre[2]
    ];
    wide = Math.max(wide, Math.abs(dot(p, right)) * 2);
    tall = Math.max(tall, Math.abs(dot(p, up)) * 2);
  }
  const span = Math.max(wide, tall, 0.01);
  const scale = ((FILL_FRACTION * size) / span);

  // Per vertex: screen place, depth and the normal already turned to the view.
  const screen = new Float64Array(count * 3);
  const normals = new Float64Array(count * 3);
  for (let i = 0; i < count; i++) {
    const p = [
      mesh.positions[i * 3] - centre[0],
      mesh.positions[i * 3 + 1] - centre[1],
      mesh.positions[i * 3 + 2] - centre[2]
    ];
    screen[i * 3] = size / 2 + dot(p, right) * scale;
    screen[i * 3 + 1] = size / 2 - dot(p, up) * scale;
    screen[i * 3 + 2] = dot(p, dir);

    const n = [
      mesh.normals[i * 3],
      mesh.normals[i * 3 + 1],
      mesh.normals[i * 3 + 2]
    ];
    const world = normalize([
      right[0] * n[0] + up[0] * n[1] + dir[0] * n[2],
      right[1] * n[0] + up[1] * n[1] + dir[1] * n[2],
      right[2] * n[0] + up[2] * n[1] + dir[2] * n[2]
    ]);
    normals[i * 3] = world[0];
    normals[i * 3 + 1] = world[1];
    normals[i * 3 + 2] = world[2];
  }

  const color = new Float32Array(size * size * 3);
  const depth = new Float32Array(size * size).fill(-Infinity);
  const eye = [-dir[0], -dir[1], -dir[2]];

  for (let t = 0; t < mesh.indices.length; t += 3) {
    const a = mesh.indices[t];
    const b = mesh.indices[t + 1];
    const c = mesh.indices[t + 2];
    const ax = screen[a * 3];
    const ay = screen[a * 3 + 1];
    const bx = screen[b * 3];
    const by = screen[b * 3 + 1];
    const cx = screen[c * 3];
    const cy = screen[c * 3 + 1];

    const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (Math.abs(area) < 1e-9) {
      continue;
    }

    const minX = Math.max(0, Math.floor(Math.min(ax, bx, cx)));
    const maxX = Math.min(size - 1, Math.ceil(Math.max(ax, bx, cx)));
    const minY = Math.max(0, Math.floor(Math.min(ay, by, cy)));
    const maxY = Math.min(size - 1, Math.ceil(Math.max(ay, by, cy)));
    if (maxX < minX || maxY < minY) {
      continue;
    }

    const az = screen[a * 3 + 2];
    const bz = screen[b * 3 + 2];
    const cz = screen[c * 3 + 2];

    for (let y = minY; y <= maxY; y++) {
      const py = y + 0.5;
      for (let x = minX; x <= maxX; x++) {
        const px = x + 0.5;
        const w0 = ((bx - px) * (cy - py) - (by - py) * (cx - px)) / area;
        const w1 = ((cx - px) * (ay - py) - (cy - py) * (ax - px)) / area;
        const w2 = 1 - w0 - w1;
        if (w0 < 0 || w1 < 0 || w2 < 0) {
          continue;
        }
        const z = w0 * az + w1 * bz + w2 * cz;
        const at = y * size + x;
        if (z <= depth[at]) {
          continue;
        }
        depth[at] = z;
        const nx = w0 * normals[a * 3] + w1 * normals[b * 3] + w2 * normals[c * 3];
        const ny = w0 * normals[a * 3 + 1] + w1 * normals[b * 3 + 1] + w2 * normals[c * 3 + 1];
        const nz = w0 * normals[a * 3 + 2] + w1 * normals[b * 3 + 2] + w2 * normals[c * 3 + 2];
        const normal = normalize([nx, ny, nz]);
        const base = [
          Math.max(w0 * mesh.colors[a * 3] + w1 * mesh.colors[b * 3] + w2 * mesh.colors[c * 3], 0.07),
          Math.max(
            w0 * mesh.colors[a * 3 + 1] + w1 * mesh.colors[b * 3 + 1] + w2 * mesh.colors[c * 3 + 1],
            0.07
          ),
          Math.max(
            w0 * mesh.colors[a * 3 + 2] + w1 * mesh.colors[b * 3 + 2] + w2 * mesh.colors[c * 3 + 2],
            0.07
          )
        ];
        const rgb = shade(eye, normal, base, z);
        color[at * 3] = rgb[0];
        color[at * 3 + 1] = rgb[1];
        color[at * 3 + 2] = rgb[2];
      }
    }
  }

  // Box filter down to the cell. Colour is weighted by coverage, so an edge
  // pixel keeps the part's colour and gets a soft alpha.
  const out = Buffer.alloc(cell * cell * 4);
  const per = supersample * supersample;
  for (let y = 0; y < cell; y++) {
    for (let x = 0; x < cell; x++) {
      let r = 0;
      let g = 0;
      let b = 0;
      let covered = 0;
      for (let sy = 0; sy < supersample; sy++) {
        for (let sx = 0; sx < supersample; sx++) {
          const at = (y * supersample + sy) * size + (x * supersample + sx);
          if (depth[at] === -Infinity) {
            continue;
          }
          covered += 1;
          r += color[at * 3];
          g += color[at * 3 + 1];
          b += color[at * 3 + 2];
        }
      }
      const to = (y * cell + x) * 4;
      if (!covered) {
        out[to] = 0;
        out[to + 1] = 0;
        out[to + 2] = 0;
        out[to + 3] = 0;
        continue;
      }
      out[to] = Math.round((r / covered) * 255);
      out[to + 1] = Math.round((g / covered) * 255);
      out[to + 2] = Math.round((b / covered) * 255);
      out[to + 3] = Math.round((covered / per) * 255);
    }
  }
  return out;
}

// ---- A small PNG writer: 8 bit RGBA, no filter, no metadata.

const CRC_TABLE = (() => {
  const table = new Int32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) {
      c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[n] = c;
  }
  return table;
})();

function crc32(buffer) {
  let c = -1;
  for (let i = 0; i < buffer.length; i++) {
    c = CRC_TABLE[(c ^ buffer[i]) & 0xff] ^ (c >>> 8);
  }
  return (c ^ -1) >>> 0;
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, crc]);
}

function writePng(width, height, rgba) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8; // bit depth
  header[9] = 6; // RGBA
  header[10] = 0; // deflate
  header[11] = 0; // adaptive filtering
  header[12] = 0; // no interlace

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0; // filter: none
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const body = zlib.deflateSync(raw, { level: 9, memLevel: 9, strategy: 0 });

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", body),
    chunk("IEND", Buffer.alloc(0))
  ]);
}

// ---- The sheet.

function build({ cell = CELL, outDir = ICON_DIR } = {}) {
  const index = JSON.parse(fs.readFileSync(INDEX_FILE, "utf8"));
  const parts = index.models.slice().sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));

  const columns = COLUMNS;
  const rows = Math.ceil(parts.length / columns);
  const width = columns * cell;
  const height = rows * cell;
  const sheet = Buffer.alloc(width * height * 4);

  const icons = [];
  parts.forEach((entry, at) => {
    const bytes = fs.readFileSync(path.join(MODEL_DIR, entry.file));
    const mesh = viewer.parseGlb(bytes);
    const tile = drawCell(mesh, cell, SUPERSAMPLE);
    const x = (at % columns) * cell;
    const y = Math.floor(at / columns) * cell;
    for (let row = 0; row < cell; row++) {
      tile.copy(sheet, ((y + row) * width + x) * 4, row * cell * 4, (row + 1) * cell * 4);
    }
    icons.push({ id: entry.id, x, y, w: cell, h: cell });
  });

  fs.mkdirSync(outDir, { recursive: true });
  const png = writePng(width, height, sheet);
  fs.writeFileSync(path.join(outDir, "parts.png"), png);

  const data = {
    schema_version: 1,
    sheet: "parts.png",
    cell,
    columns,
    rows,
    width,
    height,
    icons
  };
  fs.writeFileSync(path.join(outDir, "index.json"), JSON.stringify(data, null, 2) + "\n");

  return { png, data, parts: parts.length };
}

function main(argv) {
  let outDir = ICON_DIR;
  let cell = CELL;
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === "--out" && argv[i + 1]) {
      outDir = path.resolve(argv[i + 1]);
      i += 1;
    } else if (argv[i] === "--cell" && argv[i + 1]) {
      cell = Number(argv[i + 1]);
      i += 1;
    }
  }
  const { png, data, parts } = build({ cell, outDir });
  console.log(
    `wrote ${path.relative(process.cwd(), path.join(outDir, "parts.png"))} ` +
      `(${png.length} bytes, ${data.width}x${data.height}, ${parts} parts, ${data.columns}x${data.rows} cells)`
  );
}

if (require.main === module) {
  main(process.argv.slice(2));
}

module.exports = { build, writePng, drawCell, CELL, COLUMNS };
