/* Put the starter builds into the one-file pages.
 *
 * The builds live in starter-builds.json. build.js and build-3d.js call
 * inject(), which writes them into the page as a JSON block. app.js reads the
 * block and shows the builds as read-only rows at the top of the saved list.
 *
 * `node tools/bolt-on-gui/check-starters.js` checks the file against the
 * catalogue without a browser; test-parts.js does the same inside the suite.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const here = __dirname;
const FILE = path.join(here, "starter-builds.json");

const START = "<!-- STARTERS:START -->";
const END = "<!-- STARTERS:END -->";

/// The file as written: { version, builds }.
function load(file = FILE) {
  const data = JSON.parse(fs.readFileSync(file, "utf8"));
  if (!data || !Array.isArray(data.builds) || !data.builds.length) {
    throw new Error("starter-builds.json has no builds");
  }
  return data;
}

function block(file = FILE) {
  return (
    START +
    '\n<script type="application/json" id="starter-builds">' +
    JSON.stringify(load(file)) +
    "</script>\n" +
    END
  );
}

/// Replace the STARTERS block in a page. Throws when the markers are gone.
function inject(html, file = FILE) {
  const from = html.indexOf(START);
  const to = html.indexOf(END);
  if (from === -1 || to === -1 || to < from) {
    throw new Error("the page has no STARTERS block");
  }
  return html.slice(0, from) + block(file) + html.slice(to + END.length);
}

module.exports = { load, block, inject, START, END, FILE };
