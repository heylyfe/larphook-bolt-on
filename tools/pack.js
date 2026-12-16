#!/usr/bin/env node
/* Build the Bolt-On package and print its size and sha256.
 *
 *   node tools/pack.js                  writes dist/larp.bolt-on-<version>.larpmod
 *   node tools/pack.js <folder>         writes <folder>/larp.bolt-on-<version>.larpmod
 *   node tools/pack.js --root <dir> [folder]  packs the sources in <dir>
 *
 * The version comes from mod.toml. The zip holds main.lua, mod.toml,
 * config.toml, assets/models/, assets/sounds/ and the recorded sound clips
 * under assets/ at its root, which is the layout the loader installs. The
 * clips come from sound-clips/ and keep the same layout inside assets/:
 * root shot WAVs, reloads/*.wav and attachment_sounds/*.wav. The zip is
 * written with fixed timestamps and a sorted file list, so the same sources
 * give the same bytes on every machine.
 */

"use strict";

const crypto = require("crypto");
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");

const ROOT = path.resolve(__dirname, "..");
const FIXED_TIME = 0;
const FIXED_DATE = ((2026 - 1980) << 9) | (1 << 5) | 1;
const MAX_PACKAGE_BYTES = 79 * 1000 * 1000;

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let value = n;
    for (let bit = 0; bit < 8; bit += 1) {
      value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
    }
    table[n] = value >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let crc = 0xffffffff;
  for (let i = 0; i < buffer.length; i += 1) {
    crc = CRC_TABLE[(crc ^ buffer[i]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function walk(directory, prefix, files) {
  const entries = fs.readdirSync(directory, { withFileTypes: true });
  entries.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  for (const entry of entries) {
    const relative = prefix + "/" + entry.name;
    const full = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      // The old gun-model bank is an optional local override, not a package file.
      if (relative === "assets/models/guns") {
        continue;
      }
      // Generated WAVs are made at load time from the two base files.
      if (relative === "assets/sounds/generated") {
        continue;
      }
      walk(full, relative, files);
    } else if (entry.isFile() && !entry.name.toLowerCase().endsWith(".larpmod")) {
      files.push(relative);
    }
  }
}

function collectClipFolder(root, sub, prefix, files) {
  const folder = sub
    ? path.join(root, "sound-clips", ...sub.split("/"))
    : path.join(root, "sound-clips");
  if (!fs.existsSync(folder) || !fs.statSync(folder).isDirectory()) {
    throw new Error(
      "missing sound clip folder: " + (sub ? "sound-clips/" + sub : "sound-clips")
    );
  }
  const entries = fs
    .readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.toLowerCase().endsWith(".wav"))
    .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  for (const entry of entries) {
    files.push(prefix + "/" + entry.name);
  }
}

function collectFiles(root) {
  const files = ["main.lua", "mod.toml", "config.toml", "settings.ini"];
  for (const folder of ["assets/models", "assets/sounds"]) {
    const full = path.join(root, ...folder.split("/"));
    if (!fs.existsSync(full)) {
      throw new Error("missing folder: " + folder);
    }
    walk(full, folder, files);
  }
  collectClipFolder(root, "", "assets", files);
  collectClipFolder(root, "reloads", "assets/reloads", files);
  collectClipFolder(root, "attachment_sounds", "assets/attachment_sounds", files);
  files.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  return files;
}

/// Map a package path to its source file. Recorded clips keep the sound-clips
/// layout under assets/, so their bytes come from sound-clips/.
function sourcePath(root, relative) {
  const direct = path.join(root, ...relative.split("/"));
  if (fs.existsSync(direct)) {
    return direct;
  }
  if (relative.startsWith("assets/") && relative.toLowerCase().endsWith(".wav")) {
    const rest = relative.slice("assets/".length);
    if (!rest.startsWith("sounds/") && !rest.startsWith("models/")) {
      const clip = path.join(root, "sound-clips", ...rest.split("/"));
      if (fs.existsSync(clip)) {
        return clip;
      }
    }
  }
  return direct;
}

function readVersion(root) {
  const manifest = fs.readFileSync(path.join(root, "mod.toml"), "utf8");
  const match = manifest.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    throw new Error("no version in mod.toml");
  }
  return match[1];
}

