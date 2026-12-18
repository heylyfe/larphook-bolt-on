#!/usr/bin/env node
/* Tests for pack.js and verify-pack.js: temporary/development files are left
 * out of the package, a missing required source or zip entry fails clearly,
 * and a zip with a temporary entry is rejected. */

"use strict";

const assert = require("assert");
const fs = require("fs");
const os = require("os");
const path = require("path");
const {
  BBC_MODS_ARCHIVE,
  collectEntries,
  buildZip,
  isSkippedName
} = require("./pack.js");
const { verify } = require("./verify-pack.js");

function write(root, relative, data) {
  const file = path.join(root, ...relative.split("/"));
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, data);
}

function makeRoot() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "bolt-on-pack-test-"));
  write(root, "native/bolt-on-mod/Cargo.toml", '[package]\nname = "bolt-on-mod"\nversion = "1.4.1"\n');
  for (const name of [
    "config.toml",
    "config-attachment-models.toml",
    "bolt-on-keys.ini",
    "settings.ini"
  ]) {
    write(root, name, "test\n");
  }
  write(root, "assets/models/index.json", "{}\n");
  write(root, "assets/models/model.glb", "glb\n");
  write(root, "assets/sounds/base/shot.wav", "shot\n");
  write(root, "assets/sounds/base/reload.wav", "reload\n");
  write(root, "sound-clips/Duke 556.wav", "shot clip\n");
  write(root, "sound-clips/reloads/Duke 556.wav", "reload clip\n");
  write(root, "sound-clips/attachment_sounds/Duke 556_suppressor.wav", "attachment clip\n");
  write(root, "tools/START-HERE.ps1", "# start\n");
  write(root, "tools/install-mod.ps1", "# install\n");
  write(root, "tools/doctor.ps1", "# doctor\n");
  write(root, "tools/uninstall-mod.ps1", "# uninstall\n");
  write(root, "tools/acceptance.ps1", "# acceptance\n");
  write(root, "tools/bolt-on-gui/bolt-on-3d.html", "<!doctype html>\n");
  write(root, "tools/bolt-on-gui/bolt-on-editor.html", "<!doctype html>\n");
  write(root, "tools/bolt-on-gui/guide.html", "<!doctype html>\n");
  write(root, "docs/GUIDE.md", "# guide\n");
  write(root, "README.md", "# readme\n");
  write(root, "LICENSE", "license\n");
  write(root, "CHANGELOG.md", "# changes\n");
  write(root, "CREDITS.md", "# credits\n");
  write(root, "sound-clips/SOUND-AUDIT.md", "# audit\n");
  write(root, "bbc-mods/LICENSE", "# bbc licence\n");
  write(root, "bbc-mods/NOTE.md", "# bbc note\n");
  const bbcZip = path.join(__dirname, "..", "bbc-mods", BBC_MODS_ARCHIVE);
  fs.mkdirSync(path.join(root, "bbc-mods"), { recursive: true });
  fs.copyFileSync(bbcZip, path.join(root, "bbc-mods", BBC_MODS_ARCHIVE));
  const dll = Buffer.concat([Buffer.from("MZ"), Buffer.from("bbc_mod_init")]);
  write(root, "dist/BoltOn.dll", dll);
  return root;
}

function cleanup(root) {
  fs.rmSync(root, { recursive: true, force: true });
}

function testSkipNames() {
  for (const name of [
    "__pycache__",
    ".DS_Store",
    "Thumbs.db",
    "x.pyc",
    "x.pyo",
    "x.tmp",
    "x.temp",
    "x.bak",
    "x.orig",
    "x.swp",
    "x.swo",
    "bolt-on.blend1",
    "bolt-on.blend2",
    "old.larpmod",
    "~$doc.docx",
    ".~lock",
    "backup~"
  ]) {
    assert.strictEqual(isSkippedName(name), true, name + " should be skipped");
  }
  for (const name of ["config.toml", "settings.ini", "Duke 556.wav", "index.json", "GUIDE.md"]) {
    assert.strictEqual(isSkippedName(name), false, name + " should be packed");
  }
}

