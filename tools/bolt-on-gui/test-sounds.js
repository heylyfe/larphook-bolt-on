/* The shot sounds, worked like a player works them, in a headless Chrome.
 *
 *   node test-sounds.js
 *
 * Covers: every sound row exists with its play button, the length and its mute;
 * one tap starts exactly one sound and a second tap stops it; a second row stops
 * the first; the volume and the mute survive a reload; the picked sound travels
 * with the build; the page still opens from file:// and asks the network for
 * nothing; and the sound block is unpacked only when a sound is first played.
 *
 * It also writes the page size and the block size, which the load test and
 * docs/LOADING.md quote. No Chrome, no test: it prints a skip line and exits 0.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const cdp = require("./cdp.js");
const sounds = require("./sounds.js");

const page = path.join(__dirname, "bolt-on-3d.html");

const PAGE_BUDGET = 1_000_000;
const BLOCK_BUDGET = 360_000;

const READY = "Boolean(window.BoltOnPage && window.BoltOnPage.ready())";

function sleep(ms) {
  return new Promise((done) => setTimeout(done, ms));
}

async function waitReady(tab, ms) {
  const until = Date.now() + (ms || 30000);
  for (;;) {
    if (await tab.evaluate(READY)) {
      return true;
    }
    if (Date.now() > until) {
      return false;
    }
    await sleep(120);
  }
}

async function open(tab) {
  await tab.send("Page.navigate", { url: cdp.fileUrl(page) });
  if (!(await waitReady(tab))) {
    throw new Error("the page did not come up");
  }
  await sleep(250);
}

function state(tab) {
  return tab.evaluate("window.BoltOnPage.sound()", true);
}

async function main() {
  const results = [];
  const check = (name, ok, detail) => {
    results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
  };

  if (!fs.existsSync(page)) {
    console.error("bolt-on-3d.html is missing; run node build-3d.js first");
    process.exit(1);
  }
  const chrome = cdp.findChrome();
  if (!chrome) {
    console.log("sounds: skipped, no Chrome or Chromium on this machine");
    return;
  }

  const browser = await cdp.launch(chrome, ["--window-size=1280,900"]);
  try {
    const tab = await cdp.openPage(browser);
    await tab.send("Page.enable");
    await tab.send("Runtime.enable");
    await tab.send("Page.addScriptToEvaluateOnNewDocument", {
      source:
        "window.__soundNet = 0;" +
        "if (window.fetch) { var f = window.fetch; window.fetch = function () { window.__soundNet += 1; return f.apply(this, arguments); }; }" +
        "if (window.XMLHttpRequest) { var o = window.XMLHttpRequest.prototype.open; window.XMLHttpRequest.prototype.open = function () { window.__soundNet += 1; return o.apply(this, arguments); }; }"
    });
    await open(tab);

    // ---- The rows: twelve, each with a play button, a length and a mute.
    const rows = await tab.evaluate(
      `(function () {
        var out = [];
        var list = document.querySelectorAll("#sound-list .sound-row");
        for (var i = 0; i < list.length; i += 1) {
          var row = list[i];
          var play = row.querySelector("button[data-play]");
          var len = row.querySelector(".sound-len");
          var mute = row.querySelector("button[data-mute]");
          out.push({
            id: row.getAttribute("data-sound"),
            button: Boolean(play),
            length: len ? len.textContent.trim() : "",
            mute: Boolean(mute)
          });
        }
        return out;
      })()`,
      true
    );
    const catalogue = sounds.load().clips;
    check("twelve sound rows", rows.length === 12, rows.length);
    check(
      "every row has a play button, a length and a mute",
      rows.length === 12 && rows.every((row) => row.button && row.mute && /^\d\.\d\d s$/.test(row.length)),
      rows.map((row) => row.length).join(" ")
    );
    check(
      "the rows are the mod's twelve sounds",
      rows.map((row) => row.id).join() === catalogue.map((clip) => clip.id).join()
    );

    const before = await state(tab);
    check("nothing is unpacked before a play", before.decoded === false);
    check("nothing plays before a play", before.playing === null, before.playing);

    // ---- One tap: one sound starts.
    await tab.evaluate('document.querySelector(\'.sound-row[data-sound="shot.plain.1"]\').click()');
    await sleep(500);
    const started = await state(tab);
    check("a tap starts a sound", started.plays === 1 && started.playing === "shot.plain.1", started.playing);
    check("the block is unpacked for that sound", started.decoded === true);

    // ---- A second tap on the same row: it stops.
    await tab.evaluate('document.querySelector(\'.sound-row[data-sound="shot.plain.1"]\').click()');
    await sleep(250);
    const stopped = await state(tab);
    check("a second tap stops it", stopped.playing === null && stopped.stops === 1 && stopped.plays === 1, stopped.stops + " stops");

    // ---- Only one sound plays at a time.
    await tab.evaluate('document.querySelector(\'.sound-row[data-sound="shot.plain.1"]\').click()');
    await sleep(250);
    await tab.evaluate('document.querySelector(\'.sound-row[data-sound="shot.suppressed.2"]\').click()');
    await sleep(250);
    const second = await state(tab);
    check(
      "a second row takes over, and only one plays",
      second.playing === "shot.suppressed.2" && second.plays === 3,
      second.playing + " after " + second.plays + " plays"
    );
    check("the first one was stopped", second.stops === 2, second.stops + " stops");
    check(
      "the row says it is playing",
      (await tab.evaluate('document.querySelector(\'.sound-row[data-sound="shot.suppressed.2"]\').classList.contains("playing")')) === true
    );
    await tab.evaluate('document.querySelector(".sound-row.playing").click()');
    await sleep(200);

    // ---- Volume and mute go into the saved state.
    await tab.evaluate(
      `(function () {
        var slider = document.getElementById("sound-volume");
        slider.value = "30";
        slider.dispatchEvent(new Event("input", { bubbles: true }));
      })()`
    );
    await tab.evaluate('document.getElementById("sound-mute").click()');
    await sleep(150);
    const set = await state(tab);
    check("the volume is set", Math.abs(set.volume - 0.3) < 0.001, set.volume);
    check("the mute is on", set.muted === true);

    // ---- A tap on "Pick a sound for this build" stays in the build.
    await tab.evaluate(
      `(function () {
        var pick = document.getElementById("sound-pick");
        pick.value = "shot.compensated.3";
        pick.dispatchEvent(new Event("change", { bubbles: true }));
      })()`
    );

    // ---- Reload: the volume, the mute and the pick come back.
    await open(tab);
    const after = await state(tab);
    check("the volume survives a reload", Math.abs(after.volume - 0.3) < 0.001, after.volume);
    check("the mute survives a reload", after.muted === true);
    check("the picked sound survives a reload", after.picked === "shot.compensated.3", after.picked);
    const shown = await tab.evaluate(
      `(function () {
        return {
          volume: document.getElementById("sound-volume").value,
          mute: document.getElementById("sound-mute").getAttribute("aria-pressed"),
          pick: document.getElementById("sound-pick").value
        };
      })()`,
      true
    );
    check(
      "the controls show the saved settings",
      shown.volume === "30" && shown.mute === "true" && shown.pick === "shot.compensated.3",
      JSON.stringify(shown)
    );

    // ---- Still a file, still no network.
    const net = await tab.evaluate(
      `(function () {
        return {
          protocol: location.protocol,
          requests: window.__soundNet || 0,
          resources: window.performance.getEntriesByType("resource").length
        };
      })()`,
      true
    );
    check("the page opens from file://", net.protocol === "file:", net.protocol);
    check(
      "the page asks the network for nothing",
      net.requests === 0 && net.resources === 0,
      net.requests + " requests, " + net.resources + " resources"
    );

    // ---- The weight: the page and the one sound block.
    const pageBytes = fs.statSync(page).size;
    const source = fs.readFileSync(page, "utf8");
    const blockText = (source.match(/id="sound-block"[^>]*>([^<]*)</) || [])[1] || "";
    const packed = sounds.summary();
    check("the page stays inside the size budget", pageBytes <= PAGE_BUDGET, pageBytes + " of " + PAGE_BUDGET + " bytes");
    check(
      "the sound block stays inside its budget",
      blockText.length > 0 && blockText.length <= BLOCK_BUDGET,
      blockText.length + " of " + BLOCK_BUDGET + " bytes"
    );
    check(
      "the clips are short and mono",
      packed.clips === 12 && packed.rate === sounds.RATE && packed.maxSeconds <= 0.5,
      packed.rawBytes + " bytes of sound at " + packed.rate + " Hz"
    );
    check(
      "the page keeps the crack: 32 kHz or better",
      packed.rate >= 32000,
      packed.rate + " Hz"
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
    if (!result.ok) {
      bad += 1;
    }
    console.log(
      "sounds: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : "")
    );
  }
  if (bad) {
    console.error("sounds: " + bad + " check(s) failed");
    process.exit(1);
  }
  console.log("sounds: " + results.length + " checks, the twelve clips in one block");
}

main().catch((error) => {
  console.error("sounds: " + error.message);
  process.exit(1);
});
