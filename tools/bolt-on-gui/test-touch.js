/* Work the attachment screen with a finger, and look at it at three sizes.
 *
 *   node test-touch.js
 *
 * Headless Chrome is told it has a touch screen, then the test sends real touch
 * events: one finger on the gun turns it, two fingers pinch to zoom, a short tap
 * turns nothing, a tap on a mount opens that mount, and a tap on a part row
 * fits the part. A drag on the gun must not scroll the page.
 *
 * The same run writes one picture per size into shots/sizes/ so a person can
 * look at 1024x768, 820x1180 and 390x844.
 *
 * No Chrome is a failure by default; set BOLT_ON_ALLOW_NO_CHROME=1 only for a
 * local machine without a browser.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const cdp = require("./cdp.js");

const page = path.join(__dirname, "bolt-on-3d.html");
const outDir = path.resolve(__dirname, "..", "..", "shots", "sizes");

const SIZES = [
  { name: "tablet-landscape-1024x768", width: 1024, height: 768 },
  { name: "tablet-upright-820x1180", width: 820, height: 1180 },
  { name: "phone-390x844", width: 390, height: 844 }
];

const READY =
  "Boolean(window.BoltOnPage && window.BoltOnPage.ready() && window.BoltOnPage.viewer())";

function sleep(ms) {
  return new Promise((done) => setTimeout(done, ms));
}

async function waitReady(tab, ms) {
  const until = Date.now() + (ms || 30000);
  for (;;) {
    const up = await tab.evaluate(READY);
    if (up) {
      return true;
    }
    if (Date.now() > until) {
      return false;
    }
    await sleep(120);
  }
}

async function viewport(tab, size) {
  await tab.send("Emulation.setDeviceMetricsOverride", {
    width: size.width,
    height: size.height,
    deviceScaleFactor: 1,
    mobile: true,
    screenWidth: size.width,
    screenHeight: size.height
  });
  await tab.send("Emulation.setTouchEmulationEnabled", {
    enabled: true,
    maxTouchPoints: 5
  });
}

async function touch(tab, type, points) {
  await tab.send("Input.dispatchTouchEvent", {
    type: type,
    touchPoints: (points || []).map((point, index) => ({
      x: point.x,
      y: point.y,
      id: index + 1,
      radiusX: 10,
      radiusY: 10,
      force: 1
    }))
  });
}

async function stats(tab) {
  return tab.evaluate("window.BoltOnPage.viewer().stats()", true);
}

async function box(tab, selector) {
  return tab.evaluate(
    "(function () { var el = document.querySelector(" +
      JSON.stringify(selector) +
      "); if (!el) { return null; } var r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height, hidden: el.hidden }; })()",
    true
  );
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
      console.log("touch: skipped, no Chrome or Chromium on this machine (BOLT_ON_ALLOW_NO_CHROME=1)");
      return;
    }
    console.error("touch: no Chrome or Chromium found; install one or set BOLT_ON_CHROME");
    process.exit(1);
  }

  fs.mkdirSync(outDir, { recursive: true });

  const browser = await cdp.launch(chrome, ["--window-size=1024,900"]);
  try {
    const tab = await cdp.openPage(browser);
    await tab.send("Page.enable");
    await tab.send("Runtime.enable");

    // ---- The three sizes: the picture, and the width of the page.
    for (const size of SIZES) {
      await viewport(tab, size);
      await tab.send("Page.navigate", { url: cdp.fileUrl(page) });
      const up = await waitReady(tab);
      check(size.width + "x" + size.height + " loads", up);
      if (!up) {
        continue;
      }
      await sleep(900); // the icons come in on an idle moment

      const layout = await tab.evaluate(
        `(function () {
          var doc = document.documentElement;
          var canvas = document.getElementById("view-canvas");
          var sheet = document.querySelector(".sheet");
          var mounts = document.getElementById("mounts");
          var toggle = document.getElementById("parts-toggle");
          var c = canvas ? canvas.getBoundingClientRect() : null;
          var m = mounts ? mounts.getBoundingClientRect() : null;
          var t = toggle ? toggle.getBoundingClientRect() : null;
          return {
            pageWide: doc.scrollWidth,
            viewWide: window.innerWidth,
            scrollY: window.scrollY,
            canvas: c ? { w: c.width, h: c.height } : null,
            sheetFits: sheet ? sheet.scrollWidth <= sheet.clientWidth + 1 : false,
            mountsOnScreen: m ? m.width > 0 && m.left >= -1 && m.right <= window.innerWidth + 1 : false,
            mountCount: mounts ? mounts.querySelectorAll(".mount").length : 0,
            partsToggle: t ? t.width > 0 : false,
            fontPx: parseFloat(window.getComputedStyle(document.body).fontSize)
          };
        })()`,
        true
      );

      const label = size.width + "x" + size.height;
      check(label + ": nothing scrolls sideways", layout.pageWide <= layout.viewWide + 1, layout.pageWide + " of " + layout.viewWide);
      check(label + ": the gun is on screen", layout.canvas && layout.canvas.h >= 180, layout.canvas ? Math.round(layout.canvas.h) + " px tall" : "no canvas");
      check(label + ": the fourteen mounts are reachable", layout.mountCount === 14 && layout.mountsOnScreen, layout.mountCount);
      check(label + ": the part list has a button", layout.partsToggle);
      check(label + ": the sheet fits", layout.sheetFits);
      check(label + ": the text is readable", layout.fontPx >= 14, layout.fontPx + " px");

      const shot = await tab.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(outDir, size.name + ".png"), Buffer.from(shot.data, "base64"));
    }

    // ---- The finger, at the size of a tablet held upright.
    const size = SIZES[1];
    await viewport(tab, size);
    await tab.send("Page.navigate", { url: cdp.fileUrl(page) });
    if (!(await waitReady(tab))) {
      throw new Error("the page did not come up for the touch test");
    }
    await sleep(400);

    const canvas = await box(tab, "#view-canvas");
    if (!canvas) {
      throw new Error("no canvas to touch");
    }
    const cx = Math.round(canvas.x);
    const cy = Math.round(canvas.y);

    // One finger drags: the gun turns.
    const before = await stats(tab);
    const scrollBefore = await tab.evaluate("window.scrollY");
    await touch(tab, "touchStart", [{ x: cx, y: cy }]);
    for (let i = 1; i <= 6; i += 1) {
      await touch(tab, "touchMove", [{ x: cx + i * 18, y: cy + i * 2 }]);
      await sleep(24);
    }
    await touch(tab, "touchEnd", []);
    await sleep(120);
    const afterDrag = await stats(tab);
    const scrollAfter = await tab.evaluate("window.scrollY");
    check("a finger drag turns the gun", Math.abs(afterDrag.yaw - before.yaw) > 0.05, (afterDrag.yaw - before.yaw).toFixed(3));
    check("a finger drag does not scroll the page", scrollAfter === scrollBefore, scrollBefore + " then " + scrollAfter);

    // A short tap: counted as a tap, not a turn.
    const beforeTap = await stats(tab);
    await touch(tab, "touchStart", [{ x: cx, y: cy }]);
    await sleep(60);
    await touch(tab, "touchEnd", []);
    await sleep(120);
    const afterTap = await stats(tab);
    check("a tap is a tap, not a drag", afterTap.taps === beforeTap.taps + 1, afterTap.taps + " taps");
    check("a tap does not turn the gun", Math.abs(afterTap.yaw - beforeTap.yaw) < 0.001, (afterTap.yaw - beforeTap.yaw).toFixed(4));

    // Two fingers pinch: the gun gets closer.
    const beforePinch = await stats(tab);
    await touch(tab, "touchStart", [
      { x: cx - 40, y: cy },
      { x: cx + 40, y: cy }
    ]);
    for (let i = 1; i <= 6; i += 1) {
      await touch(tab, "touchMove", [
        { x: cx - 40 - i * 12, y: cy },
        { x: cx + 40 + i * 12, y: cy }
      ]);
      await sleep(24);
    }
    await touch(tab, "touchEnd", []);
    await sleep(150);
    const afterPinch = await stats(tab);
    check("two fingers pinch to zoom", Math.abs(afterPinch.zoomLevel - beforePinch.zoomLevel) > 0.02, beforePinch.zoomLevel.toFixed(2) + " then " + afterPinch.zoomLevel.toFixed(2));

    // A tap on a mount opens that mount.
    const mount = await box(tab, '.mount[data-slot="optic"]');
    check("the optic mount is there", mount && mount.w > 0, mount ? Math.round(mount.w) + " px wide" : "none");
    if (mount) {
      await touch(tab, "touchStart", [{ x: Math.round(mount.x), y: Math.round(mount.y) }]);
      await sleep(60);
      await touch(tab, "touchEnd", []);
      await sleep(200);
      const picker = await tab.evaluate(
        "(function () { var p = document.getElementById('picker'); return { open: !p.hidden, title: document.getElementById('picker-title').textContent }; })()",
        true
      );
      check("a tap on a mount opens it", picker.open && /optic/.test(picker.title), picker.title);
    }

    // A tap on a part row fits the part.
    const row = await tab.evaluate(
      `(function () {
        var rows = document.querySelectorAll("#picker-list .pick-row");
        for (var i = 0; i < rows.length; i += 1) {
          var fit = rows[i].querySelector(".pick-fit");
          var main = rows[i].querySelector(".pick-main");
          if (fit && !fit.disabled && main) {
            var r = main.getBoundingClientRect();
            return { x: r.left + r.width / 2, y: r.top + r.height / 2, id: fit.getAttribute("data-id") };
          }
        }
        return null;
      })()`,
      true
    );
    check("the list offers a part", row, row ? row.id : "");
    if (row) {
      const beforeFit = await stats(tab);
      await touch(tab, "touchStart", [{ x: Math.round(row.x), y: Math.round(row.y) }]);
      await sleep(60);
      await touch(tab, "touchEnd", []);
      await sleep(700);
      const afterFit = await stats(tab);
      const closed = await tab.evaluate("document.getElementById('picker').hidden");
      check("a tap on a part row fits it", afterFit.fitted > beforeFit.fitted, beforeFit.fitted + " then " + afterFit.fitted);
      check("the list closes after the tap", closed);
    }

    // A tap on Parts: the part list slides up from the bottom over the gun.
    const toggle = await box(tab, "#parts-toggle");
    check("the Parts button is there", toggle && toggle.w > 0);
    if (toggle) {
      await touch(tab, "touchStart", [{ x: Math.round(toggle.x), y: Math.round(toggle.y) }]);
      await sleep(60);
      await touch(tab, "touchEnd", []);
      await sleep(400);
      const drawer = await tab.evaluate(
        `(function () {
          var p = document.getElementById("parts-panel");
          var r = p.getBoundingClientRect();
          var close = document.getElementById("parts-close");
          var c = close.getBoundingClientRect();
          return {
            open: p.classList.contains("open"),
            top: Math.round(r.top), h: Math.round(r.height),
            wide: Math.round(r.width), screen: window.innerWidth,
            closeVisible: c.width > 0 && c.height > 0,
            onScreen: r.top < window.innerHeight && r.bottom <= window.innerHeight + 1
          };
        })()`,
        true
      );
      check(
        "the part list slides up from the bottom",
        drawer.open && drawer.top > 100 && drawer.h > 200 && drawer.onScreen,
        "top " + drawer.top + ", " + drawer.h + " px tall"
      );
      check("the drawer fits the width", drawer.wide <= drawer.screen + 1, drawer.wide + " of " + drawer.screen);
      check("the drawer has a close button", drawer.closeVisible);
      const shot = await tab.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(outDir, "tablet-upright-820x1180-parts.png"), Buffer.from(shot.data, "base64"));

      const close = await box(tab, "#parts-close");
      if (close) {
        await touch(tab, "touchStart", [{ x: Math.round(close.x), y: Math.round(close.y) }]);
        await sleep(60);
        await touch(tab, "touchEnd", []);
        await sleep(400);
        const shut = await tab.evaluate("!document.getElementById('parts-panel').classList.contains('open')");
        check("a tap on Close puts the drawer away", shut);
      }
    }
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
      "touch: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : "")
    );
  }
  if (bad) {
    console.error("touch: " + bad + " check(s) failed");
    process.exit(1);
  }
  console.log("touch: " + results.length + " checks, finger input and three sizes; pictures in shots/sizes/");
}

main().catch((error) => {
  console.error("touch: " + error.message);
  process.exit(1);
});