function testPackSkipsTempFiles() {
  const root = makeRoot();
  try {
    for (const relative of [
      "assets/models/junk.tmp",
      "assets/models/.DS_Store",
      "assets/models/Thumbs.db",
      "assets/models/bolt-on.blend1",
      "assets/models/~$model.glb",
      "assets/models/old.bak",
      "assets/models/__pycache__/x.pyc",
      "tools/old.bak",
      "tools/.DS_Store",
      "tools/__pycache__/x.pyc",
      "tools/scratch.tmp",
      "sound-clips/junk.tmp",
      "docs/old.orig"
    ]) {
      write(root, relative, "temporary\n");
    }
    const entries = collectEntries(root, path.join(root, "dist", "BoltOn.dll"));
    const names = entries.map((entry) => entry.name);
    for (const name of names) {
      assert.strictEqual(
        name.split("/").some((part) => isSkippedName(part)),
        false,
        "temporary file was packed: " + name
      );
    }
    assert.ok(names.includes("mods/BoltOn/assets/models/model.glb"));
    assert.ok(names.includes("tools/START-HERE.ps1"));
    const zip = buildZip(entries);
    const zipPath = path.join(root, "dist", "test.zip");
    fs.writeFileSync(zipPath, zip);
    const result = verify(zipPath, root, path.join(root, "dist", "BoltOn.dll"));
    assert.strictEqual(result.files, entries.filter((entry) => entry.source !== null).length);
  } finally {
    cleanup(root);
  }
}

function testMissingSourceFailsClearly() {
  const root = makeRoot();
  try {
    fs.rmSync(path.join(root, "settings.ini"));
    assert.throws(
      () => collectEntries(root, path.join(root, "dist", "BoltOn.dll")),
      /missing package source file: .*settings\.ini/
    );
  } finally {
    cleanup(root);
  }
}

function testVerifyMissingRequiredEntryFailsClearly() {
  const root = makeRoot();
  try {
    const dll = path.join(root, "dist", "BoltOn.dll");
    const entries = collectEntries(root, dll).filter(
      (entry) => entry.name !== "mods/BoltOn/settings.ini"
    );
    const zipPath = path.join(root, "dist", "missing.zip");
    fs.writeFileSync(zipPath, buildZip(entries));
    assert.throws(
      () => verify(zipPath, root, dll),
      /missing required entry: mods\/BoltOn\/settings\.ini/
    );
  } finally {
    cleanup(root);
  }
}

function testVerifyRejectsTempEntry() {
  const root = makeRoot();
  try {
    const dll = path.join(root, "dist", "BoltOn.dll");
    const entries = collectEntries(root, dll);
    const temp = path.join(root, "tools", "scratch.tmp");
    write(root, "tools/scratch.tmp", "temporary\n");
    entries.push({ name: "tools/scratch.tmp", source: temp });
    entries.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
    const zipPath = path.join(root, "dist", "temp.zip");
    fs.writeFileSync(zipPath, buildZip(entries));
    assert.throws(
      () => verify(zipPath, root, dll),
      /temporary or development file must not be shipped: tools\/scratch\.tmp/
    );
  } finally {
    cleanup(root);
  }
}

function testMissingBbcZipFailsClearly() {
  const root = makeRoot();
  try {
    fs.rmSync(path.join(root, "bbc-mods", BBC_MODS_ARCHIVE));
    assert.throws(
      () => collectEntries(root, path.join(root, "dist", "BoltOn.dll")),
      /missing package source file: .*bbc-mods-universal-0\.7\.46\.zip/
    );
  } finally {
    cleanup(root);
  }
}

function testVerifyRejectsTamperedBbcZip() {
  const root = makeRoot();
  try {
    const dll = path.join(root, "dist", "BoltOn.dll");
    const entries = collectEntries(root, dll);
    const bbc = entries.find((entry) => entry.name === "bbc-mods/" + BBC_MODS_ARCHIVE);
    const tampered = path.join(root, "dist", "tampered-bbc.zip");
    const bytes = fs.readFileSync(bbc.source);
    bytes[bytes.length - 1] ^= 0xff;
    fs.writeFileSync(tampered, bytes);
    bbc.source = tampered;
    const zipPath = path.join(root, "dist", "tampered-package.zip");
    fs.writeFileSync(zipPath, buildZip(entries));
    assert.throws(
      () => verify(zipPath, root, dll),
      /bbc-mods zip is not the official/
    );
  } finally {
    cleanup(root);
  }
}

function testVerifyMissingDoctorFailsClearly() {
  const root = makeRoot();
  try {
    const dll = path.join(root, "dist", "BoltOn.dll");
    const entries = collectEntries(root, dll).filter(
      (entry) => entry.name !== "tools/doctor.ps1"
    );
    const zipPath = path.join(root, "dist", "missing-doctor.zip");
    fs.writeFileSync(zipPath, buildZip(entries));
    assert.throws(
      () => verify(zipPath, root, dll),
      /missing required entry: tools\/doctor\.ps1/
    );
  } finally {
    cleanup(root);
  }
}

testSkipNames();
testPackSkipsTempFiles();
testMissingSourceFailsClearly();
testVerifyMissingRequiredEntryFailsClearly();
testVerifyMissingDoctorFailsClearly();
testVerifyRejectsTempEntry();
testMissingBbcZipFailsClearly();
testVerifyRejectsTamperedBbcZip();
console.log("pack and verify-pack tests passed");
