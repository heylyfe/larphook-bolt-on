#!/usr/bin/env node
/* Check a .larpmod package against the sources in the repository.
 *
 *   node tools/verify-pack.js [path/to/file.larpmod]
 *
 * With no path it reads dist/larp.bolt-on-<version>.larpmod. It checks the
 * zip structure, the root layout, safe Windows file names, fixed timestamps,
 * and that every entry has exactly the bytes of the matching source file.
 */

"use strict";

const crypto = require("crypto");
const fs = require("fs");
const path = require("path");
const zlib = require("zlib");
const { collectFiles, sourcePath, readVersion, crc32, MAX_PACKAGE_BYTES } = require("./pack.js");

const ROOT = path.resolve(__dirname, "..");

const DOS_DATE = ((2026 - 1980) << 9) | (1 << 5) | 1;
const DOS_TIME = 0;

function fail(message) {
  throw new Error(message);
}

function safeName(name) {
  if (!name || name.endsWith("/")) {
    return name.endsWith("/") ? "unexpected folder entry: " + name : "empty entry name";
  }
  if (name.includes("\\")) {
    return "backslash in entry name: " + name;
  }
  if (name.startsWith("/") || /^[a-zA-Z]:/.test(name)) {
    return "absolute entry name: " + name;
  }
  const segments = name.split("/");
  for (const segment of segments) {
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
    if (time !== DOS_TIME || date !== DOS_DATE) {
      fail("entry timestamp is not 2026-01-01 00:00:00: " + name);
    }
    if (madeBy !== ((3 << 8) | 20) || external !== 0x01a40000) {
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
    entries.push({ name, data, compressedSize });
    at = entryEnd;
  }
  if (at !== end) {
    fail("central directory size does not match its entries");
  }
  return entries;
}

function verify(file, root) {
  root = path.resolve(root || ROOT);
  const archive = fs.readFileSync(file);
  const entries = parseZip(archive);
  const errors = [];
  if (archive.length > MAX_PACKAGE_BYTES) {
    errors.push(
      "package is over the " + MAX_PACKAGE_BYTES + " byte (79 MB) limit: " + archive.length + " bytes"
    );
  }

  const expectedFiles = collectFiles(root);
  const expected = new Map(
    expectedFiles.map((relative) => [
      relative,
      fs.readFileSync(sourcePath(root, relative))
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
    const unsafe = safeName(entry.name);
    if (unsafe) {
      errors.push(unsafe);
    }
    const lower = entry.name.toLowerCase();
    if (seen.has(lower)) {
      errors.push("duplicate name (Windows is case-insensitive): " + entry.name);
    }
    seen.set(lower, entry.name);
    if (entry.name.startsWith("assets/models/guns/")) {
      errors.push("gun-model bank must not be shipped: " + entry.name);
    }
    if (entry.name.startsWith("assets/sounds/generated/")) {
      errors.push("generated WAVs must not be shipped: " + entry.name);
    }
    if (!expected.has(entry.name)) {
      errors.push("unexpected entry: " + entry.name);
      continue;
    }
    if (!entry.data.equals(expected.get(entry.name))) {
      errors.push("contents differ from the source: " + entry.name);
    }
  }
  if (total > 256 * 1024 * 1024) {
    errors.push("package is over 256 MiB: " + total + " bytes");
  }
  for (const relative of expectedFiles) {
    if (!seen.has(relative.toLowerCase())) {
      errors.push("missing entry: " + relative);
    }
  }
  if (names.join("\n") !== [...names].sort().join("\n")) {
    errors.push("entries are not in sorted order");
  }
  for (const required of ["main.lua", "mod.toml", "config.toml", "settings.ini"]) {
    if (!seen.has(required)) {
      errors.push("missing root file: " + required);
    }
  }
  if (!entries.some((entry) => entry.name.startsWith("assets/models/"))) {
    errors.push("no model files in the package");
  }
  if (!entries.some((entry) => entry.name.startsWith("assets/sounds/"))) {
    errors.push("no sound files in the package");
  }
  if (!entries.some((entry) => /^assets\/[^/]+\.wav$/i.test(entry.name))) {
    errors.push("no recorded shot clips in the package");
  }
  if (!entries.some((entry) => entry.name.startsWith("assets/reloads/"))) {
    errors.push("no recorded reload clips in the package");
  }
  if (!entries.some((entry) => entry.name.startsWith("assets/attachment_sounds/"))) {
    errors.push("no recorded attachment variants in the package");
  }
  if (entries.some((entry) => entry.name.endsWith(".larpmod"))) {
    errors.push("package contains another .larpmod file");
  }
  const manifestEntry = entries.find((entry) => entry.name === "mod.toml");
  if (manifestEntry) {
    const manifest = manifestEntry.data.toString("utf8");
    const id = manifest.match(/^id\s*=\s*"([^"]+)"/m);
    const version = manifest.match(/^version\s*=\s*"([^"]+)"/m);
    if (!id || id[1] !== "larp.bolt-on") {
      errors.push("mod.toml has the wrong id");
    }
    if (!version || version[1] !== readVersion(root)) {
      errors.push("mod.toml version does not match the source mod.toml");
    }
  }
  if (errors.length) {
    fail(errors.join("\n"));
  }
  return {
    files: entries.length,
    bytes: archive.length,
    unpacked: total,
    sha256: crypto.createHash("sha256").update(archive).digest("hex"),
    version: readVersion(root)
  };
}

if (require.main === module) {
  try {
    const root = ROOT;
    const version = readVersion(root);
    let target = process.argv[2]
      ? path.resolve(process.argv[2])
      : path.join(root, "dist", "larp.bolt-on-" + version + ".larpmod");
    if (fs.existsSync(target) && fs.statSync(target).isDirectory()) {
      target = path.join(target, "larp.bolt-on-" + version + ".larpmod");
    }
    const file = target;
    const result = verify(file, root);
    console.log(
      "package ok: " +
        result.files +
        " files, " +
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
