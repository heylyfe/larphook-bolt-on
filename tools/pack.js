#!/usr/bin/env node
/* Build the Bolt-On release package and print its size and sha256.
 *
 *   node tools/pack.js [folder]
 *   node tools/pack.js --dll <path> [folder]
 *   node tools/pack.js --root <dir> [--dll <path>] [folder]
 *
 * The version comes from native/bolt-on-mod/Cargo.toml. The package is
 * dist/Bolt-On-v<version>-windows.zip with the plugin DLL, the mod data,
 * tools, docs and root docs:
 *
 *   bin/mods/BoltOn.dll
 *   mods/BoltOn/{config.toml,config-attachment-models.toml,bolt-on-keys.ini,settings.ini}
 *   mods/BoltOn/assets/models/          (top-level GLBs and index.json)
 *   mods/BoltOn/assets/sounds/base/     (shot.wav, reload.wav)
 *   mods/BoltOn/assets/*.wav            (54 recorded shot clips)
 *   mods/BoltOn/assets/reloads/*.wav
 *   mods/BoltOn/assets/attachment_sounds/*.wav
 *   mods/BoltOn/stream/
 *   tools/...
 *   docs/...
 *   bbc-mods/bbc-mods-universal-0.7.46.zip (unmodified official release)
 *   bbc-mods/LICENSE, bbc-mods/NOTE.md
 *   README.md, LICENSE, CHANGELOG.md, CREDITS.md, sound-clips/SOUND-AUDIT.md
 *
 * The DLL is looked for in dist/BoltOn.dll, dist-mod/BoltOn.dll,
 * native/bolt-on-mod/target/release/bolt_on_mod.dll and the GNU/MSVC target
 * release folders unless --dll says where it is. The zip is written with fixed
 * timestamps and a sorted entry list, so the same sources give the same bytes
 * on every machine.
 */

"use strict";

const crypto = require("crypto");
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");

const ROOT = path.resolve(__dirname, "..");
const FIXED_TIME = 0;
const FIXED_DATE = ((2026 - 1980) << 9) | (1 << 5) | 1;
const MAX_PACKAGE_BYTES = 160 * 1000 * 1000;
const BBC_MODS_VERSION = "0.7.46";
const BBC_MODS_ARCHIVE = "bbc-mods-universal-0.7.46.zip";
const BBC_MODS_SIZE = 35086559;
const BBC_MODS_SHA256 = "af398e7d2b2f3f896dd21905b2cd726e43c301fc416b56530e9797609bd23f10";
const FILE_EXTERNAL_ATTR = (0o100644 << 16) >>> 0;
const DIR_EXTERNAL_ATTR = ((0o40755 << 16) | 0x10) >>> 0;
const SKIP_NAMES = new Set(["__pycache__", ".ds_store", "thumbs.db"]);
const SKIP_SUFFIXES = [
  ".pyc",
  ".pyo",
  ".tmp",
  ".temp",
  ".bak",
  ".orig",
  ".swp",
  ".swo",
  ".blend1",
  ".blend2",
  ".larpmod"
];

function isSkippedName(name) {
  const lower = name.toLowerCase();
  if (SKIP_NAMES.has(lower)) {
    return true;
  }
  if (lower.startsWith("~$") || lower.startsWith(".~") || lower.endsWith("~")) {
    return true;
  }
  return SKIP_SUFFIXES.some((suffix) => lower.endsWith(suffix));
}

function isSkippedPath(name) {
  return name.split("/").some((segment) => isSkippedName(segment));
}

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

function sortedEntries(directory) {
  return fs
    .readdirSync(directory, { withFileTypes: true })
    .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
}

function readVersion(root) {
  const manifestPath = path.join(root, "native", "bolt-on-mod", "Cargo.toml");
  const lines = fs.readFileSync(manifestPath, "utf8").replace(/\r\n/g, "\n").split("\n");
  let inPackage = false;
  for (const line of lines) {
    if (/^\[/.test(line)) {
      inPackage = line.trim() === "[package]";
      continue;
    }
    if (!inPackage) {
      continue;
    }
    const match = line.match(/^version\s*=\s*"([^"]+)"/);
    if (match) {
      return match[1];
    }
  }
  throw new Error("no [package] version in native/bolt-on-mod/Cargo.toml");
}

