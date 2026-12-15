#!/usr/bin/env node
/* Apply optional dispatch uploads in the Models workflow without Unix tools.
 *
 * It reads tools/upload.tar.gz.b64.* (joined base64 of a .tar.gz), unpacks it
 * at the repository root with a small tar reader, applies tools/upload.patch
 * with git, and runs tools/patch_gui.py with Python when those files exist.
 * Each uploaded helper is removed after it is applied.
 */

"use strict";

const fs = require("fs");
const path = require("path");
const zlib = require("zlib");
const { spawnSync } = require("child_process");

const ROOT = path.resolve(__dirname, "..");
const TOOLS = path.join(ROOT, "tools");

function run(command, args) {
  const result = spawnSync(command, args, { cwd: ROOT, stdio: "inherit" });
  if (result.error) {
    throw new Error(command + ": " + result.error.message);
  }
  if (result.status !== 0) {
    process.exit(result.status || 1);
  }
}

function safeRelative(name) {
  const clean = name.replace(/^\.\//, "");
  if (!clean || clean === ".") {
    return null;
  }
  if (clean.startsWith("/") || /^[a-zA-Z]:/.test(clean)) {
    throw new Error("archive entry is absolute: " + name);
  }
  if (clean.split("/").includes("..")) {
    throw new Error("archive entry escapes the repository: " + name);
  }
  if (clean.includes("\\")) {
    throw new Error("unexpected backslash in archive entry: " + name);
  }
  return clean;
}

function unpackTarGz(buffer) {
  const tar = zlib.gunzipSync(buffer);
  let offset = 0;
  let longName = null;
  let count = 0;
  while (offset + 512 <= tar.length) {
    const header = tar.subarray(offset, offset + 512);
    if (header.every((byte) => byte === 0)) {
      break;
    }
    const nameField = header.subarray(0, 100).toString("utf8").replace(/\0.*$/, "");
    const prefix = header.subarray(345, 500).toString("utf8").replace(/\0.*$/, "");
    const type = String.fromCharCode(header[156] || 48);
    const sizeText = header.subarray(124, 136).toString("ascii").replace(/\0.*$/, "").trim();
    const size = parseInt(sizeText || "0", 8);
    if (!Number.isFinite(size) || size < 0) {
      throw new Error("bad tar entry size for " + nameField);
    }
    offset += 512;
    if (offset + size > tar.length) {
      throw new Error("truncated tar entry: " + nameField);
    }
    const data = tar.subarray(offset, offset + size);
    offset += Math.ceil(size / 512) * 512;

    if (type === "L") {
      longName = data.toString("utf8").replace(/\0.*$/, "");
      continue;
    }
    if (type === "x" || type === "g") {
      continue;
    }
    let name = longName || (prefix ? prefix + "/" + nameField : nameField);
    longName = null;
    const relative = safeRelative(name);
    if (!relative) {
      continue;
    }
    const target = path.resolve(ROOT, relative);
    if (target !== ROOT && !target.startsWith(ROOT + path.sep)) {
      throw new Error("archive entry escapes the repository: " + name);
    }
    if (type === "5") {
      fs.mkdirSync(target, { recursive: true });
      continue;
    }
    if (type !== "0" && type !== "\0") {
      throw new Error("unsupported tar entry type " + type + " for " + name);
    }
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, data);
    count += 1;
  }
  return count;
}

function main() {
  const parts = fs
    .readdirSync(TOOLS)
    .filter((name) => name.startsWith("upload.tar.gz.b64."))
    .sort();
  if (parts.length) {
    const text = parts
      .map((name) => fs.readFileSync(path.join(TOOLS, name), "utf8"))
      .join("")
      .replace(/\s+/g, "");
    const files = unpackTarGz(Buffer.from(text, "base64"));
    for (const name of parts) {
      fs.rmSync(path.join(TOOLS, name), { force: true });
    }
    console.log("applied upload.tar.gz: " + files + " files");
  }

  const patch = path.join(TOOLS, "upload.patch");
  if (fs.existsSync(patch)) {
    run("git", ["apply", "-v", "--unidiff-zero", "tools/upload.patch"]);
    fs.rmSync(patch, { force: true });
    console.log("applied upload.patch");
  }

  const patchGui = path.join(TOOLS, "patch_gui.py");
  if (fs.existsSync(patchGui)) {
    const python =
      process.env.PYTHON || (process.platform === "win32" ? "python" : "python3");
    run(python, [path.join("tools", "patch_gui.py")]);
    fs.rmSync(patchGui, { force: true });
    console.log("ran patch_gui.py");
  }
}

try {
  main();
} catch (error) {
  console.error("apply-upload.js: " + error.message);
  process.exit(1);
}
