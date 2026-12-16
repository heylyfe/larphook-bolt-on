/* Check the auto-fit table on a narrow, iPad-sized window.
 *
 *   node tools/parts-viewer/test-narrow.js
 *
 * Opens the built offline viewer, runs Auto-fit all parts, and checks that:
 *   - at 820 px wide the wide table is hidden and one block per part is shown
 *     with short Slot, Boxes, Clamp and Warning lines;
 *   - every block carries the same values as its wide table row, for all 53
 *     parts;
 *   - at 1024 px wide the wide table is shown and the blocks are hidden.
 *
 * No Chrome is a failure by default; set BOLT_ON_ALLOW_NO_CHROME=1 only for a
 * local machine without a browser.
 */

"use strict";

const fs = require("node:fs");
const path = require("node:path");

const cdp = require("../bolt-on-gui/cdp.js");

const pagePath = path.join(__dirname, "out", "index.html");

function sleep(ms) {
  return new Promise((done) => setTimeout(done, ms));
}

async function waitFor(tab, expression, timeoutMs) {
  const until = Date.now() + (timeoutMs || 15000);
  for (;;) {
    const ok = await tab.evaluate(expression, true);
    if (ok) return true;
    if (Date.now() > until) return false;
    await sleep(100);
  }
}

async function setWidth(tab, width, height) {
  await tab.send("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
    screenWidth: width,
    screenHeight: height,
  });
}

const READ_LAYOUT = `(function () {
  var table = document.querySelector("#fit-auto-table");
  if (!table) return null;
  var wide = table.querySelector(".auto-wide");
  var narrow = table.querySelector(".auto-narrow");
  function visible(el) {
    if (!el) return false;
    var style = getComputedStyle(el);
    var rect = el.getBoundingClientRect();
    return style.display !== "none" && style.visibility !== "hidden" && rect.width > 0 && rect.height > 0;
  }
  var cards = [].slice.call(narrow ? narrow.querySelectorAll(".auto-card") : []);
  var rows = [].slice.call(wide ? wide.querySelectorAll("tbody tr") : []);
  return {
    viewport: window.innerWidth,
    scrollWidth: document.documentElement.scrollWidth,
    wideVisible: visible(wide),
    narrowVisible: visible(narrow),
    cards: cards.map(function (card) {
      var rect = card.getBoundingClientRect();
      return {
        id: ((card.querySelector("h4") || {}).textContent || "").trim(),
        labels: [].slice.call(card.querySelectorAll("p .auto-label")).map(function (el) { return el.textContent.trim(); }),
        lines: [].slice.call(card.querySelectorAll("p")).map(function (el) { return el.textContent.trim(); }),
        right: Math.round(rect.right),
        height: Math.round(rect.height)
      };
    }),
    rows: rows.map(function (row) {
      return [].slice.call(row.querySelectorAll("td")).map(function (cell) { return cell.textContent.trim(); });
    })
  };
})()`;

async function main() {
  const results = [];
  const check = (name, ok, detail) => {
    results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
  };

  if (!fs.existsSync(pagePath)) {
    console.error("out/index.html is missing; run node tools/parts-viewer/build.js first");
    process.exit(1);
  }
  const chrome = cdp.findChrome();
  if (!chrome) {
    if (process.env.BOLT_ON_ALLOW_NO_CHROME === "1") {
      console.log("narrow: skipped, no Chrome or Chromium on this machine (BOLT_ON_ALLOW_NO_CHROME=1)");
      return;
    }
    console.error("narrow: no Chrome or Chromium found; install one or set BOLT_ON_CHROME");
    process.exit(1);
  }

  const browser = await cdp.launch(chrome, ["--window-size=1024,900"]);
  try {
    const tab = await cdp.openPage(browser);
    await setWidth(tab, 1024, 900);
    await tab.send("Page.navigate", { url: cdp.fileUrl(pagePath) });
    const fitTab = await waitFor(tab, "Boolean(document.querySelector('[data-nav=\"fit\"]'))");
    check("fit editor tab exists", fitTab);
    if (fitTab) {
      await tab.evaluate("document.querySelector('[data-nav=\"fit\"]').click()", true);
      const button = await waitFor(tab, "Boolean(document.getElementById('fit-auto-all-button'))");
      check("Auto-fit all parts button exists", button);
      if (button) {
        await tab.evaluate("document.getElementById('fit-auto-all-button').click()", true);
        const table = await waitFor(tab, "Boolean(document.querySelector('#fit-auto-table .auto-card'))");
        check("auto-fit table appears", table);
      }
    }

    await setWidth(tab, 820, 1180);
    await sleep(150);
    const narrow = await tab.evaluate(READ_LAYOUT, true);
    check("narrow layout is present", Boolean(narrow));
    if (narrow) {
      check(
        "820 px shows the narrow blocks and hides the wide table",
        narrow.narrowVisible && !narrow.wideVisible,
        "narrow " + narrow.narrowVisible + ", wide " + narrow.wideVisible
      );
      check("53 parts get 53 blocks", narrow.cards.length === 53 && narrow.rows.length === 53, narrow.cards.length + " blocks, " + narrow.rows.length + " rows");
      const labels = ["Slot:", "Boxes:", "Clamp:", "Warning:"];
      const expectedLines = ["Slot: ", "Boxes: ", "Clamp: ", "Warning: "];
      let mismatch = "";
      let readable = true;
      for (let i = 0; i < narrow.cards.length && i < narrow.rows.length; i += 1) {
        const card = narrow.cards[i];
        const row = narrow.rows[i];
        if (card.id !== row[0]) {
          mismatch = "part " + i + ": id " + card.id + " vs " + row[0];
          break;
        }
        if (card.labels.join("|") !== labels.join("|")) {
          mismatch = card.id + ": labels " + card.labels.join(", ");
          break;
        }
        for (let line = 0; line < 4; line += 1) {
          if (card.lines[line] !== expectedLines[line] + row[line + 1]) {
            mismatch = card.id + ": line " + line + " is '" + card.lines[line] + "' not '" + expectedLines[line] + row[line + 1] + "'";
            break;
          }
        }
        if (mismatch) break;
        if (card.right > narrow.viewport + 1 || card.height < 40) {
          readable = false;
          mismatch = card.id + ": right " + card.right + ", height " + card.height;
          break;
        }
      }
      check("every block matches its wide table row and has all four labelled lines", !mismatch, mismatch);
      check("every block fits inside the 820 px window", readable);
      if (narrow.cards[0]) {
        console.log("narrow: sample block: " + narrow.cards[0].lines.join(" | "));
      }
    }

    await setWidth(tab, 1024, 768);
    await sleep(150);
    const wide = await tab.evaluate(READ_LAYOUT, true);
    check(
      "1024 px keeps the wide table and hides the narrow blocks",
      Boolean(wide) && wide.wideVisible && !wide.narrowVisible,
      wide ? "wide " + wide.wideVisible + ", narrow " + wide.narrowVisible : "no table"
    );
  } finally {
    try {
      await browser.close();
    } catch (error) {
      // A browser profile that will not go away is not a test failure.
    }
  }

  let bad = 0;
  for (const result of results) {
    if (!result.ok) bad += 1;
    console.log(
      "narrow: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : "")
    );
  }
  if (bad) {
    console.error("narrow: " + bad + " check(s) failed");
    process.exit(1);
  }
  console.log("narrow: " + results.length + " checks, one readable block per part at 820 px and wide table at 1024 px");
}

main().catch((error) => {
  console.error("narrow: " + error.message);
  process.exit(1);
});
