#!/usr/bin/env node
/* Check a Bolt-On release package against the sources in the repository.
 *
 *   node tools/verify-pack.js [--root <dir>] [--dll <path>] [path/to/file.zip]
 *
 * With no path it reads dist/Bolt-On-v<version>-windows.zip. It checks the
 * zip structure, the release layout, safe Windows file names, fixed
 * timestamps, the stream folder entry, the Windows DLL, the absence of legacy
 * files, and that every entry has exactly the bytes of the matching source.
 */

"use strict";

const crypto = require("crypto");
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");
const {
  ROOT,
  FIXED_TIME,
  FIXED_DATE,
  MAX_PACKAGE_BYTES,
  BBC_MODS_ARCHIVE,
  BBC_MODS_SIZE,
  BBC_MODS_SHA256,
  isSkippedPath,
  FILE_EXTERNAL_ATTR,
  DIR_EXTERNAL_ATTR,
  packageName,
  readVersion,
  findDll,
  collectEntries,
  parseArgs,
  crc32
} = require("./pack.js");

function fail(message) {
  throw new Error(message);
}

function safeName(name, isDirectory) {
  if (!name) {
    return "empty entry name";
  }
  let check = name;
  if (isDirectory) {
    if (!name.endsWith("/")) {
      return "folder entry has no trailing slash: " + name;
    }
    check = name.slice(0, -1);
    if (!check || check.endsWith("/")) {
      return "unsafe folder entry name: " + name;
    }
  } else if (name.endsWith("/")) {
    return "file entry ends with a slash: " + name;
  }
  if (check.includes("\\")) {
    return "backslash in entry name: " + name;
  }
  if (check.startsWith("/") || /^[a-zA-Z]:/.test(check)) {
    return "absolute entry name: " + name;
  }
  for (const segment of check.split("/")) {
    if (!segment || segment === "." || segment === "..") {
      return "unsafe path segment in " + name;
    }
    if (/[<>:"|?*\x00-\x1f]/.test(segment)) {
      return "unsafe Windows character in " + name;
    }
    if (/[ .]$/.test(segment)) {
      return "name segment ends with a dot or space: " + name;
    }
    if (/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\..*)?$/i.test(segment)) {
      return "reserved Windows device name in " + name;
    }
  }
  return null;
}

function parseZip(archive) {
  let end = -1;
  for (let at = archive.length - 22; at >= Math.max(0, archive.length - 65557); at -= 1) {
    if (archive.readUInt32LE(at) === 0x06054b50) {
      end = at;
      break;
    }
  }
  if (end === -1) {
    fail("not a zip file: no end of central directory");
  }
  const disk = archive.readUInt16LE(end + 4);
  const startDisk = archive.readUInt16LE(end + 6);
  const onDisk = archive.readUInt16LE(end + 8);
  const count = archive.readUInt16LE(end + 10);
  const size = archive.readUInt32LE(end + 12);
  const offset = archive.readUInt32LE(end + 16);
  const comment = archive.readUInt16LE(end + 20);
  if (disk !== 0 || startDisk !== 0 || onDisk !== count) {
    fail("multi-disk zip is not supported");
  }
  if (end + 22 + comment !== archive.length) {
    fail("trailing bytes after the zip end record");
  }
  if (offset + size !== end) {
    fail("central directory does not end at the zip end record");
  }

  const entries = [];
  let at = offset;
  for (let i = 0; i < count; i += 1) {
    if (at + 46 > archive.length || archive.readUInt32LE(at) !== 0x02014b50) {
      fail("bad central directory entry " + i);
    }
    const madeBy = archive.readUInt16LE(at + 4);
    const flags = archive.readUInt16LE(at + 8);
    const method = archive.readUInt16LE(at + 10);
    const time = archive.readUInt16LE(at + 12);
    const date = archive.readUInt16LE(at + 14);
    const checksum = archive.readUInt32LE(at + 16);
    const compressedSize = archive.readUInt32LE(at + 20);
    const uncompressedSize = archive.readUInt32LE(at + 24);
    const nameLength = archive.readUInt16LE(at + 28);
    const extraLength = archive.readUInt16LE(at + 30);
    const commentLength = archive.readUInt16LE(at + 32);
    const startDiskEntry = archive.readUInt16LE(at + 34);
    const external = archive.readUInt32LE(at + 38);
    const localOffset = archive.readUInt32LE(at + 42);
    const nameBytes = archive.subarray(at + 46, at + 46 + nameLength);
    const name = nameBytes.toString("utf8");
    const isDirectory = name.endsWith("/");
    const entryEnd = at + 46 + nameLength + extraLength + commentLength;
    if (entryEnd > archive.length) {
      fail("central directory entry runs past the file: " + name);
    }
    if (startDiskEntry !== 0) {
      fail("entry starts on another disk: " + name);
    }
    if (flags !== 0) {
      fail("unexpected zip flags on " + name);
    }
    if (method !== 8) {
      fail("entry is not deflated: " + name);
    }
    if (time !== FIXED_TIME || date !== FIXED_DATE) {
      fail("entry timestamp is not 2026-01-01 00:00:00: " + name);
    }
    const expectedExternal = isDirectory ? DIR_EXTERNAL_ATTR : FILE_EXTERNAL_ATTR;
    if (madeBy !== ((3 << 8) | 20) || external !== expectedExternal) {
      fail("unexpected archive attributes on " + name);
    }
    if (localOffset + 30 > archive.length || archive.readUInt32LE(localOffset) !== 0x04034b50) {
      fail("bad local header for " + name);
    }
    const localNameLength = archive.readUInt16LE(localOffset + 26);
    const localExtraLength = archive.readUInt16LE(localOffset + 28);
    const localName = archive
      .subarray(localOffset + 30, localOffset + 30 + localNameLength)
      .toString("utf8");
    if (localName !== name) {
      fail("local header name differs from central name: " + name);
    }
    const dataStart = localOffset + 30 + localNameLength + localExtraLength;
    const dataEnd = dataStart + compressedSize;
    if (dataEnd > offset) {
      fail("entry data runs past the central directory: " + name);
    }
    const compressed = archive.subarray(dataStart, dataEnd);
    let data;
    try {
      data = zlib.inflateRawSync(compressed);
    } catch (error) {
      fail("cannot inflate " + name + ": " + error.message);
    }
    if (data.length !== uncompressedSize) {
      fail("uncompressed size differs for " + name);
    }
    if (crc32(data) !== checksum) {
      fail("CRC differs for " + name);
    }
    entries.push({ name, data, compressedSize, isDirectory });
    at = entryEnd;
  }
  if (at !== end) {
    fail("central directory size does not match its entries");
  }
  return entries;
}

