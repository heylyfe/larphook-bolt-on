/* The probe the loading test puts into the page before it starts.
 *
 * It only reads: it asks a few questions on every frame and writes the time it
 * first sees a yes. The same probe runs against the old build and the new one,
 * so the two sets of numbers mean the same thing.
 *
 *   paint    the browser has painted the page for the first time
 *   list     the fourteen mount rows are in the page, so the list can be clicked
 *   gun      the canvas has gun pixels on it, not just the dark studio
 *   icons    the part sheet is in CSS and the browser has decoded it
 *   usable   the list and the gun are both there: the screen can be worked in
 *   free     the main thread is free again after a long stretch of work
 */

"use strict";

module.exports = String.raw`
(function () {
  var probe = {
    start: Math.round(performance.now() * 10) / 10,
    paint: undefined,
    list: undefined,
    gun: undefined,
    icons: undefined,
    usable: undefined,
    free: undefined,
    done: false
  };
  window.__probe = probe;

  var gl = null;
  var sheet = null;
  var sheetDecoded = false;

  // A plain timer, not a frame, so a still page still reports its marks: a
  // headless page that draws nothing stops sending animation frames.
  function frame(fn) {
    setTimeout(fn, 12);
  }

  // The first paint the browser reports, whatever it contains.
  if (window.PerformanceObserver) {
    try {
      new PerformanceObserver(function (list) {
        list.getEntries().forEach(function (entry) {
          if (entry.name === "first-paint" && probe.paint === undefined) {
            probe.paint = Math.round(entry.startTime * 10) / 10;
          }
        });
      }).observe({ type: "paint", buffered: true });
    } catch (error) {
      /* An older browser without paint timing: the mark stays empty. */
    }
  }

  function rows() {
    return document.querySelectorAll("#slots .slot").length;
  }

  // The gun is the first thing the viewer draws with indices; the backdrop and
  // the shadow are drawn without them. So the first indexed draw is the moment
  // gun geometry reaches the canvas, and no pixel read is needed.
  var gunAt = null;
  ["WebGLRenderingContext", "WebGL2RenderingContext"].forEach(function (name) {
    var type = window[name];
    if (!type || !type.prototype || !type.prototype.drawElements) {
      return;
    }
    var original = type.prototype.drawElements;
    type.prototype.drawElements = function (mode, count) {
      if (gunAt === null && count > 0) {
        gunAt = Math.round(performance.now() * 10) / 10;
      }
      return original.apply(this, arguments);
    };
  });

  // The sheet counts as ready when CSS holds it and the browser has decoded the
  // picture. A row without a fitted part has no picture to wait for, so this is
  // the honest end of that stage.
  function iconsReady() {
    if (sheetDecoded) {
      return true;
    }
    var value =
      window.getComputedStyle(document.documentElement).getPropertyValue("--icon-sheet") || "";
    if (!value.trim()) {
      return false;
    }
    if (!sheet) {
      sheet = value.trim().replace(/^url\(["']?/, "").replace(/["']?\)$/, "");
      var image = new Image();
      image.onload = function () {
        sheetDecoded = true;
      };
      image.src = sheet;
    }
    return false;
  }

  function tick() {
    if (probe.list === undefined && rows() >= 14) {
      probe.list = Math.round(performance.now() * 10) / 10;
    }
    if (probe.gun === undefined && gunAt !== null) {
      probe.gun = gunAt;
    }
    if (probe.icons === undefined && iconsReady()) {
      probe.icons = Math.round(performance.now() * 10) / 10;
    }
    if (probe.paint === undefined) {
      var entries = window.performance.getEntriesByType
        ? window.performance.getEntriesByType("paint")
        : [];
      entries.forEach(function (entry) {
        if (entry.name === "first-paint" && probe.paint === undefined) {
          probe.paint = Math.round(entry.startTime * 10) / 10;
        }
      });
    }
    if (probe.usable === undefined && probe.list !== undefined && probe.gun !== undefined) {
      probe.usable = Math.round(performance.now() * 10) / 10;
    }
    if (!probe.done) {
      frame(tick);
    }
  }

  // The browser reports a long task when one piece of work holds the thread for
  // more than 50 ms. The page is free again 200 ms after the last one, which is
  // the end of the block of work it did before it was usable.
  var lastLong = null;
  if (window.PerformanceObserver) {
    try {
      new PerformanceObserver(function (list) {
        list.getEntries().forEach(function (entry) {
          lastLong = entry.startTime + entry.duration;
        });
      }).observe({ type: "longtask", buffered: true });
    } catch (error) {
      /* No long task timing: the mark stays empty. */
    }
  }

  function checkFree() {
    if (probe.free === undefined && lastLong !== null && performance.now() - lastLong > 200) {
      probe.free = Math.round(lastLong * 10) / 10;
    }
  }

  frame(tick);
  setInterval(checkFree, 100);
  setTimeout(function () {
    probe.done = true;
  }, 8000);
})();
`;
