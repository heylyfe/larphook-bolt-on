/* Open the built page from disk in a headless Chrome and work it like a player.
 *
 *   node test-load.js
 *
 * It checks the things the lazy loading changed: one rifle is decoded for the
 * first screen, the rifle switch decodes the next one when it is asked for, a
 * fitted part is decoded when it is fitted, and the part rows show their
 * picture after the sheet arrives. The page still has to come from file://.
 *
 * No Chrome, no test: it prints a skip line and exits 0, so a runner without a
 * browser stays green.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const cdp = require("./cdp.js");

const page = path.join(__dirname, "bolt-on-3d.html");

const SCRIPT = `
(async function () {
  var slep = function (ms) { return new Promise(function (done) { setTimeout(done, ms); }); };
  var out = [];
  function check(name, ok, detail) {
    out.push({ name: name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
  }

  var api = window.BoltOnPage;
  check("the page exposes BoltOnPage", api);
  if (!api || !api.viewer()) {
    return JSON.stringify(out);
  }
  await slep(50);
  var viewer = api.viewer();
  var first = viewer.stats();
  check("one rifle is decoded for the first screen", first.rifles === 1, "rifles " + first.rifles);
  check("no part is decoded before it is fitted", first.models === 0, "models " + first.models);
  check("the rifle on screen is the saved one", first.rifle === "rifle", first.rifle);
  check("the gun is drawn", first.triangles > 500, first.triangles + " triangles");
  check("the drawing line is gone", !document.getElementById("view-loading"));
  check("nine mount rows", document.querySelectorAll("#slots .slot").length === 9);
  check(
    "the gun view is a canvas from this file",
    Boolean(document.getElementById("view-canvas")) && location.protocol === "file:",
    location.protocol
  );

  // The wide screen: the parts stay a column, and nothing goes sideways.
  check(
    "the wide page does not scroll sideways",
    document.documentElement.scrollWidth <= window.innerWidth + 1,
    document.documentElement.scrollWidth + " of " + window.innerWidth
  );
  check(
    "the part list is a column beside the gun on a wide screen",
    window.getComputedStyle(document.getElementById("parts-panel")).position === "static"
  );

  // The shot sounds: one packed block, and nothing unpacked until a play.
  var soundBlock = document.getElementById("sound-block");
  check(
    "the sound block is there and still packed",
    Boolean(soundBlock) && soundBlock.getAttribute("data-pack") === "gzip",
    soundBlock ? soundBlock.textContent.length + " bytes" : "no block"
  );
  check(
    "no sound is unpacked before a play",
    api.sound && api.sound().decoded === false
  );
  check(
    "the sound rows are there before a play",
    document.querySelectorAll("#sound-list .sound-row").length === 12
  );

  // The rifle switch, with a rifle that has not been decoded yet.
  var marksman = document.querySelector('.rifle[data-rifle="marksman"]');
  check("the rifle switch is there", marksman);
  if (marksman) {
    marksman.click();
    await slep(700);
    var second = viewer.stats();
    check(
      "the rifle switch works and decodes that rifle",
      second.rifle === "marksman" && second.rifles === 2,
      second.rifle + ", rifles " + second.rifles
    );
    check("the new rifle is drawn", second.triangles > 500, second.triangles + " triangles");
    check(
      "the switch shows which one is on",
      marksman.getAttribute("aria-pressed") === "true"
    );
  }

  // Fit a part through the picker: it has to be decoded on the way.
  var add = document.querySelector('.slot[data-slot="optic"] .add');
  check("the optic row has a browse button", add);
  if (add) {
    add.click();
    await slep(120);
    var fit = null;
    var rows = document.querySelectorAll("#picker-list .pick-fit");
    for (var i = 0; i < rows.length; i += 1) {
      if (!rows[i].disabled && rows[i].getAttribute("data-id") !== "stock") {
        fit = rows[i];
        break;
      }
    }
    check("the picker offers a part to fit", fit, fit ? fit.getAttribute("data-id") : "");
    if (fit) {
      fit.click();
      await slep(700);
      var third = viewer.stats();
      check(
        "a fitted part is decoded and drawn",
        third.fitted >= 1 && third.models >= 1,
        "fitted " + third.fitted + ", decoded parts " + third.models
      );
    }
  }

  // The sheet arrives on its own, and the row it belongs to shows the picture.
  await slep(900);
  var icon = document.querySelector('.slot[data-slot="optic"] .icon');
  var image = icon ? window.getComputedStyle(icon).backgroundImage : "";
  check("the icon sheet arrived", api.icons());
  check("the part row shows its picture", image.indexOf("data:image") !== -1, image.slice(0, 32));

  return JSON.stringify(out);
})()
`;

async function main() {
  if (!fs.existsSync(page)) {
    console.error("bolt-on-3d.html is missing; run node build-3d.js first");
    process.exit(1);
  }
  const chrome = cdp.findChrome();
  if (!chrome) {
    console.log("load: skipped, no Chrome or Chromium on this machine");
    return;
  }

  const browser = await cdp.launch(chrome, ["--window-size=1280,900"]);
  let results;
  try {
    const opened = await cdp.openPage(browser);
    await opened.send("Page.enable");
    await opened.send("Runtime.enable");
    await opened.send("Page.navigate", { url: cdp.fileUrl(page) });

    // Wait for the page to be up before asking it anything.
    const until = Date.now() + 30000;
    let up = false;
    while (Date.now() < until && !up) {
      up = await opened.evaluate("Boolean(window.BoltOnPage && window.BoltOnPage.ready())");
      if (!up) {
        await new Promise((done) => setTimeout(done, 150));
      }
    }
    if (!up) {
      throw new Error("the page did not come up in time");
    }

    const text = await opened.evaluate(SCRIPT, true);
    results = JSON.parse(text);

    // The weight budget: the page, and the sound block inside it.
    const pageBytes = fs.statSync(page).size;
    results.push({
      name: "the page stays inside the size budget",
      ok: pageBytes <= 1_000_000,
      detail: pageBytes + " of 1,000,000 bytes"
    });
    const source = fs.readFileSync(page, "utf8");
    const blockText =
      (source.match(/id="sound-block"[^>]*>([^<]*)</) || [])[1] || "";
    results.push({
      name: "the sound block stays small",
      ok: blockText.length > 0 && blockText.length <= 320_000,
      detail: blockText.length + " of 320,000 bytes"
    });
    opened.close();
  } finally {
    try {
      await browser.close();
    } catch (error) {
      // A browser profile that will not go away is not a test failure.
    }
  }

  let bad = 0;
  for (const entry of results) {
    if (!entry.ok) {
      bad += 1;
    }
    console.log(
      "load: " + (entry.ok ? "ok   " : "FAIL ") + entry.name + (entry.detail ? " (" + entry.detail + ")" : "")
    );
  }
  if (bad) {
    console.error("load: " + bad + " check(s) failed");
    process.exit(1);
  }
  console.log("load: " + results.length + " checks, the page works from file:// with lazy models");
}

main().catch((error) => {
  console.error("load: " + error.message);
  process.exit(1);
});
