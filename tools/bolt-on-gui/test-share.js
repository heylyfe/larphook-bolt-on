/* The share code: a build out as text, and a build back in from text.
 *
 *   node test-share.js
 *
 * The first half runs with no browser: every starter build and a full 14-slot
 * build go out as a code and come back as the same build, with config.toml
 * written the same both times; and each kind of bad code gets its own plain
 * sentence. The second half drives the page in a headless Chrome: the code box
 * holds the code, a pasted code shows what it would load and changes nothing
 * until the second press, and the list of saved builds still works.
 *
 * It also writes a picture of the share panel at 1024x768 and 390x844, so the
 * two boxes can be looked at. No Chrome is a failure by default; set
 * BOLT_ON_ALLOW_NO_CHROME=1 only for a local machine without a browser.
 */

"use strict";

const assert = require("assert");
const fs = require("fs");
const path = require("path");

const { make } = require("./logic.js");
const finishes = require("./finishes.js");
const builds = require("./builds.js");
const starters = require("./starter-builds.json");
const share = require("./share.js");
const registry = require("./guns.js").load();

const here = __dirname;
const root = path.join(here, "..", "..");
const page = path.join(here, "bolt-on-3d.html");
const shotDir = path.join(here, "..", "..", "shots", "share");

const catalogue = JSON.parse(fs.readFileSync(path.join(here, "catalogue.json"), "utf8"));
const mod = make(catalogue);
const guns = JSON.parse(fs.readFileSync(path.join(root, "assets", "models", "guns", "index.json"), "utf8"));

const ctx = {
  slots: catalogue.slots,
  itemIds: catalogue.items.map((item) => item.id),
  items: mod.byId,
  finishIds: finishes.ids,
  // The twelve sound rows, in the order the page lists them: each case of the
  // gun registry, three takes each.
  soundIds: registry.sound_cases.flatMap((entry) =>
    Array.from({ length: entry.takes }, (_, at) => `${entry.case}.${at + 1}`)
  ),
  families: builds.FAMILIES,
  rifles: guns.rifles.map((rifle) => rifle.id),
  stances: require("./logic.js").STANCES,
  fits: (id, target) => mod.fits(id, target)
};

// A build with every mount filled, a finish on each, a magazine size and a
// sound: the longest code a player can make.
function fullBuild() {
  const build = {
    name: "Full house",
    family: "rifle",
    rifle: "rifle",
    stance: "aim",
    rounds: 30,
    items: {},
    finishes: {},
    sound: "shot.suppressed.2"
  };
  catalogue.slots.forEach((slot) => {
    const options = catalogue.items.filter((item) => item.slot === slot && item.id.indexOf("none") < 0);
    const pick = options[options.length - 1];
    if (pick) {
      build.items[slot] = pick.id;
      build.finishes[slot] = finishes.ids[finishes.ids.length - 1];
    }
  });
  return build;
}

function sameBuild(a, b) {
  const painted = (build) => {
    const out = {};
    Object.keys(build.finishes || {}).forEach((slot) => {
      const finish = build.finishes[slot];
      if (finish && finish !== "stock") {
        out[slot] = finish;
      }
    });
    return out;
  };
  assert.deepStrictEqual(b.items, a.items, "the parts differ");
  assert.deepStrictEqual(painted(b), painted(a), "the finishes differ");
  assert.strictEqual(b.family, a.family, "the gun family differs");
  assert.strictEqual(b.rounds || null, a.rounds || null, "the magazine differs");
  assert.strictEqual(b.sound || null, a.sound || null, "the sound differs");
  assert.strictEqual(b.stance, a.stance, "the stance differs");
  assert.strictEqual(b.rifle || null, a.rifle || null, "the rifle differs");
}

function roundTrip(build, label) {
  const code = share.encode(build, ctx);
  const back = share.decode(code, ctx);
  assert.ok(back.ok, label + ": the code was refused: " + back.error);
  sameBuild(build, back.build);
  assert.strictEqual(back.build.name, build.name || "Shared build", label + ": the name changed");
  assert.strictEqual(
    mod.configText(back.build),
    mod.configText(build),
    label + ": config.toml differs after the round trip"
  );
  return code;
}