function packageName(version) {
  return "Bolt-On-v" + version + "-windows.zip";
}

function isPeFile(file) {
  const header = fs.readFileSync(file).subarray(0, 2);
  return header.length === 2 && header[0] === 0x4d && header[1] === 0x5a;
}

function findDll(root, explicit) {
  const candidates = [];
  if (explicit) {
    let candidate = path.resolve(explicit);
    if (fs.existsSync(candidate) && fs.statSync(candidate).isDirectory()) {
      candidate = path.join(candidate, "BoltOn.dll");
    }
    candidates.push(candidate);
  } else {
    candidates.push(
      path.join(root, "dist", "BoltOn.dll"),
      path.join(root, "dist-mod", "BoltOn.dll"),
      path.join(root, "native", "bolt-on-mod", "target", "release", "bolt_on_mod.dll"),
      path.join(root, "native", "bolt-on-mod", "target", "release", "BoltOn.dll"),
      path.join(
        root,
        "native",
        "bolt-on-mod",
        "target",
        "x86_64-pc-windows-gnu",
        "release",
        "bolt_on_mod.dll"
      ),
      path.join(
        root,
        "native",
        "bolt-on-mod",
        "target",
        "x86_64-pc-windows-msvc",
        "release",
        "bolt_on_mod.dll"
      )
    );
  }
  for (const candidate of candidates) {
    if (!fs.existsSync(candidate) || !fs.statSync(candidate).isFile()) {
      continue;
    }
    if (fs.statSync(candidate).size === 0) {
      throw new Error("DLL is empty: " + candidate);
    }
    if (!isPeFile(candidate)) {
      throw new Error("DLL is not a Windows PE file: " + candidate);
    }
    return path.resolve(candidate);
  }
  if (explicit) {
    throw new Error("DLL not found: " + path.resolve(explicit));
  }
  throw new Error(
    "no Windows BoltOn.dll found; build it with tools/build-mod.ps1 " +
      "(or cargo build --release in native/bolt-on-mod) or pass --dll <path>"
  );
}

function addFile(entries, name, source) {
  if (!fs.existsSync(source) || !fs.statSync(source).isFile()) {
    throw new Error("missing package source file: " + source);
  }
  entries.push({ name, source: path.resolve(source) });
}

function addDirectory(entries, name) {
  entries.push({ name, source: null });
}

function walk(entries, root, sourceRelative, packagePrefix) {
  const directory = path.join(root, ...sourceRelative.split("/"));
  if (!fs.existsSync(directory) || !fs.statSync(directory).isDirectory()) {
    throw new Error("missing folder: " + sourceRelative);
  }
  for (const entry of sortedEntries(directory)) {
    if (isSkippedName(entry.name)) {
      continue;
    }
    const full = path.join(directory, entry.name);
    const packagePath = packagePrefix + "/" + entry.name;
    if (entry.isDirectory()) {
      walk(entries, root, sourceRelative + "/" + entry.name, packagePath);
    } else if (entry.isFile()) {
      addFile(entries, packagePath, full);
    }
  }
}

function collectTopFiles(entries, root, sourceRelative, packagePrefix, filter) {
  const directory = path.join(root, ...sourceRelative.split("/"));
  if (!fs.existsSync(directory) || !fs.statSync(directory).isDirectory()) {
    throw new Error("missing folder: " + sourceRelative);
  }
  for (const entry of sortedEntries(directory)) {
    if (!entry.isFile() || isSkippedName(entry.name)) {
      continue;
    }
    if (filter && !filter(entry.name)) {
      continue;
    }
    addFile(entries, packagePrefix + "/" + entry.name, path.join(directory, entry.name));
  }
}