function verify(file, root, explicitDll) {
  root = path.resolve(root || ROOT);
  const version = readVersion(root);
  const archive = fs.readFileSync(file);
  const entries = parseZip(archive);
  const errors = [];
  if (archive.length > MAX_PACKAGE_BYTES) {
    errors.push(
      "package is over the " +
        MAX_PACKAGE_BYTES +
        " byte (" +
        MAX_PACKAGE_BYTES / 1000000 +
        " MB) limit: " +
        archive.length +
        " bytes"
    );
  }

  const dllPath = findDll(root, explicitDll);
  const expectedEntries = collectEntries(root, dllPath);
  const expected = new Map(
    expectedEntries.map((entry) => [
      entry.name,
      entry.source === null ? null : fs.readFileSync(entry.source)
    ])
  );

  if (entries.length > 4096) {
    errors.push("too many entries: " + entries.length);
  }
  let total = 0;
  const seen = new Map();
  const names = [];
  for (const entry of entries) {
    names.push(entry.name);
    total += entry.data.length;
    if (entry.data.length > 64 * 1024 * 1024) {
      errors.push("entry is over 64 MiB: " + entry.name);
    }
    const unsafe = safeName(entry.name, entry.isDirectory);
    if (unsafe) {
      errors.push(unsafe);
    }
    if (isSkippedPath(entry.name)) {
      errors.push("temporary or development file must not be shipped: " + entry.name);
    }
    const lower = entry.name.toLowerCase();
    if (seen.has(lower)) {
      errors.push("duplicate name (Windows is case-insensitive): " + entry.name);
    }
    seen.set(lower, entry.name);

    if (entry.isDirectory) {
      if (entry.name !== "mods/BoltOn/stream/") {
        errors.push("unexpected folder entry: " + entry.name);
      }
      if (entry.data.length !== 0) {
        errors.push("folder entry holds data: " + entry.name);
      }
    }
    if (!expected.has(entry.name)) {
      errors.push("unexpected entry: " + entry.name);
      continue;
    }
    const source = expected.get(entry.name);
    if (source === null) {
      if (!entry.isDirectory) {
        errors.push("source folder is not stored as a folder entry: " + entry.name);
      }
    } else if (!entry.data.equals(source)) {
      errors.push("contents differ from the source: " + entry.name);
    }
  }
  if (total > 256 * 1024 * 1024) {
    errors.push("package is over 256 MiB: " + total + " bytes");
  }
  for (const expectedEntry of expectedEntries) {
    if (!seen.has(expectedEntry.name.toLowerCase())) {
      errors.push("missing entry: " + expectedEntry.name);
    }
  }
  const sorted = names.slice().sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
  if (names.join("\n") !== sorted.join("\n")) {
    errors.push("entries are not in sorted order");
  }

  for (const required of [
    "bin/mods/BoltOn.dll",
    "mods/BoltOn/config.toml",
    "mods/BoltOn/config-attachment-models.toml",
    "mods/BoltOn/bolt-on-keys.ini",
    "mods/BoltOn/settings.ini",
    "mods/BoltOn/stream/",
    "mods/BoltOn/assets/models/index.json",
    "mods/BoltOn/assets/sounds/base/shot.wav",
    "mods/BoltOn/assets/sounds/base/reload.wav",
    "mods/BoltOn/assets/Duke 556.wav",
    "bbc-mods/" + BBC_MODS_ARCHIVE,
    "bbc-mods/LICENSE",
    "bbc-mods/NOTE.md",
    "tools/START-HERE.ps1",
    "tools/install-mod.ps1",
    "tools/doctor.ps1",
    "tools/uninstall-mod.ps1",
    "tools/acceptance.ps1",
    "tools/bolt-on-gui/bolt-on-3d.html",
    "tools/bolt-on-gui/bolt-on-editor.html",
    "tools/bolt-on-gui/guide.html",
    "docs/GUIDE.md",
    "README.md",
    "sound-clips/SOUND-AUDIT.md",
    "CREDITS.md"
  ]) {
    if (!seen.has(required.toLowerCase())) {
      errors.push("missing required entry: " + required);
    }
  }
  if (!entries.some((entry) => entry.name.startsWith("mods/BoltOn/assets/models/"))) {
    errors.push("no model files in the package");
  }
  if (!entries.some((entry) => entry.name.startsWith("mods/BoltOn/assets/sounds/base/"))) {
    errors.push("no base sound files in the package");
  }
  if (!entries.some((entry) => /^mods\/BoltOn\/assets\/[^/]+\.wav$/i.test(entry.name))) {
    errors.push("no recorded shot clips in the package");
  }
  if (!entries.some((entry) => entry.name.startsWith("mods/BoltOn/assets/reloads/"))) {
    errors.push("no recorded reload clips in the package");
  }
  if (!entries.some((entry) => entry.name.startsWith("mods/BoltOn/assets/attachment_sounds/"))) {
    errors.push("no recorded attachment variants in the package");
  }
  const bbc = entries.find((entry) => entry.name === "bbc-mods/" + BBC_MODS_ARCHIVE);
  if (bbc) {
    const hash = crypto.createHash("sha256").update(bbc.data).digest("hex");
    if (bbc.data.length !== BBC_MODS_SIZE || hash !== BBC_MODS_SHA256) {
      errors.push(
        "bbc-mods zip is not the official release: size " +
          bbc.data.length +
          ", sha256 " +
          hash
      );
    }
  }
  const dll = entries.find((entry) => entry.name === "bin/mods/BoltOn.dll");
  if (dll) {
    if (dll.data.length === 0 || dll.data[0] !== 0x4d || dll.data[1] !== 0x5a) {
      errors.push("bin/mods/BoltOn.dll is not a Windows PE file");
    }
    if (!dll.data.includes(Buffer.from("bbc_mod_init"))) {
      errors.push("bin/mods/BoltOn.dll has no bbc_mod_init export name");
    }
    if (dll.data.includes(Buffer.from("larphook_mod_entry"))) {
      errors.push("bin/mods/BoltOn.dll still contains the legacy larphook_mod_entry name");
    }
  }

  const legacy = [
    (name) => name === "main.lua" || name.endsWith("/main.lua"),
    (name) => name === "mod.toml" || name.endsWith("/mod.toml"),
    (name) => name.toLowerCase().endsWith(".larpmod"),
    (name) =>
      [
        "tools/install.ps1",
        "tools/pack.ps1",
        "tools/pack.sh",
        "tools/make_sounds.py"
      ].includes(name),
    (name) => name.startsWith("mods/BoltOn/assets/models/guns/"),
    (name) => name.startsWith("mods/BoltOn/assets/sounds/generated/"),
    (name) => /^mods\/BoltOn\/assets\/sounds\/shot\.[^/]+\.wav$/i.test(name),
    (name) => name === "mods/BoltOn/assets/sounds/index.json"
  ];
  for (const entry of entries) {
    if (legacy.some((check) => check(entry.name))) {
      errors.push("legacy or optional file must not be shipped: " + entry.name);
    }
  }
  if (errors.length) {
    fail(errors.join("\n"));
  }
  return {
    files: entries.filter((entry) => !entry.isDirectory).length,
    entries: entries.length,
    folders: entries.filter((entry) => entry.isDirectory).length,
    bytes: archive.length,
    unpacked: total,
    sha256: crypto.createHash("sha256").update(archive).digest("hex"),
    version
  };
}

if (require.main === module) {
  try {
    const args = parseArgs(process.argv.slice(2));
    if (args.positional[0] === "--help" || args.positional[0] === "-h") {
      console.log(
        "usage: node tools/verify-pack.js [--root <dir>] [--dll <path>] [path/to/file.zip]"
      );
      process.exit(0);
    }
    const version = readVersion(args.root);
    let target = args.positional[0]
      ? path.resolve(args.positional[0])
      : path.join(args.root, "dist", packageName(version));
    if (fs.existsSync(target) && fs.statSync(target).isDirectory()) {
      target = path.join(target, packageName(version));
    }
    const result = verify(target, args.root, args.dll);
    console.log(
      "package ok: " +
        result.files +
        " files (+ " +
        result.folders +
        " folder entry), " +
        result.entries +
        " entries, " +
        result.bytes +
        " bytes, sha256 " +
        result.sha256
    );
  } catch (error) {
    console.error("verify-pack.js: " + error.message);
    process.exit(1);
  }
}

module.exports = { verify, parseZip, safeName };