const results = [];
let nodeChecks = 0;
const check = (name, ok, detail) => {
  results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
};

function step(name, run) {
  try {
    const detail = run();
    check(name, true, detail);
  } catch (error) {
    check(name, false, error.message.split("\n")[0]);
  }
}

// ---- Every starter build: out as a code, back as the same build.

starters.builds.forEach((build) => {
  step("starter \"" + build.name + "\": the code loads the same build", () => {
    const code = roundTrip(build, build.name);
    return code.length + " characters";
  });
});

// ---- A full 14-slot build, with finishes and a sound.
const full = fullBuild();
let fullCode = "";
step("a full 14-slot build: the code loads the same build", () => {
  fullCode = roundTrip(full, "full build");
  assert.strictEqual(Object.keys(full.items).length, catalogue.slots.length, "not every mount is filled");
  return fullCode.length + " characters";
});
step("the full code is short", () => {
  assert.ok(fullCode.length <= 96, "the full code is " + fullCode.length + " characters");
  return fullCode.length + " characters";
});
step("the code carries its version", () => {
  assert.ok(/^B2\./.test(fullCode), "the code does not start with B2.");
  return fullCode.slice(0, 3);
});
step("the code carries no player name and no time", () => {
  assert.strictEqual(/19\d\d|20\d\d/.test(fullCode), false, "the code holds something like a year");
  return "name only";
});
step("a name with spaces and an accent comes back", () => {
  const named = Object.assign({}, full, { name: "Zoë's rifle" });
  const back = share.decode(share.encode(named, ctx), ctx);
  assert.ok(back.ok, back.error);
  assert.strictEqual(back.build.name, "Zoë's rifle");
});

// ---- The refusals: one plain sentence each, and no build.
function refusal(code, reason) {
  const out = share.decode(code, ctx);
  assert.strictEqual(out.ok, false, "the code was accepted");
  assert.strictEqual(out.reason, reason, "wrong reason: " + out.reason + " / " + out.error);
  assert.ok(/^[A-Z]/.test(out.error), "not a plain sentence: " + out.error);
  const ends = out.error.match(/[.!?](\s|$)/g) || [];
  assert.strictEqual(ends.length, 1, "more than one sentence: " + out.error);
  return out.error;
}

step("an empty paste is refused", () => {
  assert.strictEqual(refusal("", "empty"), share.errors.empty);
});
step("junk text is refused", () => {
  refusal("hello there, this is not a code", "junk");
});
step("a code from an older version is refused", () => {
  const body = fullCode.split(".").slice(2).join(".");
  const old = "B0.abcde." + body;
  assert.strictEqual(refusal(old, "older"), share.errors.older);
});
step("a code from a newer version is refused", () => {
  const body = fullCode.split(".").slice(2).join(".");
  refusal("B3.abcde." + body, "newer");
});
step("a code with a bad checksum is refused", () => {
  const spoilt = fullCode.slice(0, 3) + (fullCode[3] === "a" ? "b" : "a") + fullCode.slice(4);
  refusal(spoilt, "damaged");
});
step("a cut-short code is refused", () => {
  refusal(fullCode.slice(0, fullCode.length - 12), "damaged");
  refusal(fullCode.slice(0, 18), "damaged");
});
step("a part this page does not have is refused", () => {
  const thinner = Object.assign({}, ctx, { itemIds: [] });
  const out = share.decode(fullCode, thinner);
  assert.strictEqual(out.ok, false);
  assert.strictEqual(out.reason, "part", out.reason);
});
step("a code with a part that does not fit the family is refused", () => {
  const bad = Object.assign({}, fullBuild(), { family: "pistol", name: "Bad fit" });
  const out = share.decode(share.encode(bad, ctx), ctx);
  assert.strictEqual(out.ok, false, "the non-fitting part was accepted");
  assert.strictEqual(out.reason, "fit", out.reason);
  assert.strictEqual(out.error, share.errors.fit);
  return out.error;
});
step("a sound this page does not have is refused", () => {
  const quiet = Object.assign({}, ctx, { soundIds: [] });
  const out = share.decode(fullCode, quiet);
  assert.strictEqual(out.ok, false);
  assert.strictEqual(out.reason, "sound", out.reason);
});
step("a code pasted with line breaks still reads", () => {
  const wrapped = fullCode.slice(0, 30) + "\n" + fullCode.slice(30, 50) + "\n  " + fullCode.slice(50);
  const back = share.decode(wrapped, ctx);
  assert.ok(back.ok, back.error);
  sameBuild(full, back.build);
});

