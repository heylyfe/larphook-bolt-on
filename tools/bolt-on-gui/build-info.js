/* The version and the build date, for the small stamp on every page.
 *
 * The version comes from native/bolt-on-mod/Cargo.toml, so a page can never
 * claim a version the plugin crate does not have. The date comes from
 * build-date.txt, one ISO day, which the build step writes. Both are plain
 * text, so every page carries the same line and a screenshot shows which build
 * it came from.
 *
 * build.js, build-3d.js and build-guide.js call inject().
 */

"use strict";

const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "..", "..");
const TOML = path.join(ROOT, "native", "bolt-on-mod", "Cargo.toml");
const DATE_FILE = path.join(__dirname, "build-date.txt");
const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

const START = "<!-- STAMP:START -->";
const END = "<!-- STAMP:END -->";

/// The version in the `[package]` table of native/bolt-on-mod/Cargo.toml.
function version(toml = TOML) {
  const lines = fs.readFileSync(toml, "utf8").replace(/\r\n/g, "\n").split("\n");
  let inPackage = false;
  for (const line of lines) {
    if (/^\[/.test(line)) {
      inPackage = line.trim() === "[package]";
      continue;
    }
    if (!inPackage) {
      continue;
    }
    const match = line.match(/^\s*version\s*=\s*"([^"]+)"/);
    if (match) {
      return match[1];
    }
  }
  throw new Error("native/bolt-on-mod/Cargo.toml has no [package] version");
}

/// The build day, as YYYY-MM-DD.
function date(file = DATE_FILE) {
  const text = fs.readFileSync(file, "utf8").trim();
  if (!DATE_RE.test(text)) {
    throw new Error("build-date.txt must hold one YYYY-MM-DD line, not " + JSON.stringify(text));
  }
  return text;
}

/// "Bolt-On 1.3.0 · built 2026-12-16".
function text(file = DATE_FILE, toml = TOML) {
  return "Bolt-On " + version(toml) + " \u00b7 built " + date(file);
}

/// The stamp paragraph for a page.
function block(file = DATE_FILE, toml = TOML) {
  return (
    START +
    '\n<p class="build-stamp" id="build-stamp">' +
    text(file, toml) +
    "</p>\n" +
    END
  );
}

/// Replace the STAMP block in a page. Throws when the markers are gone.
function inject(html, file = DATE_FILE, toml = TOML) {
  const from = html.indexOf(START);
  const to = html.indexOf(END);
  if (from === -1 || to === -1 || to < from) {
    throw new Error("the page has no STAMP block");
  }
  return html.slice(0, from) + block(file, toml) + html.slice(to + END.length);
}

module.exports = { version, date, text, block, inject, START, END, DATE_FILE, TOML };
