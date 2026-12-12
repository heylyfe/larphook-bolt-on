/* Put the icon sheet into the one-file pages.
 *
 * The sheet is assets/models/icons/parts.png with assets/models/icons/index.json
 * beside it. A browser refuses to fetch a local picture from file://, so the
 * picture goes into the page as a data URI and the rectangles go in as JSON.
 *
 * `node tools/bolt-on-models/build_icons.js` makes the sheet; this module only
 * carries it. build.js and build-3d.js both call inject().
 */

"use strict";

const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "..", "..");
const DIR = path.join(ROOT, "assets", "models", "icons");

const START = "<!-- ICONS:START -->";
const END = "<!-- ICONS:END -->";

/// The sheet, as the page wants it: one data URI and a rectangle per part.
function load(dir = DIR) {
  const indexPath = path.join(dir, "index.json");
  const sheetPath = path.join(dir, "parts.png");
  if (!fs.existsSync(indexPath) || !fs.existsSync(sheetPath)) {
    throw new Error(
      "the icon sheet is missing; run node tools/bolt-on-models/build_icons.js"
    );
  }
  const data = JSON.parse(fs.readFileSync(indexPath, "utf8"));
  const png = fs.readFileSync(sheetPath);
  const icons = {};
  for (const entry of data.icons) {
    icons[entry.id] = { x: entry.x, y: entry.y, w: entry.w, h: entry.h };
  }
  return {
    sheet: "data:image/png;base64," + png.toString("base64"),
    cell: data.cell,
    columns: data.columns,
    rows: data.rows,
    width: data.width,
    height: data.height,
    bytes: png.length,
    icons
  };
}

/// The script block for index.html.
function block(dir = DIR) {
  return (
    START +
    '\n<script type="application/json" id="icon-data">' +
    JSON.stringify(load(dir)) +
    "</script>\n" +
    END
  );
}

/// Replace the ICONS block in a page. Throws when the markers are gone.
function inject(html, dir = DIR) {
  const from = html.indexOf(START);
  const to = html.indexOf(END);
  if (from === -1 || to === -1 || to < from) {
    throw new Error("the page has no ICONS block");
  }
  return html.slice(0, from) + block(dir) + html.slice(to + END.length);
}

module.exports = { load, block, inject, START, END, DIR };