// A valid checksum must not make malformed or missing numbers acceptable.
function checksum(text) {
  let hash = 0x811c9dc5;
  for (let i = 0; i < text.length; i += 1) {
    hash ^= text.charCodeAt(i) & 0xff;
    hash = (hash + ((hash << 1) + (hash << 4) + (hash << 7) + (hash << 8) + (hash << 24))) >>> 0;
  }
  let value = (hash % 60466176).toString(36);
  while (value.length < 5) value = "0" + value;
  return value;
}
function resign(code, body) {
  const bar = code.indexOf("|");
  const tail = bar === -1 ? "" : code.slice(bar);
  return "B2." + checksum(body + tail) + "." + body + tail;
}
function resignBody(change) {
  const bar = fullCode.indexOf("|");
  const body = fullCode.slice(fullCode.indexOf(".", 3) + 1, bar === -1 ? fullCode.length : bar);
  return resign(fullCode, change(body));
}
step("a part entry with no finish number is refused", () => {
  const changed = resignBody((body) => {
    const parts = body.split("-");
    const tokens = parts[1].split(",");
    tokens[0] = tokens[0].slice(0, tokens[0].indexOf(":") + 1);
    parts[1] = tokens.join(",");
    return parts.join("-");
  });
  const out = share.decode(changed, ctx);
  assert.strictEqual(out.ok, false, "the missing finish was accepted");
  assert.strictEqual(out.reason, "damaged", out.reason);
});
step("a part number with trailing junk is refused", () => {
  const changed = resignBody((body) => {
    const parts = body.split("-");
    const tokens = parts[1].split(",");
    tokens[0] = tokens[0].replace(/^([0-9a-z]+)/i, "$1!");
    parts[1] = tokens.join(",");
    return parts.join("-");
  });
  const out = share.decode(changed, ctx);
  assert.strictEqual(out.ok, false, "trailing junk was accepted");
  assert.strictEqual(out.reason, "damaged", out.reason);
});
step("a sound field with no number is refused", () => {
  const changed = resignBody((body) => {
    const parts = body.split("-");
    parts[2] = "";
    return parts.join("-");
  });
  const out = share.decode(changed, ctx);
  assert.strictEqual(out.ok, false, "the empty sound field was accepted");
  assert.strictEqual(out.reason, "damaged", out.reason);
});
step("a rounds field with trailing junk is refused", () => {
  const changed = resignBody((body) => {
    const parts = body.split("-");
    const fields = parts[0].split("_");
    fields[3] = fields[3] + "!";
    parts[0] = fields.join("_");
    return parts.join("-");
  });
  const out = share.decode(changed, ctx);
  assert.strictEqual(out.ok, false, "trailing junk in rounds was accepted");
  assert.strictEqual(out.reason, "damaged", out.reason);
});

nodeChecks = results.length;
for (const result of results) {
  console.log("share: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : ""));
}
if (results.some((result) => !result.ok)) {
  console.error("share: " + results.filter((result) => !result.ok).length + " check(s) failed");
  process.exit(1);
}

// ---- The page: the code box, the read, and the second press.
if (!fs.existsSync(page)) {
  console.log("share: the page is missing; run node build-3d.js first");
  process.exit(1);
}

const cdp = require("./cdp.js");
const chrome = cdp.findChrome();
if (!chrome) {
  if (process.env.BOLT_ON_ALLOW_NO_CHROME === "1") {
    console.log("share: " + results.length + " checks without a browser; the page half was skipped, no Chrome (BOLT_ON_ALLOW_NO_CHROME=1)");
    process.exit(0);
  }
  console.error("share: no Chrome or Chromium found; install one or set BOLT_ON_CHROME");
  process.exit(1);
}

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
  await sleep(300);
}

