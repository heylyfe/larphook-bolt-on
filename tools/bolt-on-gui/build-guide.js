/* Build the player guide: tools/bolt-on-gui/guide.html.
 *
 * The page is one file with no script, no server and no external link. It is
 * built from guide.src.html plus four things that are already in the repo:
 *
 *   - catalogue.json, for every part, its price and its effect;
 *   - the icon sheet, for one picture per part;
 *   - starter-builds.json and shots/guide/index.json, for the gallery;
 *   - build-info.js, for the version and the build day in the corner.
 *
 * The parts table and the gallery are written here, so the guide cannot list a
 * part the catalogue does not have and cannot show a picture that is missing.
 *
 * Usage: node build-guide.js   (run shots.js first, it makes the pictures)
 */

"use strict";

const fs = require("fs");
const path = require("path");

const here = __dirname;
const root = path.resolve(here, "..", "..");
const read = (name) =>
  fs.readFileSync(path.join(here, name), "utf8").replace(/\r\n/g, "\n");

const catalogue = JSON.parse(read("catalogue.json"));
const icons = require("./icons.js").load();
const starters = require("./starters.js").load();
const info = require("./build-info.js");
const LOGIC = require("./logic.js");

const SHOT_DIR = path.join(root, "shots", "guide");
const SHOT_MANIFEST = path.join(SHOT_DIR, "index.json");

const BUDGET = 1_200_000;
const CELL = 44;

const SLOT_NOTES = {
  muzzle: "The end of the barrel. Noise, recoil, reach and flash come from here.",
  barrel: "The barrel itself. Mostly reach, recoil and aim speed; a long barrel is heavy.",
  optic: "The sight. Zoom and aim speed; heavy glass costs movement.",
  underbarrel: "Grip, bipod, laser, torch or sling. Recoil, spread and movement.",
  laser: "Rail laser unit. Accuracy up, handling down slightly, and a visible red beam in game.",
  magazine: "How many rounds fit and how fast you reload. A big magazine is heavy.",
  stock: "The back of the gun. Recoil, aim speed and movement.",
  ammo: "The round itself. Damage, penetration, noise and reach.",
  charm: "A small look on the sling. No stat change.",
  paint: "A colour for the gun. No stat change.",
  bipod: "A folding bipod under the barrel. Steadier aim and tighter spread; heavier to carry.",
  bayonet: "A blade under the muzzle. Fits rifle, SMG, shotgun and sniper classes; modelled stats only.",
  flashlight: "A rail torch. Fits every gun except launchers and the stun gun; a real beam and dot in game.",
  grenade_launcher: "A model of an underbarrel launcher. Fits SMG, rifle and shotgun classes; modelled stats only."
};

const esc = (value) =>
  String(value)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");

const money = (value) => String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ",");

const minus = "\u2212";

/// "range +8, spread −10", with each change marked good or bad for the gun.
function changeHtml(item) {
  const parts = [];
  for (const [field, label] of LOGIC.FIELDS) {
    const value = item.effect ? item.effect[field] : 0;
    if (!value) {
      continue;
    }
    const good = LOGIC.LOWER_IS_BETTER[field] ? value < 0 : value > 0;
    const digits = LOGIC.ABSOLUTE[field] ? 2 : 0;
    const shown =
      (value > 0 ? "+" : minus) +
      (digits ? Math.abs(value).toFixed(digits) : String(Math.abs(Math.round(value))));
    parts.push(
      '<span class="' + (good ? "good" : "bad") + '">' + esc(label + " " + shown) + "</span>"
    );
  }
  if (!parts.length) {
    return '<span class="flat">no stat change</span>';
  }
  return parts.join(", ");
}

/// One picture of a part, cut from the icon sheet.
function iconHtml(item) {
  const rect = icons.icons[item.id];
  if (!rect) {
    throw new Error("no picture for " + item.id + "; run node tools/bolt-on-models/build_icons.js");
  }
  const scale = CELL / icons.cell;
  const x = Math.round(-rect.x * scale);
  const y = Math.round(-rect.y * scale);
  return (
    '<span class="p-icon" style="background-position:' + x + "px " + y + 'px" aria-hidden="true"></span>'
  );
}

/// The fourteen-mount overview: what each one holds, how many parts and the prices.
function slotTable() {
  const rows = ["<table>", "<thead><tr><th>Mount</th><th>What it holds</th><th class=\"num\">Parts</th><th class=\"num\">Price</th></tr></thead>", "<tbody>"];
  for (const slot of catalogue.slots) {
    const items = catalogue.items.filter((item) => item.slot === slot);
    const prices = items.map((item) => item.price);
    const low = Math.min(...prices);
    const high = Math.max(...prices);
    rows.push(
      "<tr><td><a href=\"#slot-" +
        esc(slot) +
        '">' +
        esc(title(slot)) +
        "</a></td><td>" +
        esc(SLOT_NOTES[slot] || "") +
        '</td><td class="num">' +
        items.length +
        '</td><td class="num">' +
        (low === high ? money(low) : money(low) + "\u2013" + money(high)) +
        "</td></tr>"
    );
  }
  rows.push("</tbody>", "</table>");
  return rows.join("\n");
}

function title(slot) {
  return slot.charAt(0).toUpperCase() + slot.slice(1);
}

