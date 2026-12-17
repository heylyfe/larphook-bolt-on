/* The shot sounds, worked like a player works them, in a headless Chrome.
 *
 *   node test-sounds.js
 *
 * Covers: every sound row exists with its play button, the length and its mute;
 * one tap starts exactly one sound and a second tap stops it; a second row stops
 * the first; the sound the build makes is worked out from its parts and its gun
 * (the rule table logic.js uses), and Fire plays it; a gun that refuses a part
 * takes it off and the sound follows; a sound picked by hand is an override
 * that travels with the build; the volume, the mute, the gun and the pick
 * survive a reload; the page synthesises the same clip Node does; the page
 * still opens from file:// and asks the network for nothing; and nothing is
 * made before the first play.
 *
 * It also writes the page size, which the load test and docs/GUIDE.md#offline-editor-and-load-times
 * quote. No Chrome is a failure by default; set BOLT_ON_ALLOW_NO_CHROME=1
 * only for a local machine without a browser. Nothing here
 * listens to a sound: the page has no speaker in a headless Chrome, and the
 * numbers are measurements of the samples.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const cdp = require("./cdp.js");
const synth = require("./synth.js");
const { make } = require("./logic.js");
const registry = require("./guns.js").load();

const page = path.join(__dirname, "bolt-on-3d.html");

const PAGE_BUDGET = 1_000_000;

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

function build(tab) {
  return tab.evaluate("window.BoltOnPage.build()", true);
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
    if (process.env.BOLT_ON_ALLOW_NO_CHROME === "1") {
      console.log("sounds: skipped, no Chrome or Chromium on this machine (BOLT_ON_ALLOW_NO_CHROME=1)");
      return;
    }
    console.error("sounds: no Chrome or Chromium found; install one or set BOLT_ON_CHROME");
    process.exit(1);
  }

  const expectedRows = registry.sound_cases.flatMap((entry) =>
    Array.from({ length: entry.takes }, (_, at) => `${entry.case}.${at + 1}`)
  );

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
    // Start from a clean build: no gun, rifle family, no parts.
    await tab.evaluate('document.getElementById("reset").click()');
    await tab.evaluate("window.BoltOnPage.pickGun(null)");
    await sleep(150);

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
            mute: Boolean(mute),
            derived: row.classList.contains("derived")
          });
        }
        return out;
      })()`,
      true
    );
    check("twelve sound rows", rows.length === 12, rows.length);
    check(
      "every row has a play button, a length and a mute",
      rows.length === 12 && rows.every((row) => row.button && row.mute && /^\d\.\d\d s$/.test(row.length)),
      rows.map((row) => row.length).join(" ")
    );
    check(
      "the rows are the four cases, three takes each, in the mod's order",
      rows.map((row) => row.id).join() === expectedRows.join(),
      rows.map((row) => row.id).join(" ")
    );
    check(
      "with no part fitted, the plain rows are this build's",
      rows.filter((row) => row.derived).map((row) => row.id).join() === "shot.plain.1,shot.plain.2,shot.plain.3"
    );

    const before = await state(tab);
    check("nothing is made before a play", before.made === 0, before.made);
    check("nothing plays before a play", before.playing === null, before.playing);

    // ---- One tap: one sound starts.
    await tab.evaluate('document.querySelector(\'.sound-row[data-sound="shot.plain.1"]\').click()');
    await sleep(500);
    const started = await state(tab);
    check("a tap starts a sound", started.plays === 1 && started.playing === "shot.plain.1", started.playing);
    check("the clip is made for that play", started.made === 1, started.made);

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
    check("a replay of a made clip makes nothing new", second.made === 2, second.made);
    await tab.evaluate('document.querySelector(".sound-row.playing").click()');
    await sleep(200);

    // ---- The sound follows the gun and the parts.
    await tab.evaluate(
      `(function () {
        var pick = document.getElementById("gun");
        pick.value = "duke-556";
        pick.dispatchEvent(new Event("change", { bubbles: true }));
      })()`
    );
    await sleep(200);
    const duke = await state(tab);
    check(
      "picking the Duke 556 uses its measured shot",
      duke.gun === "duke-556" && duke.derived === "shot.plain" && duke.target.basis === "measured" &&
        duke.target.centroid_hz === 907 && duke.target.decay_ms === 150,
      JSON.stringify(duke.target)
    );
    await tab.evaluate('window.BoltOnPage.fitPart("muzzle.suppressor")');
    await sleep(200);
    const quiet = await state(tab);
    const logic = make(Object.assign(JSON.parse(fs.readFileSync(path.join(__dirname, "catalogue.json"), "utf8")), { guns: registry }));
    const want = logic.soundTarget("duke-556", { muzzle: "muzzle.suppressor" });
    check(
      "a fitted suppressor makes the build's sound suppressed, by the shared rule table",
      quiet.derived === "shot.suppressed" && JSON.stringify(quiet.target) === JSON.stringify(want),
      quiet.derived
    );
    check(
      "the suppressed rows are marked as this build's",
      (await tab.evaluate(
        'Array.prototype.map.call(document.querySelectorAll("#sound-list .sound-row.derived"), function (row) { return row.getAttribute("data-sound"); }).join()'
      )) === "shot.suppressed.1,shot.suppressed.2,shot.suppressed.3"
    );
    check(
      "the page says which shot the build fires and what it is built from",
      /suppressed shot, built from the Duke 556's measured shot/.test(
        await tab.evaluate('document.getElementById("sound-derived").textContent')
      ),
      await tab.evaluate('document.getElementById("sound-derived").textContent')
    );
    await tab.evaluate("window.BoltOnPage.fire()");
    await sleep(200);
    const shot1 = (await state(tab)).playing;
    await tab.evaluate("window.BoltOnPage.fire()");
    await sleep(200);
    const shot2 = (await state(tab)).playing;
    check(
      "Fire plays the build's sound, the next take each shot",
      shot1 === "shot.suppressed.1" && shot2 === "shot.suppressed.2",
      shot1 + " then " + shot2
    );
    await tab.evaluate("window.BoltOnPage.fire()");
    await tab.evaluate('document.querySelector(".sound-row.playing") && document.querySelector(".sound-row.playing").click()');
    await sleep(150);

    // ---- A launcher takes no optic part: the red dot comes off, the
    // suppressor it does allow stays.
    await tab.evaluate('window.BoltOnPage.fitPart("optic.reddot")');
    await sleep(150);
    await tab.evaluate('window.BoltOnPage.pickGun("hillinger-boomer")');
    await sleep(200);
    const boomer = await build(tab);
    const boomerSound = await state(tab);
    const status = await tab.evaluate('document.getElementById("status").textContent');
    check(
      "a launcher takes the red dot off and says why",
      boomer.gun === "hillinger-boomer" && !boomer.items.optic && /Removed Red dot \(no optic slot\)/.test(status),
      status
    );
    check("the launcher keeps the suppressor it allows", boomer.items.muzzle === "muzzle.suppressor");
    check("the launcher's sound stays suppressed", boomerSound.derived === "shot.suppressed", boomerSound.derived);
    check(
      "the 3D view says it shows a stand-in, not the gun",
      /stand-in, not a model of this gun/.test(status) && boomer.rifle === "marksman",
      boomer.rifle
    );
    await tab.evaluate('window.BoltOnPage.fitPart("muzzle.none")');
    await sleep(150);
    await tab.evaluate('window.BoltOnPage.pickGun("duke-556")');
    await sleep(150);

    // ---- The same clip in the page as in Node.
    const pageMeasure = await tab.evaluate(
      `(function () {
        var target = window.BoltOnPage.sound().target;
        var clip = window.BoltOnSynth.render(Object.assign({ seed: "duke-556|shot.plain" }, target), 1);
        var m = window.BoltOnSynth.measure(clip.samples, clip.rate);
        var sum = 0;
        for (var i = 0; i < clip.samples.length; i += 1) { sum += clip.samples[i] * (i % 7 + 1); }
        return { shares: m.shares, centroid: m.centroid, decay: m.decay, length: clip.samples.length, sum: sum };
      })()`,
      true
    );
    const nodeClip = synth.render(Object.assign({ seed: "duke-556|shot.plain" }, logic.soundTarget("duke-556", {})), 1);
    let nodeSum = 0;
    for (let i = 0; i < nodeClip.samples.length; i += 1) {
      nodeSum += nodeClip.samples[i] * ((i % 7) + 1);
    }
    check(
      "the page makes the same samples Node does",
      pageMeasure.length === nodeClip.samples.length && Math.abs(pageMeasure.sum - nodeSum) < 1e-3,
      pageMeasure.length + " samples, checksum " + pageMeasure.sum.toFixed(4) + " vs " + nodeSum.toFixed(4)
    );
    check(
      "the page's clip has the Duke 556's measured shape",
      Math.abs(pageMeasure.shares[0] - 0.616) <= 0.08 &&
        Math.abs(pageMeasure.centroid / 907 - 1) <= 0.25 &&
        Math.abs(pageMeasure.decay / 0.15 - 1) <= 0.4,
      pageMeasure.shares.map((value) => value.toFixed(3)).join(" ") +
        ", " + Math.round(pageMeasure.centroid) + " Hz, " + Math.round(pageMeasure.decay * 1000) + " ms"
    );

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

    // ---- A sound picked by hand is an override: Fire plays it.
    await tab.evaluate(
      `(function () {
        var pick = document.getElementById("sound-pick");
        pick.value = "shot.compensated.3";
        pick.dispatchEvent(new Event("change", { bubbles: true }));
      })()`
    );
    await tab.evaluate("window.BoltOnPage.fire()");
    await sleep(200);
    const override = await state(tab);
    check(
      "a picked sound overrides the parts when Fire is pressed",
      override.playing === "shot.compensated.3" && override.derived === "shot.plain",
      override.playing
    );
    await tab.evaluate('document.querySelector(".sound-row.playing") && document.querySelector(".sound-row.playing").click()');

    // ---- Reload: the volume, the mute, the gun and the pick come back.
    await open(tab);
    const after = await state(tab);
    check("the volume survives a reload", Math.abs(after.volume - 0.3) < 0.001, after.volume);
    check("the mute survives a reload", after.muted === true);
    check("the picked sound survives a reload", after.picked === "shot.compensated.3", after.picked);
    check("the gun survives a reload", after.gun === "duke-556", after.gun);
    const shown = await tab.evaluate(
      `(function () {
        return {
          volume: document.getElementById("sound-volume").value,
          mute: document.getElementById("sound-mute").getAttribute("aria-pressed"),
          pick: document.getElementById("sound-pick").value,
          gun: document.getElementById("gun").value
        };
      })()`,
      true
    );
    check(
      "the controls show the saved settings",
      shown.volume === "30" && shown.mute === "true" && shown.pick === "shot.compensated.3" && shown.gun === "duke-556",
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

    // Leave the saved state as a player would find it.
    await tab.evaluate(
      `(function () {
        var pick = document.getElementById("sound-pick");
        pick.value = "";
        pick.dispatchEvent(new Event("change", { bubbles: true }));
        window.BoltOnPage.pickGun(null);
      })()`
    );

    // ---- The weight: the page, with no sound block in it.
    const source = fs.readFileSync(page, "utf8");
    const pageBytes = Buffer.byteLength(source.replace(/\r\n/g, "\n"), "utf8");
    check("the page stays inside the size budget", pageBytes <= PAGE_BUDGET, pageBytes + " of " + PAGE_BUDGET + " bytes");
    check("the page carries no sound block", !/id="sound-block"/.test(source));
    check("the page carries the synth", /BoltOnSynth/.test(source));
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
  console.log("sounds: " + results.length + " checks, every shot made in the page from the gun's numbers");
}

main().catch((error) => {
  console.error("sounds: " + error.message);
  process.exit(1);
});