async function main() {
  const browser = await cdp.launch(chrome, ["--window-size=1280,900"]);
  try {
    const tab = await cdp.openPage(browser);
    await tab.send("Page.enable");
    await tab.send("Runtime.enable");
    await open(tab);
    await tab.evaluate("localStorage.clear()");
    await open(tab);

    const current = () => tab.evaluate("window.BoltOnPage.build()", true);

    // ---- Press Share build: the code is in the box, ready to copy by hand.
    const box = await tab.evaluate(
      `(function () {
        document.getElementById("share-build").click();
        var code = document.getElementById("share-code");
        return {
          code: code.value,
          readOnly: code.readOnly,
          rows: code.rows,
          saved: window.BoltOnPage.share().code,
          length: document.getElementById("share-length").textContent,
          status: document.getElementById("share-status").textContent
        };
      })()`,
      true
    );
    check("Share build fills the code box", box.code.length > 20 && box.code === box.saved, box.code.length + " characters");
    check("the code box can be selected by hand", box.readOnly === true, "read only, so a stray key cannot break it");
    check("the code box says how long the code is", box.length.indexOf(String(box.code.length)) === 0, box.length);
    check("the page says the code is ready", /Code made/.test(box.status), box.status);

    // ---- Copy code: the clipboard, or the by-hand line when it is not allowed.
    await tab.evaluate('document.getElementById("share-copy").click()');
    await sleep(200);
    const afterCopy = await tab.evaluate('document.getElementById("share-status").textContent');
    check(
      "Copy code either copies or says to copy by hand",
      /Code copied|copy it by hand/.test(afterCopy),
      afterCopy
    );

    // ---- Read a code: the build is shown, and nothing changes yet.
    const before = await current();
    const pasted = await tab.evaluate(
      `(function () {
        document.getElementById("share-input").value = ${JSON.stringify(fullCode)};
        document.getElementById("share-read").click();
        var preview = document.getElementById("share-preview");
        return {
          shown: !preview.hidden,
          text: preview.textContent,
          load: !document.getElementById("share-load").hidden,
          message: document.getElementById("share-message").textContent
        };
      })()`,
      true
    );
    check("a read code shows before it loads", pasted.shown === true);
    check("the preview names the build", pasted.text.indexOf("Full house") >= 0, pasted.text.slice(0, 60));
    check("the preview lists a price", /build price/.test(pasted.text), pasted.text.slice(0, 120));
    check("the preview lists the stats", /range \d/.test(pasted.text) && /recoil \d/.test(pasted.text));
    check("the preview names the sound", /shot\.suppressed\.2/.test(pasted.text));
    check("the second press is offered", pasted.load === true);
    check("the page says nothing has changed yet", /Nothing has changed yet/.test(pasted.message), pasted.message);
    const untouched = await current();
    assert.deepStrictEqual(untouched, before, "the build changed before the second press");
    check("nothing changes before the second press", true, JSON.stringify(before.items).length + " bytes of parts unchanged");

    // ---- The second press: the build loads.
    const loaded = await tab.evaluate(
      `(function () {
        document.getElementById("share-load").click();
        return {
          message: document.getElementById("share-message").textContent,
          build: window.BoltOnPage.build()
        };
      })()`,
      true
    );
    check("the second press loads the build", /Loaded/.test(loaded.message), loaded.message);
    try {
      sameBuild(full, Object.assign({}, loaded.build, { name: "Full house" }));
      check("the loaded build is the one in the code", true, Object.keys(loaded.build.items).length + " mounts");
    } catch (error) {
      check("the loaded build is the one in the code", false, error.message.split("\n")[0]);
    }

    // ---- The saved build list still works alongside the code.
    const saved = await tab.evaluate(
      `(function () {
        document.getElementById("build-name").value = "From a code";
        document.getElementById("build-save").click();
        var rows = document.querySelectorAll("#build-list .build-row");
        return { rows: rows.length, status: document.getElementById("build-status").textContent };
      })()`,
      true
    );
    check("the saved build list still saves", saved.rows >= starters.builds.length + 1 && /Saved/.test(saved.status), saved.rows + " rows");

    // ---- A damaged code in the page: one sentence, and no change.
    const damaged = await tab.evaluate(
      `(function () {
        var before = JSON.stringify(window.BoltOnPage.build());
        document.getElementById("share-input").value = ${JSON.stringify(fullCode.slice(0, 40))};
        document.getElementById("share-read").click();
        return {
          message: document.getElementById("share-message").textContent,
          shown: !document.getElementById("share-preview").hidden,
          same: JSON.stringify(window.BoltOnPage.build()) === before
        };
      })()`,
      true
    );
    check("a damaged code is refused in one sentence", /damaged or was cut short/
    .test(damaged.message), damaged.message);
    check("a refused code shows no preview", damaged.shown === false);
    check("a refused code changes nothing", damaged.same === true);

    const old = await tab.evaluate(
      `(function () {
        document.getElementById("share-input").value = "B0.abcde." + ${JSON.stringify(fullCode)}.split(".").slice(2).join(".");
        document.getElementById("share-read").click();
        return document.getElementById("share-message").textContent;
      })()`
    );
    check("an old code is refused with its own sentence", /older version/.test(old), old);

    // ---- The two boxes, at a desktop size and a phone size.
    fs.mkdirSync(shotDir, { recursive: true });
    const sizes = [
      { name: "share-1024x768", width: 1024, height: 768, mobile: false },
      { name: "share-390x844", width: 390, height: 844, mobile: true }
    ];
    for (const size of sizes) {
      await tab.send("Emulation.setDeviceMetricsOverride", {
        width: size.width,
        height: size.height,
        deviceScaleFactor: 1,
        mobile: size.mobile,
        screenWidth: size.width,
        screenHeight: size.height
      });
      await tab.send("Emulation.setTouchEmulationEnabled", { enabled: size.mobile, maxTouchPoints: 5 });
      await open(tab);
      const layout = await tab.evaluate(
        `(function () {
          document.querySelector(".share").scrollIntoView({ block: "center" });
          var out = { view: window.innerWidth, wide: document.documentElement.scrollWidth, boxes: [] };
          ["share-code", "share-input"].forEach(function (id) {
            var node = document.getElementById(id);
            var box = node.getBoundingClientRect();
            var style = getComputedStyle(node);
            out.boxes.push({
              id: id,
              w: Math.round(box.width),
              h: Math.round(box.height),
              right: Math.round(box.right),
              font: parseFloat(style.fontSize),
              line: parseFloat(style.lineHeight)
            });
          });
          return out;
        })()`,
        true
      );
      const label = size.width + "x" + size.height;
      check(label + ": the page does not scroll sideways", layout.wide <= layout.view + 1, layout.wide + " of " + layout.view);
      layout.boxes.forEach((box) => {
        check(
          label + ": " + box.id + " is not cramped",
          box.w >= 250 && box.h >= 60 && box.font >= 12 && box.right <= layout.view,
          box.w + "x" + box.h + " px, " + box.font + " px text"
        );
      });
      await sleep(250);
      const shot = await tab.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(shotDir, size.name + ".png"), Buffer.from(shot.data, "base64"));
    }
  } finally {
    try {
      await browser.close();
    } catch (error) {
      // A browser profile that will not go away is not a test failure.
    }
  }

  const pageChecks = results.slice(nodeChecks);
  pageChecks.forEach((result) => {
    console.log("share: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : ""));
  });
  const bad = results.filter((result) => !result.ok).length;
  if (bad) {
    console.error("share: " + bad + " check(s) failed");
    process.exit(1);
  }
  console.log(
    "share: " + results.length + " checks, a full 14-slot build is " + fullCode.length + " characters in a code"
  );
}

main().catch((error) => {
  console.error("share: " + error.message);
  process.exit(1);
});
