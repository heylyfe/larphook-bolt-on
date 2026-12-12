/* The shape of the twelve shot clips, measured from the files.
 *
 *   node tools/bolt-on-gui/test-sound-bands.js
 *
 * A gunshot that is only a low thump sounds fake, and nothing in the other
 * tests can see that. This test reads each of the twelve WAV files in
 * assets/sounds/ and measures it the same way the target numbers were measured
 * (tools/measure_sounds.py does the same in Python):
 *
 *   - the energy share of four bands inside a 1024-sample window at the shot:
 *     20-200 Hz, 200-1000 Hz, 1-4 kHz, 4 kHz and up;
 *   - the centroid: the mean frequency of that window, in Hz;
 *   - the decay to -20 dB: the time from the shot until the envelope falls
 *     20 dB below its peak;
 *   - one hit only: no second hit after 90 ms.
 *
 * The windows come from two recordings of a real sidearm that Nate supplied.
 * docs/SOUNDS.md has the table. The recordings are not in this repository and
 * no part of them is in the build: the clips are synthesised by
 * tools/make_sounds.py. This test holds them to the shape of a real shot, so
 * the sound cannot drift back to thump-only.
 *
 * MARGIN. A clip is allowed to sit this far outside a window, because the
 * three variants of a case move the pitch by up to 5%:
 *
 *   share: +- 0.03     centroid: +- 100 Hz     decay: +- 40 ms
 *
 * It runs without Chrome and without a network.
 */

"use strict";

const fs = require("fs");
const path = require("path");

const dir = path.resolve(__dirname, "..", "..", "assets", "sounds");

// The window the target numbers were measured in.
const WINDOW = 1024;

// The windows, from the recordings Nate supplied.
const WINDOWS = {
  low: [0.1, 0.41],
  mid: [0.22, 0.55],
  high: [0.16, 0.3],
  top: [0.05, 0.11],
  centroid: [1000, 1600],
  decay: [0.2, 0.7],
};

const MARGIN = { share: 0.03, centroid: 100, decay: 0.04 };

// Before the twelve clips can be checked, every case must differ from the
// others in the way the parts differ: this is what makes the four parts sound
// like four parts and not four copies of one clip.
const MIN_GAP = { centroid: 40 };

function readWav(file) {
  const data = fs.readFileSync(file);
  if (data.toString("latin1", 0, 4) !== "RIFF" || data.toString("latin1", 8, 12) !== "WAVE") {
    throw new Error(`${path.basename(file)}: not a WAV file`);
  }
  let at = 12;
  let format = null;
  while (at + 8 <= data.length) {
    const id = data.toString("latin1", at, at + 4);
    const size = data.readUInt32LE(at + 4);
    const body = at + 8;
    if (id === "fmt ") {
      format = {
        channels: data.readUInt16LE(body + 2),
        rate: data.readUInt32LE(body + 4),
        bits: data.readUInt16LE(body + 14),
      };
    } else if (id === "data") {
      if (!format) {
        throw new Error(`${path.basename(file)}: data before fmt`);
      }
      const frames = Math.floor(size / (2 * format.channels));
      const samples = new Float64Array(frames);
      for (let i = 0; i < frames; i += 1) {
        let sum = 0;
        for (let channel = 0; channel < format.channels; channel += 1) {
          sum += data.readInt16LE(body + i * 2 * format.channels + channel * 2);
        }
        samples[i] = sum / format.channels / 32768;
      }
      return { rate: format.rate, samples };
    }
    at = body + size + (size % 2);
  }
  throw new Error(`${path.basename(file)}: no data chunk`);
}

/// The first sample within 40 dB of the peak: where the shot starts.
function onset(samples) {
  let peak = 0;
  for (const value of samples) {
    peak = Math.max(peak, Math.abs(value));
  }
  peak = peak || 1;
  for (let i = 0; i < samples.length; i += 1) {
    if (Math.abs(samples[i]) >= peak * 0.05) {
      return i;
    }
  }
  return 0;
}