/// One table per mount, every part with its picture, price and change.
function partsSection() {
  const out = [];
  for (const slot of catalogue.slots) {
    const items = catalogue.items
      .filter((item) => item.slot === slot)
      .slice()
      .sort((a, b) => a.price - b.price || a.name.localeCompare(b.name));
    out.push('<div class="slot-block" id="slot-' + esc(slot) + '">');
    out.push("<h3>" + esc(title(slot)) + "</h3>");
    out.push('<p class="slot-note">' + esc(SLOT_NOTES[slot] || "") + "</p>");
    out.push("<table>");
    out.push(
      '<thead><tr><th></th><th>Part</th><th class="num">Price</th><th>What it changes</th></tr></thead>'
    );
    out.push("<tbody>");
    for (const item of items) {
      out.push(
        '<tr data-part="' +
          esc(item.id) +
          '"><td class="icon-cell">' +
          iconHtml(item) +
          '</td><td><span class="p-name">' +
          esc(item.name) +
          '</span><br><span class="p-desc">' +
          esc(item.desc || "") +
          '</span></td><td class="num">' +
          money(item.price) +
          '</td><td class="p-change">' +
          changeHtml(item) +
          "</td></tr>"
      );
    }
    out.push("</tbody>", "</table>", "</div>");
  }
  return out.join("\n");
}

/// The gallery: one picture of each starter build, from the real editor.
function gallery() {
  if (!fs.existsSync(SHOT_MANIFEST)) {
    throw new Error(
      "no gallery pictures; run node tools/bolt-on-gui/shots.js (it needs a browser)"
    );
  }
  const manifest = JSON.parse(fs.readFileSync(SHOT_MANIFEST, "utf8"));
  const shots = new Map(manifest.shots.map((shot) => [shot.id, shot]));
  const out = ['<div class="gallery">'];
  for (const build of starters.builds) {
    const shot = shots.get(build.id);
    if (!shot) {
      throw new Error("no picture for the starter build " + build.id + "; run node shots.js");
    }
    const file = path.join(SHOT_DIR, shot.file);
    if (!fs.existsSync(file)) {
      throw new Error("the picture " + shot.file + " is missing; run node shots.js");
    }
    const png = fs.readFileSync(file);
    if (!png.slice(1, 4).equals(Buffer.from("PNG"))) {
      throw new Error(shot.file + " is not a PNG");
    }
    const parts = shot.parts.map((name) => esc(name)).join(", ");
    out.push('<figure class="card">');
    out.push(
      '<img src="data:image/png;base64,' +
        png.toString("base64") +
        '" alt="' +
        esc("The " + shot.name + " build on the stand-in rifle") +
        '" width="' +
        shot.width +
        '" height="' +
        shot.height +
        '">'
    );
    out.push("<figcaption>");
    out.push('<span class="name">' + esc(shot.name) + "</span>");
    out.push(
      '<p class="parts">' + esc(title(shot.family)) + " \u00b7 " + shot.parts.length + " parts: " + parts + "</p>"
    );
    out.push('<p class="price">' + money(shot.price) + "</p>");
    out.push("</figcaption>", "</figure>");
  }
  out.push(
    '<div class="card more">Room for more builds.<br>Each new starter gets a picture from the same screen.</div>'
  );
  out.push("</div>");
  return out.join("\n");
}

/// Put the picture sheet in the page as one data URI and its size.
function injectSheet(html) {
  const scale = CELL / icons.cell;
  const size = Math.round(icons.width * scale) + "px " + Math.round(icons.height * scale) + "px";
  const line =
    "  --cell: " +
    CELL +
    "px;\n  --sheet: url(\"data:image/png;base64," +
    icons.sheet.replace(/^data:image\/png;base64,/, "") +
    "\");\n  --sheet-size: " +
    size +
    ";";
  if (!html.includes("  --cell: " + CELL + "px;")) {
    throw new Error("guide.src.html has no --cell line");
  }
  return html.replace("  --cell: " + CELL + "px;", line);
}

function fill(html, name, body) {
  const start = "<!-- " + name + ":START -->";
  const end = "<!-- " + name + ":END -->";
  const from = html.indexOf(start);
  const to = html.indexOf(end);
  if (from === -1 || to === -1 || to < from) {
    throw new Error("guide.src.html has no " + name + " block");
  }
  return html.slice(0, from) + start + "\n" + body + "\n" + end + html.slice(to + end.length);
}

let html = read("guide.src.html");
html = injectSheet(html);
html = fill(html, "SLOTS", slotTable());
html = fill(html, "PARTS", partsSection());
html = fill(html, "GALLERY", gallery());
html = info.inject(html);

for (const bad of ["http://", "https://", 'src="/', "@import"]) {
  if (html.includes(bad)) {
    throw new Error("the guide must not carry " + bad);
  }
}

if (html.length > BUDGET) {
  throw new Error("the guide is " + html.length + " bytes, over the " + BUDGET + " budget");
}

const out = path.join(here, "guide.html");
fs.writeFileSync(out, html);
console.log(
  "wrote " +
    path.relative(process.cwd(), out) +
    " (" +
    html.length +
    " bytes, " +
    catalogue.items.length +
    " parts in " +
    catalogue.slots.length +
    " mounts, " +
    starters.builds.length +
    " gallery pictures, " +
    info.text() +
    ")"
);