function collectClipFolder(entries, root, sub, prefix) {
  const directory = sub
    ? path.join(root, "sound-clips", ...sub.split("/"))
    : path.join(root, "sound-clips");
  if (!fs.existsSync(directory) || !fs.statSync(directory).isDirectory()) {
    throw new Error(
      "missing sound clip folder: " + (sub ? "sound-clips/" + sub : "sound-clips")
    );
  }
  collectTopFiles(
    entries,
    root,
    sub ? "sound-clips/" + sub : "sound-clips",
    prefix,
    (name) => name.toLowerCase().endsWith(".wav")
  );
}

function checkBbcModsArchive(file) {
  const data = fs.readFileSync(file);
  if (data.length !== BBC_MODS_SIZE) {
    throw new Error(
      "bbc-mods zip size is " + data.length + " bytes, expected " + BBC_MODS_SIZE
    );
  }
  const hash = crypto.createHash("sha256").update(data).digest("hex");
  if (hash !== BBC_MODS_SHA256) {
    throw new Error("bbc-mods zip sha256 is " + hash + ", expected " + BBC_MODS_SHA256);
  }
}

function collectEntries(root, dllPath) {
  root = path.resolve(root);
  if (!dllPath) {
    throw new Error("a path to BoltOn.dll is needed");
  }
  const entries = [];
  addFile(entries, "bin/mods/BoltOn.dll", dllPath);

  for (const name of [
    "config.toml",
    "config-attachment-models.toml",
    "bolt-on-keys.ini",
    "settings.ini"
  ]) {
    addFile(entries, "mods/BoltOn/" + name, path.join(root, name));
  }

  collectTopFiles(entries, root, "assets/models", "mods/BoltOn/assets/models");
  collectTopFiles(
    entries,
    root,
    "assets/sounds/base",
    "mods/BoltOn/assets/sounds/base",
    (name) => name.toLowerCase().endsWith(".wav")
  );
  collectClipFolder(entries, root, "", "mods/BoltOn/assets");
  collectClipFolder(entries, root, "reloads", "mods/BoltOn/assets/reloads");
  collectClipFolder(
    entries,
    root,
    "attachment_sounds",
    "mods/BoltOn/assets/attachment_sounds"
  );

  addDirectory(entries, "mods/BoltOn/stream/");
  walk(entries, root, "tools", "tools");
  walk(entries, root, "docs", "docs");
  for (const name of [
    "bbc-mods/" + BBC_MODS_ARCHIVE,
    "bbc-mods/LICENSE",
    "bbc-mods/NOTE.md",
    "README.md",
    "LICENSE",
    "CHANGELOG.md",
    "CREDITS.md",
    "sound-clips/SOUND-AUDIT.md"
  ]) {
    addFile(entries, name, path.join(root, ...name.split("/")));
  }
  checkBbcModsArchive(path.join(root, "bbc-mods", BBC_MODS_ARCHIVE));

  entries.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  const seen = new Set();
  for (const entry of entries) {
    const key = entry.name.toLowerCase();
    if (seen.has(key)) {
      throw new Error("duplicate package path (Windows is case-insensitive): " + entry.name);
    }
    seen.add(key);
  }
  return entries;
}

function buildZip(entries) {
  const chunks = [];
  const central = [];
  let offset = 0;

  for (const entry of entries) {
    const isDirectory = entry.source === null;
    const name = Buffer.from(entry.name, "utf8");
    const data = isDirectory ? Buffer.alloc(0) : fs.readFileSync(entry.source);
    const compressed = zlib.deflateRawSync(data, { level: 9 });
    const checksum = crc32(data);
    const external = isDirectory ? DIR_EXTERNAL_ATTR : FILE_EXTERNAL_ATTR;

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

    const centralEntry = Buffer.alloc(46);
    centralEntry.writeUInt32LE(0x02014b50, 0);
    centralEntry.writeUInt16LE((3 << 8) | 20, 4);
    centralEntry.writeUInt16LE(20, 6);
    centralEntry.writeUInt16LE(0, 8);
    centralEntry.writeUInt16LE(8, 10);
    centralEntry.writeUInt16LE(FIXED_TIME, 12);
    centralEntry.writeUInt16LE(FIXED_DATE, 14);
    centralEntry.writeUInt32LE(checksum, 16);
    centralEntry.writeUInt32LE(compressed.length, 20);
    centralEntry.writeUInt32LE(data.length, 24);
    centralEntry.writeUInt16LE(name.length, 28);
    centralEntry.writeUInt16LE(0, 30);
    centralEntry.writeUInt16LE(0, 32);
    centralEntry.writeUInt16LE(0, 34);
    centralEntry.writeUInt16LE(0, 36);
    centralEntry.writeUInt32LE(external, 38);
    centralEntry.writeUInt32LE(offset, 42);
    central.push(centralEntry, name);

    offset += local.length + name.length + compressed.length;
  }

  const centralSize = central.reduce((sum, part) => sum + part.length, 0);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(centralSize, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);

  return Buffer.concat([...chunks, ...central, end]);
}