/// A radix-2 FFT in place. The window is a power of two, so this is enough.
function fft(real, imag) {
  const size = real.length;
  for (let i = 1, j = 0; i < size; i += 1) {
    let bit = size >> 1;
    for (; j & bit; bit >>= 1) {
      j ^= bit;
    }
    j ^= bit;
    if (i < j) {
      [real[i], real[j]] = [real[j], real[i]];
      [imag[i], imag[j]] = [imag[j], imag[i]];
    }
  }
  for (let length = 2; length <= size; length *= 2) {
    const step = (-2 * Math.PI) / length;
    const half = length / 2;
    for (let start = 0; start < size; start += length) {
      for (let k = 0; k < half; k += 1) {
        const angle = step * k;
        const wr = Math.cos(angle);
        const wi = Math.sin(angle);
        const a = start + k;
        const b = a + half;
        const tr = real[b] * wr - imag[b] * wi;
        const ti = real[b] * wi + imag[b] * wr;
        real[b] = real[a] - tr;
        imag[b] = imag[a] - ti;
        real[a] += tr;
        imag[a] += ti;
      }
    }
  }
}

/// The shares, the centroid and the decay of one clip.
function measure(clip) {
  const { samples, rate } = clip;
  const start = onset(samples);

  // A Hann-windowed 1024-sample slice that starts at the shot.
  const real = new Float64Array(WINDOW);
  const imag = new Float64Array(WINDOW);
  for (let i = 0; i < WINDOW; i += 1) {
    const value = start + i < samples.length ? samples[start + i] : 0;
    real[i] = value * (0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (WINDOW - 1)));
  }
  fft(real, imag);
  const half = WINDOW / 2;
  const power = new Float64Array(half + 1);
  let total = 0;
  for (let i = 1; i <= half; i += 1) {
    power[i] = real[i] * real[i] + imag[i] * imag[i];
    total += power[i];
  }
  const width = rate / WINDOW;
  const share = (low, high) => {
    const bottom = Math.max(1, Math.ceil(low / width));
    const top = high === null ? half : Math.min(half, Math.floor(high / width));
    let sum = 0;
    for (let i = bottom; i <= top; i += 1) {
      sum += power[i];
    }
    return total ? sum / total : 0;
  };
  let centroid = 0;
  for (let i = 0; i <= half; i += 1) {
    centroid += i * width * power[i];
  }
  centroid = total ? centroid / total : 0;

  // The envelope: the largest sample in each 5 ms block.
  const block = Math.max(1, Math.round(rate * 0.005));
  const envelope = [];
  for (let at = 0; at + block <= samples.length; at += block) {
    let peak = 0;
    for (let i = at; i < at + block; i += 1) {
      peak = Math.max(peak, Math.abs(samples[i]));
    }
    envelope.push(peak);
  }
  const top = Math.max(...envelope) || 1;
  const gate = top * 0.1;
  let decay = envelope.length * 0.005;
  for (let i = 0; i < envelope.length; i += 1) {
    if (envelope[i] <= gate) {
      decay = i * 0.005;
      break;
    }
  }

  // A second hit: after 90 ms, the level comes back up by 6 dB or more over
  // 30 ms. Over 30 ms the ripples of a noisy tail average out, so a rise that
  // big is a second copy of the shot and not the room. A shot is one hit and
  // then a tail that falls.
  let second = false;
  const from = Math.round(0.09 / 0.005);
  const span = 6;
  for (let i = from; i + span < envelope.length; i += 1) {
    if (envelope[i] > top * 0.25 && envelope[i + span] > envelope[i] * 2) {
      second = true;
      break;
    }
  }

  return {
    shares: [share(20, 200), share(200, 1000), share(1000, 4000), share(4000, null)],
    centroid,
    decay,
    second,
  };
}

function inside(value, [low, high], margin) {
  return value >= low - margin && value <= high + margin;
}

function band(share, window, margin) {
  return inside(share, window, margin);
}

