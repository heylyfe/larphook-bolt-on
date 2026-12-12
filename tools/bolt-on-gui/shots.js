/* Take the gallery pictures from the real attachment screen.
 *
 * Each starter build is opened in a headless Chrome as
 *   bolt-on-3d.html?build=<id>&shot=1
 * which fits the build and hides everything except the gun view and the build
 * stamp. Chrome writes one PNG per build into shots/guide/, and this script
 * writes shots/guide/index.json with the name, the parts and the total price.
 * build-guide.js then puts those pictures in the guide.
 *
 * The page has to be built first (node build-3d.js).
 *
 * Usage:
 *   node shots.js
 *   BOLT_ON_CHROME=/path/to/chrome node shots.js
 */

"use strict";

const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

const here = __dirname;
const root = path.resolve(here, "..", "..");
const page = path.join(here, "bolt-on-3d.html");
const outDir = path.join(root, "shots", "guide");
const catalogue = JSON.parse(fs.readFileSync(path.join(here, "catalogue.json"), "utf8"));
const starters = require("./starters.js").load();
const LOGIC = require("./logic.js");

const WIDTH = 1000;
const HEIGHT = 620;
const BUDGET = 400_000;

const mod = LOGIC.make(catalogue);

function findChrome() {
  if (process.env.BOLT_ON_CHROME) {
    return process.env.BOLT_ON_CHROME;
  }
  const names = [
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium"
  ];
  for (const name of names) {
    if (name.startsWith("/")) {
      if (fs.existsSync(name)) {
        return name;
      }
      continue;
    }
    const found = spawnSync("which", [name], { encoding: "utf8" });
    if (found.status === 0 && found.stdout.trim()) {
      return found.stdout.trim();
    }
  }
  return null;
}

function pngSize(buffer) {
  return {
    width: buffer.readUInt32BE(16),
    height: buffer.readUInt32BE(20),
    ok: buffer.slice(1, 4).equals(Buffer.from("PNG"))
  };
}

if (!fs.existsSync(page)) {
  console.error("bolt-on-3d.html is missing; run node build-3d.js first");
  process.exit(1);
}

const chrome = findChrome();
if (!chrome) {
  console.error(
    "no Chrome or Chromium found; set BOLT_ON_CHROME to the browser binary"
  );
  process.exit(1);
}

fs.mkdirSync(outDir, { recursive: true });

const profile = fs.mkdtempSync(path.join(require("os").tmpdir(), "bolt-on-shot-"));
const shots = [];
for (const build of starters.builds) {
  const file = build.id + ".png";
  const target = path.join(outDir, file);
  const parts = page.split(path.sep).map((part, index) =>
    index === 0 && /^[a-zA-Z]:$/.test(part) ? part : encodeURIComponent(part));
  const url =
    "file://" + (/^[a-zA-Z]:$/.test(parts[0]) ? "/" : "") + parts.join("/") +
    "?build=" +
    encodeURIComponent(build.id) +
    "&shot=1";
  const args = [
    "--headless=new",
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    "--window-size=" + WIDTH + "," + HEIGHT,
    "--virtual-time-budget=8000",
    "--user-data-dir=" + profile,
    "--screenshot=" + target,
    url
  ];
  const run = spawnSync(chrome, args, { encoding: "utf8", timeout: 120_000 });
  if (run.error) {
    console.error("chrome failed for " + build.id + ": " + run.error.message);
    process.exit(1);
  }
  if (!fs.existsSync(target)) {
    console.error("chrome wrote no picture for " + build.id + ": " + (run.stderr || "").trim());
    process.exit(1);
  }
  const png = fs.readFileSync(target);
  const size = pngSize(png);
  if (!size.ok) {
    console.error(target + " is not a PNG");
    process.exit(1);
  }

  const names = [];
  let price = 0;
  for (const slot of catalogue.slots) {
    const id = build.items[slot];
    if (!id) {
      continue;
    }
    const item = mod.byId[id];
    if (!item) {
      console.error(build.id + " names a part that does not exist: " + id);
      process.exit(1);
    }
    names.push(item.name);
    price += item.price;
  }

  shots.push({
    id: build.id,
    name: build.name,
    family: build.family,
    file: file,
    width: size.width,
    height: size.height,
    bytes: png.length,
    price: price,
    parts: names
  });
  console.log(
    "shot " + file + " (" + size.width + "x" + size.height + ", " + png.length + " bytes, " + price + ")"
  );
}

fs.rmSync(profile, { recursive: true, force: true });

// The three pictures are of three different guns, so they cannot be equal.
for (const shot of shots) {
  const a = fs.readFileSync(path.join(outDir, shot.file));
  for (const other of shots) {
    if (other === shot) {
      continue;
    }
    const b = fs.readFileSync(path.join(outDir, other.file));
    if (a.equals(b)) {
      console.error(shot.file + " and " + other.file + " are the same picture");
      process.exit(1);
    }
  }
}

const total = shots.reduce((sum, shot) => sum + shot.bytes, 0);
if (total > BUDGET) {
  console.error("the gallery pictures are " + total + " bytes, over the " + BUDGET + " budget");
  process.exit(1);
}

fs.writeFileSync(
  path.join(outDir, "index.json"),
  JSON.stringify({ version: 1, width: WIDTH, height: HEIGHT, shots: shots }, null, 2) + "\n"
);
console.log("wrote shots/guide/index.json (" + shots.length + " builds, " + total + " bytes of pictures)");
