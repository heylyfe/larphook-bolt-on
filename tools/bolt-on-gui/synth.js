/* The shot synth: one gunshot made from a handful of numbers.
 *
 * This is tools/make_sounds.py's recipe, ported to one pure function that the
 * page and the Node tests both run. A shot is five layers added together, each
 * with its own envelope:
 *
 *   roar   20-200 Hz noise, with a sine under it that falls in pitch
 *   body   200-1000 Hz noise, just after the crack
 *   crack  1-4 kHz noise, gone in a few milliseconds
 *   ring   4 kHz and up, the top of the crack
 *   tail   the room: noise with the gun's own band balance, falling slowly
 *
 * What changes from gun to gun is the target, not the recipe: the four band
 * shares, the centroid and the decay to -20 dB that were measured for that gun
 * (assets/guns/guns.json). render() builds the five layers once, then sets the
 * layer levels and the tail's fall in a few passes, measuring each pass the
 * same way the gun was measured (a 1024-sample Hann window at the shot, and a
 * 5 ms block envelope), until the clip sits on its target.
 *
 * Every random number comes from a seed, so one gun, case and take gives the
 * same samples in Node and in any browser. Nothing here touches the DOM or an
 * AudioContext: app.js wraps the samples in a buffer; the tests measure them.
 *
 *   var clip = BoltOnSynth.render(target, take);   // { samples, rate, measured }
 *   BoltOnSynth.measure(clip.samples, clip.rate);  // { shares, centroid, decay, second }
 */

