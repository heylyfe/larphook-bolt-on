/* The shot sounds: the twelve clips, packed small, in one block.
 *
 * A browser refuses to fetch a local folder from file://, so the clips travel
 * inside the page like the models do. The twelve WAVs are 776 KB as they ship,
 * which is too heavy for a page that must stay quick: each clip is mixed to
 * one channel at 22,050 Hz, cut to half a second with a short fade, and the
 * whole set is gzipped into one block that is unpacked only when a sound is
 * first played.
 *
 *   const sounds = require("./sounds.js");
 *   sounds.load();      // the twelve clips, as the mod ships them
 *   sounds.block();     // the packed block: gzip bytes, base64 text
 *   sounds.inject(html) // the block, in a page
 *
 * The numbers the page shows, and the tests check, come from `summary()`.
 */

"use strict";

const fs = require("node:fs");
const path = require("node:path");
const zlib = require("node:zlib");

const root = path.resolve(__dirname, "..", "..");
const dir = path.join(root, "assets", "sounds");

// 0.40 s is enough for a gunshot and keeps twelve clips small. The last
// 60 ms fade out, so a cut clip does not end with a click.
//
// 16,000 samples a second, not 22,050: a gunshot has almost nothing above
// 7 kHz, and the cut saves 69 KB in the page. The peak stays within 0.04 of the
// old clip and the level within 0.7 dB, so it sounds the same; `docs/LOADING.md`
// has the numbers.
// `BOLT_ON_FULL=1` builds the old rate, so a picture of the page with the old
// clips can be put beside a picture of the small one.
const RATE = process.env.BOLT_ON_FULL === "1" ? 22050 : 15000;
const MAX_SECONDS = 0.4;
const FADE_SECONDS = 0.06;

/// One WAV file: mono, 16-bit, as the mod ships them.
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
      if (format.bits !== 16) {
        throw new Error(`${path.basename(file)}: expected 16-bit samples`);
      }
      const frames = Math.floor(size / (2 * format.channels));
      const samples = new Float32Array(frames);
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

/// Mix to one channel at RATE, cut to MAX_SECONDS, fade the end.
function compact(clip) {
  const outLength = Math.min(
    Math.round(clip.samples.length * (RATE / clip.rate)),
    Math.round(MAX_SECONDS * RATE),
  );
  const out = new Float32Array(outLength);
  const step = clip.rate / RATE;
  for (let i = 0; i < outLength; i += 1) {
    const at = i * step;
    const left = Math.floor(at);
    const right = Math.min(left + 1, clip.samples.length - 1);
    const mix = at - left;
    out[i] = clip.samples[left] * (1 - mix) + clip.samples[right] * mix;
  }
  const fade = Math.max(1, Math.round(FADE_SECONDS * RATE));
  for (let i = 0; i < fade && i < outLength; i += 1) {
    out[outLength - 1 - i] *= i / fade;
  }
  return out;
}

/// A WAV file around 22,050 mono 16-bit samples: what the page decodes.
function wavBytes(samples) {
  const dataBytes = samples.length * 2;
  const out = Buffer.alloc(44 + dataBytes);
  out.write("RIFF", 0, "latin1");
  out.writeUInt32LE(36 + dataBytes, 4);
  out.write("WAVE", 8, "latin1");
  out.write("fmt ", 12, "latin1");
  out.writeUInt32LE(16, 16);
  out.writeUInt16LE(1, 20);
  out.writeUInt16LE(1, 22);
  out.writeUInt32LE(RATE, 24);
  out.writeUInt32LE(RATE * 2, 28);
  out.writeUInt16LE(2, 32);
  out.writeUInt16LE(16, 34);
  out.write("data", 36, "latin1");
  out.writeUInt32LE(dataBytes, 40);
  for (let i = 0; i < samples.length; i += 1) {
    const value = Math.max(-1, Math.min(1, samples[i]));
    out.writeInt16LE(Math.round(value * 32767), 44 + i * 2);
  }
  return out;
}

let loaded = null;

/// The twelve clips, in the order of the mod's index.
function load() {
  if (loaded) {
    return loaded;
  }
  const index = JSON.parse(fs.readFileSync(path.join(dir, "index.json"), "utf8"));
  const clips = index.sounds.map((entry) => {
    const source = fs.readFileSync(path.join(dir, entry.file));
    const packed = wavBytes(compact(readWav(path.join(dir, entry.file))));
    return {
      id: entry.id,
      use: entry.use,
      seconds: entry.seconds,
      sourceBytes: source.length,
      bytes: packed.length,
      wav: packed.toString("base64"),
    };
  });
  const raw = Buffer.concat(clips.map((clip) => Buffer.from(clip.wav, "base64")));
  const gz = zlib.gzipSync(raw, { level: 9 });
  loaded = {
    clips,
    index,
    rawBytes: raw.length,
    sourceBytes: clips.reduce((sum, clip) => sum + clip.sourceBytes, 0),
    packBytes: gz.length,
    b64: gz.toString("base64"),
    raw,
  };
  return loaded;
}

/// The list the page needs before it decodes anything: id, use, and the byte
/// count of each clip inside the one packed block.
function list() {
  const data = load();
  let at = 0;
  return data.clips.map((clip) => {
    const entry = {
      id: clip.id,
      use: clip.use,
      at,
      bytes: clip.bytes,
      seconds: Math.round((clip.bytes - 44) / 2 / RATE * 100) / 100,
    };
    at += clip.bytes;
    return entry;
  });
}

/// The one block: the twelve WAVs, one after another, gzipped and base64.
function block() {
  return load().b64;
}

/// The block and its list, in the page.
function inject(html) {
  const marker = "</main>";
  if (html.indexOf(marker) === -1) {
    throw new Error("the page has no main to put the sound block after");
  }
  const tags =
    `<script type="application/json" id="sound-index">${JSON.stringify(list())}</script>\n` +
    `<script type="application/json" id="sound-block" data-pack="gzip">${block()}</script>`;
  return html.replace(marker, () => `${marker}\n${tags}`);
}

function summary() {
  const data = load();
  return {
    clips: data.clips.length,
    sourceBytes: data.sourceBytes,
    rawBytes: data.rawBytes,
    packBytes: data.packBytes,
    blockBytes: block().length,
    rate: RATE,
    maxSeconds: MAX_SECONDS,
  };
}

if (require.main === module) {
  const s = summary();
  console.log(
    `sounds: ${s.clips} clips, ${s.sourceBytes} bytes as shipped, ` +
      `${s.rawBytes} bytes at ${s.rate} Hz and ${s.maxSeconds} s, ` +
      `packed to ${s.packBytes} bytes, ${s.blockBytes} bytes in the page`,
  );
}

module.exports = { load, block, list, inject, summary, RATE, MAX_SECONDS };