function pack(root, outFolder, explicitDll) {
  root = path.resolve(root || ROOT);
  const version = readVersion(root);
  const name = packageName(version);
  const dllPath = findDll(root, explicitDll);
  const entries = collectEntries(root, dllPath);
  const archive = buildZip(entries);
  const outDir = path.resolve(outFolder || path.join(root, "dist"));
  fs.mkdirSync(outDir, { recursive: true });
  const output = path.join(outDir, name);
  if (archive.length > MAX_PACKAGE_BYTES) {
    fs.rmSync(output, { force: true });
    throw new Error(
      "package is " +
        archive.length +
        " bytes, over the " +
        MAX_PACKAGE_BYTES +
        " byte (" +
        MAX_PACKAGE_BYTES / 1000000 +
        " MB) limit"
    );
  }
  fs.writeFileSync(output, archive);
  const hash = crypto.createHash("sha256").update(archive).digest("hex");
  return {
    entries: entries.length,
    files: entries.filter((entry) => entry.source !== null).length,
    folders: entries.filter((entry) => entry.source === null).length,
    output,
    bytes: archive.length,
    sha256: hash,
    version,
    dll: dllPath
  };
}

function parseArgs(argv, defaultPositionalLimit = 1) {
  let root = ROOT;
  let dll = null;
  const positional = [];
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--root" || arg === "--dll") {
      if (!argv[i + 1]) {
        throw new Error(arg + " needs a path");
      }
      if (arg === "--root") {
        root = path.resolve(argv[i + 1]);
      } else {
        dll = path.resolve(argv[i + 1]);
      }
      i += 1;
    } else if (arg.startsWith("--root=")) {
      root = path.resolve(arg.slice("--root=".length));
    } else if (arg.startsWith("--dll=")) {
      dll = path.resolve(arg.slice("--dll=".length));
    } else if (arg === "--help" || arg === "-h") {
      positional.push(arg);
    } else if (arg.startsWith("--")) {
      throw new Error("unknown option: " + arg);
    } else {
      positional.push(arg);
    }
  }
  if (positional.length > defaultPositionalLimit) {
    throw new Error("too many arguments: " + positional.join(" "));
  }
  return { root, dll, positional };
}

if (require.main === module) {
  try {
    const args = parseArgs(process.argv.slice(2));
    if (args.positional[0] === "--help" || args.positional[0] === "-h") {
      console.log("usage: node tools/pack.js [--root <dir>] [--dll <path>] [folder]");
      process.exit(0);
    }
    const result = pack(args.root, args.positional[0], args.dll);
    console.log(
      result.files + " files" + (result.folders ? " (+ " + result.folders + " folder entry)" : "")
    );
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
  ROOT,
  FIXED_TIME,
  FIXED_DATE,
  MAX_PACKAGE_BYTES,
  BBC_MODS_VERSION,
  BBC_MODS_ARCHIVE,
  BBC_MODS_SIZE,
  BBC_MODS_SHA256,
  checkBbcModsArchive,
  isSkippedName,
  isSkippedPath,
  FILE_EXTERNAL_ATTR,
  DIR_EXTERNAL_ATTR,
  packageName,
  readVersion,
  findDll,
  collectEntries,
  buildZip,
  pack,
  parseArgs,
  crc32
};
