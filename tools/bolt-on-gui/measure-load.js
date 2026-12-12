/* Time the built page from the first byte to the first usable screen.
 *
 * Opens the page from disk in a headless Chrome, slows the processor down to
 * stand in for a tablet, and reads back the marks the probe in load-probe.js
 * takes. Run it on each build you want to compare, with the same flags:
 *
 *   node measure-load.js                       # bolt-on-3d.html, 5 runs
 *   node measure-load.js /tmp/before-3d.html   # another build, same conditions
 *   node measure-load.js --runs 7 --throttle 4 file.html
 *
 * The numbers are milliseconds from the start of the page. The middle run is
 * the median, so one slow start does not change the story.
 */

"use strict";

const cdp = require("./cdp.js");
const probe = require("./load-probe.js");

const STAGES = [
  ["paint", "first paint"],
  ["list", "part list drawn"],
  ["gun", "gun drawn"],
  ["icons", "icon sheet ready"],
  ["usable", "usable"],
  ["free", "main thread free"]
];

function sleep(ms) {
  return new Promise((done) => setTimeout(done, ms));
}

function median(values) {
  const list = values.filter((value) => typeof value === "number").sort((a, b) => a - b);
  if (!list.length) {
    return null;
  }
  const middle = Math.floor(list.length / 2);
  return list.length % 2 ? list[middle] : Math.round((list[middle - 1] + list[middle]) / 2);
}

async function waitForMarks(page, limitMs) {
  const until = Date.now() + limitMs;
  while (Date.now() < until) {
    const text = await page.evaluate(
      "window.__probe && window.__probe.done ? JSON.stringify(window.__probe) : ''"
    );
    if (text) {
      return JSON.parse(text);
    }
    await sleep(120);
  }
  throw new Error("the page did not finish loading in time");
}

async function measure(chromePath, file, runs, throttle) {
  const browser = await cdp.launch(chromePath, ["--window-size=1280,900"]);
  try {
    const page = await cdp.openPage(browser);
    await page.send("Page.enable");
    await page.send("Runtime.enable");
    await page.send("Page.addScriptToEvaluateOnNewDocument", { source: probe });
    await page.send("Emulation.setCPUThrottlingRate", { rate: throttle });

    const samples = [];
    for (let run = 0; run < runs; run += 1) {
      await page.send("Page.navigate", { url: "about:blank" });
      await sleep(150);
      await page.send("Page.navigate", { url: cdp.fileUrl(file) });
      samples.push(await waitForMarks(page, 30000));
    }
    page.close();
    return samples;
  } finally {
    await browser.close();
  }
}

async function main() {
  const args = process.argv.slice(2);
  const files = [];
  let runs = 5;
  let throttle = 4;
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--runs") {
      runs = Number(args[i + 1]);
      i += 1;
    } else if (args[i] === "--throttle") {
      throttle = Number(args[i + 1]);
      i += 1;
    } else {
      files.push(args[i]);
    }
  }
  if (!files.length) {
    files.push("bolt-on-3d.html");
  }

  const chrome = cdp.findChrome();
  if (!chrome) {
    console.error("no Chrome or Chromium found; set BOLT_ON_CHROME to the browser binary");
    process.exit(1);
  }

  console.log(
    "chrome: " + chrome + "\ncpu: " + throttle + "x slower, " + runs + " runs, median"
  );

  for (const file of files) {
    const samples = await measure(chrome, file, runs, throttle);
    console.log("\n" + file);
    for (const [key, label] of STAGES) {
      const value = median(samples.map((sample) => sample[key]));
      console.log(
        "  " + label.padEnd(18) + (value === null ? "did not happen" : value + " ms")
      );
    }
    if (process.env.BOLT_ON_SAMPLES) {
      samples.forEach((sample, index) => {
        console.log(
          "  run " +
            (index + 1) +
            ": paint " +
            sample.paint +
            ", list " +
            sample.list +
            ", gun " +
            sample.gun +
            ", usable " +
            sample.usable +
            ", free " +
            sample.free
        );
      });
    }
  }
}

main().catch((error) => {
  console.error(error.message);
  process.exit(1);
});