(function (root) {
  "use strict";

  var RATE = 44100;
  // The window the targets were measured in: 1024 samples at 44.1 kHz.
  var WINDOW = 1024;
  var BLOCK_SECONDS = 0.005;
  var BANDS = [
    [20, 200],
    [200, 1000],
    [1000, 4000],
    [4000, null]
  ];
  // Where each layer's noise sits, a little inside the measured bands so the
  // envelope's spread does not spill across an edge. The fourth band's top is
  // set from the gun's centroid.
  var LAYER_EDGES = [
    [30, 160],
    [220, 950],
    [1100, 3800],
    [4300, 0]
  ];
  var LAYER_MEANS = [95, 585, 2450];
  var TAKES = [
    { pitch: 1.0 },
    { pitch: 1.05 },
    { pitch: 0.95 }
  ];
  var PASSES = 12;
  var DRAWS = 6;
  var GOOD_ENOUGH = 0.5;

  // ---- Seeded numbers

  /// FNV-1a: a string to a 32-bit seed.
  function hash(text) {
    var value = 0x811c9dc5;
    for (var i = 0; i < text.length; i += 1) {
      value ^= text.charCodeAt(i);
      value = Math.imul(value, 0x01000193) >>> 0;
    }
    return value >>> 0;
  }

  /// mulberry32: small, fast and the same on every engine.
  function random(seed) {
    var state = seed >>> 0;
    return function () {
      state = (state + 0x6d2b79f5) >>> 0;
      var t = state;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  // ---- FFT

  /// A radix-2 FFT in place. Every size used here is a power of two.
  function fft(real, imag) {
    var size = real.length;
    for (var i = 1, j = 0; i < size; i += 1) {
      var bit = size >> 1;
      for (; j & bit; bit >>= 1) {
        j ^= bit;
      }
      j ^= bit;
      if (i < j) {
        var tr = real[i];
        real[i] = real[j];
        real[j] = tr;
        var ti = imag[i];
        imag[i] = imag[j];
        imag[j] = ti;
      }
    }
    for (var length = 2; length <= size; length *= 2) {
      var step = (-2 * Math.PI) / length;
      var half = length / 2;
      for (var start = 0; start < size; start += length) {
        for (var k = 0; k < half; k += 1) {
          var angle = step * k;
          var wr = Math.cos(angle);
          var wi = Math.sin(angle);
          var a = start + k;
          var b = a + half;
          var xr = real[b] * wr - imag[b] * wi;
          var xi = real[b] * wi + imag[b] * wr;
          real[b] = real[a] - xr;
          imag[b] = imag[a] - xi;
          real[a] += xr;
          imag[a] += xi;
        }
      }
    }
  }

  function nextPower(count) {
    var size = 1;
    while (size < count) {
      size *= 2;
    }
    return size;
  }

  /// Noise with every bin between two corners at one level and a random
  /// phase, and nothing outside them: a band with hard edges, scaled to an RMS
  /// of one over the first `length` samples.
  function bandNoise(length, low, high, rate, next) {
    var size = nextPower(length);
    var real = new Float64Array(size);
    var imag = new Float64Array(size);
    var width = rate / size;
    var first = Math.max(1, Math.ceil(low / width));
    var last = Math.min(size / 2 - 1, Math.floor(high / width));
    for (var k = first; k <= last; k += 1) {
      var phase = 2 * Math.PI * next();
      real[k] = Math.cos(phase);
      imag[k] = Math.sin(phase);
      real[size - k] = real[k];
      imag[size - k] = -imag[k];
    }
    // The inverse transform, as the forward one of the conjugate.
    for (var i = 0; i < size; i += 1) {
      imag[i] = -imag[i];
    }
    fft(real, imag);
    var out = new Float64Array(length);
    var sum = 0;
    for (var n = 0; n < length; n += 1) {
      out[n] = real[n];
      sum += out[n] * out[n];
    }
    var rms = Math.sqrt(sum / length) || 1;
    for (var m = 0; m < length; m += 1) {
      out[m] /= rms;
    }
    return out;
  }

  // ---- Measure: the same numbers the guns were measured with

  /// Band shares and centroid of a 1024-sample Hann window that starts at the
  /// shot (the first sample at 5% of the peak), and the decay to -20 dB from a
  /// 5 ms block envelope: the first block after the loudest one that is at or
  /// under a tenth of it, timed from the shot. `second` is a second hit: after
  /// 90 ms the level comes back up by 6 dB over 30 ms.
  function measure(samples, rate) {
    rate = rate || RATE;
    var peak = 0;
    for (var i = 0; i < samples.length; i += 1) {
      peak = Math.max(peak, Math.abs(samples[i]));
    }
    peak = peak || 1;
    var start = 0;
    for (var s = 0; s < samples.length; s += 1) {
      if (Math.abs(samples[s]) >= peak * 0.05) {
        start = s;
        break;
      }
    }
    var real = new Float64Array(WINDOW);
    var imag = new Float64Array(WINDOW);
    for (var w = 0; w < WINDOW; w += 1) {
      var value = start + w < samples.length ? samples[start + w] : 0;
      real[w] = value * (0.5 - 0.5 * Math.cos((2 * Math.PI * w) / (WINDOW - 1)));
    }
    fft(real, imag);
    var half = WINDOW / 2;
    var power = new Float64Array(half + 1);
    var total = 0;
    for (var k = 1; k <= half; k += 1) {
      power[k] = real[k] * real[k] + imag[k] * imag[k];
      total += power[k];
    }
    var width = rate / WINDOW;
    var shares = BANDS.map(function (band) {
      var bottom = Math.max(1, Math.ceil(band[0] / width));
      var top = band[1] === null ? half : Math.min(half, Math.floor(band[1] / width));
      var sum = 0;
      for (var b = bottom; b <= top; b += 1) {
        sum += power[b];
      }
      return total ? sum / total : 0;
    });
    var centroid = 0;
    for (var c = 0; c <= half; c += 1) {
      centroid += c * width * power[c];
    }
    centroid = total ? centroid / total : 0;

    var envelope = blockEnvelope(samples, rate);
    var loudest = 0;
    for (var e = 1; e < envelope.length; e += 1) {
      if (envelope[e] > envelope[loudest]) {
        loudest = e;
      }
    }
    var top = envelope[loudest] || 1;
    var onsetBlock = Math.floor(start / Math.max(1, Math.round(rate * BLOCK_SECONDS)));
    var decay = (envelope.length - onsetBlock) * BLOCK_SECONDS;
    var crossed = false;
    for (var d = loudest; d < envelope.length; d += 1) {
      if (envelope[d] <= top * 0.1) {
        decay = (d - onsetBlock) * BLOCK_SECONDS;
        crossed = true;
        break;
      }
    }

    var second = false;
    var from = Math.round(0.09 / BLOCK_SECONDS);
    var span = 6;
    for (var h = from; h + span < envelope.length; h += 1) {
      if (envelope[h] > top * 0.25 && envelope[h + span] > envelope[h] * 2) {
        second = true;
        break;
      }
    }
    return { shares: shares, centroid: centroid, decay: decay, crossed: crossed, second: second };
  }

  function blockEnvelope(samples, rate) {
    var block = Math.max(1, Math.round(rate * BLOCK_SECONDS));
    var out = [];
    for (var at = 0; at + block <= samples.length; at += block) {
      var peak = 0;
      for (var i = at; i < at + block; i += 1) {
        peak = Math.max(peak, Math.abs(samples[i]));
      }
      out.push(peak);
    }
    return out;
  }

  // ---- Render

  function clamp(value, low, high) {
    return Math.max(low, Math.min(high, value));
  }

  /// A raised-cosine attack, then an exponential fall.
  function envelope(length, rate, delay, attack, tau) {
    var out = new Float64Array(length);
    var start = Math.round(delay * rate);
    var rise = Math.max(1, Math.round(attack * rate));
    for (var i = start; i < length; i += 1) {
      var n = i - start;
      var ramp = n >= rise ? 1 : 0.5 - 0.5 * Math.cos((Math.PI * n) / rise);
      out[i] = ramp * Math.exp(-n / rate / tau);
    }
    return out;
  }

  function times(a, b) {
    var out = new Float64Array(a.length);
    for (var i = 0; i < a.length; i += 1) {
      out[i] = a[i] * b[i];
    }
    return out;
  }

  /// How long a clip is: the shot, the room to -20 dB, and a little more.
  function seconds(target) {
    var decay = Number(target.decay_ms) / 1000;
    if (!Number.isFinite(decay) || decay <= 0) {
      decay = 0.3;
    }
    return clamp(decay * 1.6 + 0.08, 0.3, 1.8);
  }

  /// The top of the 4 kHz+ layer, so the clip's centroid lands near the gun's:
  /// whatever the three lower bands do not account for comes from this band,
  /// and a flat band's mean is the middle of its two edges.
  function topEdge(target) {
    var shares = target.bands;
    if (!(shares[3] > 0.005) || !Number.isFinite(target.centroid_hz)) {
      return 8000;
    }
    var below = 0;
    for (var b = 0; b < 3; b += 1) {
      below += shares[b] * LAYER_MEANS[b];
    }
    var mean = (target.centroid_hz - below) / shares[3];
    return clamp(2 * mean - LAYER_EDGES[3][0], 5200, 20000);
  }

  /// How far a pass is from its target, in units of the test's margins: 0.08
  /// on a share, 25% on the centroid, 40% on the decay. The pass with the
  /// smallest worst miss is the one kept.
  function error(measured, target) {
    var worst = 0;
    for (var b = 0; b < 4; b += 1) {
      worst = Math.max(worst, Math.abs(measured.shares[b] - target.shares[b]) / 0.08);
    }
    if (target.centroid > 0) {
      worst = Math.max(worst, Math.abs(measured.centroid / target.centroid - 1) / 0.25);
    }
    var ratio = measured.decay / target.decay;
    if (target.censored) {
      worst = Math.max(worst, ratio < 1 ? (1 - ratio) / 0.4 : 0);
    } else {
      worst = Math.max(worst, Math.abs(ratio - 1) / 0.4);
    }
    return worst;
  }

  /// One noise draw for `target`, with the layer levels and the tail set in
  /// PASSES passes. Returns the closest pass and how far it is from the target.
  function attempt(target, take, draw) {
    var rate = RATE;
    var pitch = TAKES[take - 1].pitch;
    var length = Math.round(seconds(target) * rate);
    var next = random(hash(String(target.seed || "shot") + "#" + take + (draw ? "/" + draw : "")));
    var shares = target.bands.map(function (share) {
      return Math.max(0, Number(share) || 0);
    });
    var sum = shares.reduce(function (a, b) {
      return a + b;
    }, 0) || 1;
    shares = shares.map(function (share) {
      return share / sum;
    });
    var decay = clamp(Number(target.decay_ms) / 1000 || 0.3, 0.02, 1.2);
    var scale = clamp(decay / 0.25, 0.25, 1.6);
    var top = topEdge({ bands: shares, centroid_hz: target.centroid_hz });

    // The four band layers: noise in the band, under its own envelope.
    var edges = LAYER_EDGES.map(function (edge, index) {
      return index === 3 ? [edge[0], top] : edge;
    });
    var shapes = [
      envelope(length, rate, 0.001, 0.006, 0.06 * scale),
      envelope(length, rate, 0.002, 0.004, 0.045 * scale),
      envelope(length, rate, 0, 0.0006, 0.004),
      envelope(length, rate, 0, 0.0004, 0.003)
    ];
    var layers = edges.map(function (edge, index) {
      return times(bandNoise(length, edge[0], edge[1], rate, next), shapes[index]);
    });
    // The roar's voice: a sine that falls from 1.55 to 1.0 times its pitch.
    var phase = 0;
    for (var i = 0; i < length; i += 1) {
      var frequency = 100 * pitch * (1 + 0.55 * Math.exp(-i / rate / 0.02));
      phase += (2 * Math.PI * frequency) / rate;
      layers[0][i] += 0.05 * Math.sqrt(2) * Math.sin(phase) * shapes[0][i];
    }

    // The tail: fresh noise leaning to the gun's own band balance, with every
    // band in it. A room of nothing but 20-200 Hz has under one cycle in a
    // 5 ms block, so its envelope jumps and the decay with it.
    var room = new Float64Array(length);
    edges.forEach(function (edge, index) {
      var noise = bandNoise(length, edge[0], edge[1], rate, next);
      var weight = Math.sqrt(0.8 * shares[index] + 0.05);
      for (var n = 0; n < length; n += 1) {
        room[n] += weight * noise[n];
      }
    });

    var gains = shares.map(function (share) {
      return Math.sqrt(share);
    });
    var tailTau = Math.max(0.004, (decay - 0.02) / 1.1);
    var out = new Float64Array(length);
    var measured = null;
    var best = null;
    var aim = {
      shares: shares,
      centroid: Number(target.centroid_hz),
      decay: decay,
      censored: Boolean(target.decay_censored)
    };
    for (var pass = 0; pass < PASSES; pass += 1) {
      out.fill(0);
      for (var l = 0; l < 4; l += 1) {
        var gain = gains[l];
        var layer = layers[l];
        for (var j = 0; j < length; j += 1) {
          out[j] += gain * layer[j];
        }
      }
      var shotTop = 0;
      var shotEnvelope = blockEnvelope(out, rate);
      for (var p = 0; p < shotEnvelope.length; p += 1) {
        shotTop = Math.max(shotTop, shotEnvelope[p]);
      }
      var tail = times(room, envelope(length, rate, 0.008, 0.01, tailTau));
      var tailTop = 0;
      var tailEnvelope = blockEnvelope(tail, rate);
      for (var q = 0; q < tailEnvelope.length; q += 1) {
        tailTop = Math.max(tailTop, tailEnvelope[q]);
      }
      var tailGain = tailTop ? (0.3 * shotTop) / tailTop : 0;
      for (var t = 0; t < length; t += 1) {
        out[t] += tailGain * tail[t];
      }
      measured = measure(out, rate);
      var miss = error(measured, aim);
      if (!best || miss < best.miss) {
        best = { miss: miss, out: out.slice(), measured: measured };
      }
      if (pass === PASSES - 1) {
        break;
      }
      for (var g = 0; g < 4; g += 1) {
        if (!shares[g]) {
          gains[g] = 0;
          continue;
        }
        var ratio = shares[g] / Math.max(1e-9, measured.shares[g]);
        gains[g] *= Math.pow(ratio, 0.45);
      }
      var lead = 0.015;
      if (measured.decay > lead) {
        tailTau *= clamp((decay - lead) / (measured.decay - lead), 0.5, 2);
      } else {
        tailTau *= 2;
      }
      tailTau = clamp(tailTau, 0.002, 1.5);
    }

    return best;
  }

  /// One shot for `target` = { bands: [4 shares], centroid_hz, decay_ms,
  /// decay_censored, level, seed }. `take` is 1, 2 or 3: a different seed and
  /// a 5% pitch move on the roar, so repeated fire does not repeat one clip.
  function render(target, take) {
    take = Math.max(1, Math.min(TAKES.length, Math.floor(Number(take) || 1)));
    var rate = RATE;
    var best = null;
    // A narrow low band has few independent values in one window and its
    // envelope can dip at random, so one noise draw can land off the target
    // that the next one hits. Up to six draws, each from its own fixed seed;
    // the closest is kept, and the first that is well inside stops the search.
    for (var draw = 0; draw < DRAWS; draw += 1) {
      var tried = attempt(target, take, draw);
      if (!best || tried.miss < best.miss) {
        best = tried;
      }
      if (best.miss <= GOOD_ENOUGH) {
        break;
      }
    }
    var out = best.out;
    var measured = best.measured;
    var length = out.length;

    // The loudness: set by the level of the first 300 ms, not by the peak, so
    // one take is not louder than the next. Then the peak stays under 0.98
    // and the last 40 ms fade out.
    var head = Math.min(length, Math.round(0.3 * rate));
    var power = 0;
    for (var h = 0; h < head; h += 1) {
      power += out[h] * out[h];
    }
    var level = Math.sqrt(power / head) || 1;
    var want = 0.2 * (Number.isFinite(target.level) ? target.level : 1);
    var factor = want / level;
    var loud = 0;
    for (var k = 0; k < length; k += 1) {
      loud = Math.max(loud, Math.abs(out[k] * factor));
    }
    if (loud > 0.98) {
      factor *= 0.98 / loud;
    }
    var fade = Math.round(0.04 * rate);
    var samples = new Float32Array(length);
    for (var m = 0; m < length; m += 1) {
      var left = length - m;
      var end = left >= fade ? 1 : 0.5 - 0.5 * Math.cos((Math.PI * left) / fade);
      samples[m] = out[m] * factor * end;
    }
    return { samples: samples, rate: rate, take: take, measured: measured };
  }

  var api = {
    RATE: RATE,
    WINDOW: WINDOW,
    BANDS: BANDS,
    TAKES: TAKES.length,
    hash: hash,
    random: random,
    measure: measure,
    render: render,
    seconds: seconds
  };
  root.BoltOnSynth = api;
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
})(typeof window !== "undefined" ? window : globalThis);