function buildZip(root, files) {
  const chunks = [];
  const central = [];
  let offset = 0;

  for (const relative of files) {
    const name = Buffer.from(relative, "utf8");
    const data = fs.readFileSync(sourcePath(root, relative));
    const compressed = zlib.deflateRawSync(data, { level: 9 });
    const checksum = crc32(data);

    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0, 6);
    local.writeUInt16LE(8, 8);
    local.writeUInt16LE(FIXED_TIME, 10);
    local.writeUInt16LE(FIXED_DATE, 12);
    local.writeUInt32LE(checksum, 14);
    local.writeUInt32LE(compressed.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(name.length, 26);
    local.writeUInt16LE(0, 28);
    chunks.push(local, name, compressed);

    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry.writeUInt16LE((3 << 8) | 20, 4);
    entry.writeUInt16LE(20, 6);
    entry.writeUInt16LE(0, 8);
    entry.writeUInt16LE(8, 10);
    entry.writeUInt16LE(FIXED_TIME, 12);
    entry.writeUInt16LE(FIXED_DATE, 14);
    entry.writeUInt32LE(checksum, 16);
    entry.writeUInt32LE(compressed.length, 20);
    entry.writeUInt32LE(data.length, 24);
    entry.writeUInt16LE(name.length, 28);
    entry.writeUInt16LE(0, 30);
    entry.writeUInt16LE(0, 32);
    entry.writeUInt16LE(0, 34);
    entry.writeUInt16LE(0, 36);
    entry.writeUInt32LE(0x01a40000, 38);
    entry.writeUInt32LE(offset, 42);
    central.push(entry, name);

    offset += local.length + name.length + compressed.length;
  }

  const centralSize = central.reduce((sum, part) => sum + part.length, 0);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(centralSize, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);

  return Buffer.concat([...chunks, ...central, end]);
}

function pack(root, outFolder) {
  root = path.resolve(root || ROOT);
  const version = readVersion(root);
  const name = "larp.bolt-on-" + version + ".larpmod";
  const outDir = path.resolve(outFolder || path.join(root, "dist"));
  fs.mkdirSync(outDir, { recursive: true });
  const files = collectFiles(root);
  const archive = buildZip(root, files);
  const output = path.join(outDir, name);
  if (archive.length > MAX_PACKAGE_BYTES) {
    fs.rmSync(output, { force: true });
    throw new Error(
      "package is " +
        archive.length +
        " bytes, over the " +
        MAX_PACKAGE_BYTES +
        " byte (79 MB) limit"
    );
  }
  fs.writeFileSync(output, archive);
  const hash = crypto.createHash("sha256").update(archive).digest("hex");
  return { files: files.length, output, bytes: archive.length, sha256: hash };
}

if (require.main === module) {
  try {
    const args = process.argv.slice(2);
    let root = ROOT;
    if (args[0] === "--root") {
      if (!args[1]) {
        throw new Error("--root needs a folder");
      }
      root = path.resolve(args[1]);
      args.splice(0, 2);
    }
    const result = pack(root, args[0]);
    console.log(result.files + " files");
    console.log(result.output);
    console.log("  " + result.bytes + " bytes");
    console.log("  limit " + MAX_PACKAGE_BYTES + " bytes");
    console.log("  sha256 " + result.sha256);
  } catch (error) {
    console.error("pack.js: " + error.message);
    process.exit(1);
  }
}

module.exports = {
  pack,
  collectFiles,
  sourcePath,
  buildZip,
  readVersion,
  crc32,
  MAX_PACKAGE_BYTES
};