function main() {
  const index = JSON.parse(fs.readFileSync(path.join(dir, "index.json"), "utf8"));
  const results = [];
  const check = (name, ok, detail) => {
    results.push({ name, ok: Boolean(ok), detail: detail === undefined ? "" : String(detail) });
  };

  check("the index lists twelve clips", index.sounds.length === 12, index.sounds.length);

  const rows = [];
  for (const entry of index.sounds) {
    const clip = readWav(path.join(dir, entry.file));
    const row = measure(clip);
    row.id = entry.id;
    row.case = entry.id.split(".").slice(0, 2).join(".");
    row.rate = clip.rate;
    rows.push(row);

    const name = entry.id;
    const [low, mid, high, top] = row.shares;
    check(
      `${name}: a body, not a thump`,
      band(low, WINDOWS.low, MARGIN.share) &&
        band(mid, WINDOWS.mid, MARGIN.share) &&
        band(high, WINDOWS.high, MARGIN.share) &&
        band(top, WINDOWS.top, MARGIN.share),
      `${low.toFixed(3)} ${mid.toFixed(3)} ${high.toFixed(3)} ${top.toFixed(3)}`
    );
    check(
      `${name}: the centroid is 1000-1600 Hz`,
      band(row.centroid, WINDOWS.centroid, MARGIN.centroid),
      `${Math.round(row.centroid)} Hz`
    );
    check(
      `${name}: the decay to -20 dB is 200-700 ms`,
      band(row.decay, WINDOWS.decay, MARGIN.decay),
      `${Math.round(row.decay * 1000)} ms`
    );
    check(`${name}: one hit, then a tail`, row.second === false);
    check(`${name}: 44.1 kHz, so the crack has its top`, row.rate >= 32000, `${row.rate} Hz`);
  }

  // The four cases must still sound like four cases: their centroids and their
  // tails are not one number repeated. Suppressed is the darkest, compensated
  // the brightest, and suppressed rings on longer than compensated.
  const byCase = {};
  for (const row of rows) {
    byCase[row.case] = byCase[row.case] || [];
    byCase[row.case].push(row);
  }
  const mean = (list, key) => list.reduce((sum, row) => sum + row[key], 0) / list.length;
  const plain = byCase["shot.plain"];
  const suppressed = byCase["shot.suppressed"];
  const compensated = byCase["shot.compensated"];
  const longBarrel = byCase["shot.long-barrel"];
  check(
    "the four cases exist, three variants each",
    plain && suppressed && compensated && longBarrel &&
      [plain, suppressed, compensated, longBarrel].every((list) => list.length === 3),
    Object.keys(byCase).join(" ")
  );
  check(
    "suppressed is darker than plain",
    mean(suppressed, "centroid") + MIN_GAP.centroid < mean(plain, "centroid"),
    `${Math.round(mean(suppressed, "centroid"))} vs ${Math.round(mean(plain, "centroid"))} Hz`
  );
  check(
    "compensated is brighter than plain",
    mean(compensated, "centroid") > mean(plain, "centroid") + MIN_GAP.centroid,
    `${Math.round(mean(compensated, "centroid"))} vs ${Math.round(mean(plain, "centroid"))} Hz`
  );
  check(
    "suppressed rings on longer than compensated",
    mean(suppressed, "decay") > mean(compensated, "decay"),
    `${Math.round(mean(suppressed, "decay") * 1000)} vs ${Math.round(mean(compensated, "decay") * 1000)} ms`
  );
  const meanLow = (list) => list.reduce((sum, row) => sum + row.shares[0], 0) / list.length;
  check(
    "long barrel has more body than compensated",
    meanLow(longBarrel) > meanLow(compensated),
    `${meanLow(longBarrel).toFixed(3)} vs ${meanLow(compensated).toFixed(3)}`
  );

  // The table, so a run shows the numbers and not only pass or fail.
  console.log("bands: id                    20-200 200-1k  1-4k   4k+  centroid  decay");
  for (const row of rows) {
    console.log(
      "bands: " +
        row.id.padEnd(23) +
        row.shares.map((value) => value.toFixed(3).padStart(6)).join(" ") +
        "  " +
        String(Math.round(row.centroid)).padStart(5) +
        " Hz " +
        String(Math.round(row.decay * 1000)).padStart(4) +
        " ms"
    );
  }

  let bad = 0;
  for (const result of results) {
    if (!result.ok) {
      bad += 1;
    }
    console.log("bands: " + (result.ok ? "ok   " : "FAIL ") + result.name + (result.detail ? " (" + result.detail + ")" : ""));
  }
  if (bad) {
    console.error("bands: " + bad + " check(s) failed");
    process.exit(1);
  }
  console.log("bands: " + results.length + " checks over the twelve clips");
}

main();
