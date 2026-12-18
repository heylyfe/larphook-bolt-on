/* A build as one short text code, for one player to send to another.
 *
 *   var share = require("./share.js");
 *   share.encode(build, ctx);   // "B2.xxxxx.1_2_1_k-..."
 *   share.decode(code, ctx);    // { ok: true, build } or { ok: false, error }
 *
 * The code is plain text, so it goes in a chat, a note or an email. It carries
 * a version number, a checksum over the whole thing, the gun, the stance, the
 * magazine size, one entry for each of the fourteen mounts (the part and its
 * finish), the sound picked for the build, and the build's name. It carries no
 * player name and no time.
 *
 * A part or a finish is one number: its place in the catalogue the page has.
 * That is what keeps the code short, and it is why the version matters: a page
 * with a different catalogue refuses a code from another version with one
 * sentence instead of loading the wrong part.
 */

(function (root) {
  "use strict";

  var VERSION = 2;
  var MARK = "B";
  var CHECK = 5; // base36 digits of the 24-bit checksum

  var ERRORS = {
    empty: "The box is empty, so paste a build code first.",
    junk: "That is not a build code: a code starts with B2 and has dots in it.",
    older: "This code is from an older version of the editor, so it cannot be read here.",
    newer: "This code is from a newer version of the editor, so it cannot be read here.",
    damaged: "This code is damaged or was cut short, so copy it again in full.",
    part: "This code uses a part this page does not have, so it cannot be read.",
    mount: "This code puts a part on the wrong mount, so it cannot be read.",
    sound: "This code uses a sound this page does not have, so it cannot be read.",
    fit: "This code has a part that does not fit the gun family, so it cannot be read."
  };

  function fail(key) {
    return { ok: false, error: ERRORS[key], reason: key };
  }

  /// FNV-1a, cut to 24 bits and written in base36: five characters.
  function checksum(text) {
    var hash = 0x811c9dc5;
    for (var i = 0; i < text.length; i += 1) {
      hash ^= text.charCodeAt(i) & 0xff;
      hash = (hash + ((hash << 1) + (hash << 4) + (hash << 7) + (hash << 8) + (hash << 24))) >>> 0;
    }
    var value = (hash % 60466176).toString(36);
    while (value.length < CHECK) {
      value = "0" + value;
    }
    return value;
  }

  function place(list, value) {
    var at = (list || []).indexOf(value);
    return at < 0 ? 0 : at + 1;
  }

  function base36(value) {
    return Number(value).toString(36);
  }

  function isNumberToken(token) {
    return /^[0-9a-z]+$/i.test(token);
  }

  function number(token) {
    if (!isNumberToken(token)) {
      return NaN;
    }
    var value = parseInt(token, 36);
    return Number.isFinite(value) ? value : NaN;
  }

  /// The build as a code. `ctx` is the page's catalogue: slots, itemIds (in
  /// catalogue order), items by id, finishIds, soundIds, families, rifles,
  /// stances.
  function encode(build, ctx) {
    var items = build.items || {};
    var finishes = build.finishes || {};
    var head = [
      base36(place(ctx.families, build.family)),
      base36(place(ctx.rifles, build.rifle)),
      base36(place(ctx.stances, build.stance)),
      build.rounds ? base36(build.rounds) : "n"
    ].join("_");
    var mounts = ctx.slots
      .map(function (slot) {
        var id = items[slot];
        if (!id) {
          return "0";
        }
        return base36(place(ctx.itemIds, id)) + ":" + base36(place(ctx.finishIds, finishes[slot]));
      })
      .join(",");
    var body = head + "-" + mounts + "-" + base36(place(ctx.soundIds, build.sound));
    var name = build.name ? "|" + encodeURIComponent(String(build.name)) : "";
    return MARK + VERSION + "." + checksum(body + name) + "." + body + name;
  }

  /// The build in a code, or one plain sentence about what is wrong with it.
  function decode(code, ctx) {
    var raw = typeof code === "string" ? code.trim() : "";
    if (!raw) {
      return fail("empty");
    }
    var bar = raw.indexOf("|");
    var head = bar === -1 ? raw : raw.slice(0, bar);
    var tail = bar === -1 ? "" : raw.slice(bar);
    // A code that came through a chat may carry line breaks; they are not part
    // of it.
    head = head.replace(/\s+/g, "");

    var match = /^B(\d+)\.([0-9a-z]+)\.(.+)$/i.exec(head);
    if (!match) {
      return /^B/i.test(head) ? fail("damaged") : fail("junk");
    }
    var version = Number(match[1]);
    if (version < VERSION) {
      return fail("older");
    }
    if (version > VERSION) {
      return fail("newer");
    }
    var body = match[3];
    if (checksum(body + tail).toLowerCase() !== match[2].toLowerCase()) {
      return fail("damaged");
    }

    var parts = body.split("-");
    if (parts.length !== 3) {
      return fail("damaged");
    }
    var headFields = parts[0].split("_");
    if (headFields.length !== 4) {
      return fail("damaged");
    }
    if (
      !isNumberToken(headFields[0]) ||
      !isNumberToken(headFields[1]) ||
      !isNumberToken(headFields[2]) ||
      (headFields[3] !== "n" && !isNumberToken(headFields[3]))
    ) {
      return fail("damaged");
    }
    var familyAt = number(headFields[0]);
    var rifleAt = number(headFields[1]);
    var stanceAt = number(headFields[2]);
    if (
      !(familyAt >= 1 && familyAt <= ctx.families.length) ||
      !(rifleAt >= 0 && rifleAt <= ctx.rifles.length) ||
      !(stanceAt >= 1 && stanceAt <= ctx.stances.length)
    ) {
      return fail("damaged");
    }
    var family = ctx.families[familyAt - 1];
    var rounds = null;
    if (headFields[3] !== "n") {
      rounds = number(headFields[3]);
      if (!(rounds >= 1 && rounds <= 999)) {
        return fail("damaged");
      }
    }

    var tokens = parts[1].split(",");
    if (tokens.length !== ctx.slots.length) {
      return fail("damaged");
    }
    var items = {};
    var finishes = {};
    for (var i = 0; i < ctx.slots.length; i += 1) {
      var slot = ctx.slots[i];
      var token = tokens[i];
      if (token === "0") {
        continue;
      }
      var pair = token.split(":");
      if (pair.length !== 2) {
        return fail("damaged");
      }
      var partAt = number(pair[0]);
      var finishAt = number(pair[1]);
      if (!isNumberToken(pair[0]) || !isNumberToken(pair[1])) {
        return fail("damaged");
      }
      if (!(partAt >= 1 && partAt <= ctx.itemIds.length)) {
        return fail("part");
      }
      var id = ctx.itemIds[partAt - 1];
      var item = ctx.items[id];
      if (!item || item.slot !== slot) {
        return fail("mount");
      }
      if (ctx.fits && !ctx.fits(id, family)) {
        return fail("fit");
      }
      items[slot] = id;
      if (!(finishAt >= 0 && finishAt <= ctx.finishIds.length)) {
        return fail("damaged");
      }
      if (finishAt > 0) {
        finishes[slot] = ctx.finishIds[finishAt - 1];
      }
    }

    var sound = null;
    if (!isNumberToken(parts[2])) {
      return fail("damaged");
    }
    var soundAt = number(parts[2]);
    if (soundAt > 0) {
      if (!(soundAt <= ctx.soundIds.length)) {
        return fail("sound");
      }
      sound = ctx.soundIds[soundAt - 1];
    }

    var rifle = rifleAt >= 1 ? ctx.rifles[rifleAt - 1] : null;
    var name = "Shared build";
    if (tail) {
      try {
        name = decodeURIComponent(tail.slice(1)).trim() || name;
      } catch (error) {
        return fail("damaged");
      }
    }

    return {
      ok: true,
      build: {
        name: name.slice(0, 40),
        family: family,
        rifle: rifle,
        stance: ctx.stances[stanceAt - 1],
        rounds: rounds,
        items: items,
        finishes: finishes,
        sound: sound
      }
    };
  }

  root.BoltOnShare = { VERSION: VERSION, errors: ERRORS, encode: encode, decode: decode };
  if (typeof module !== "undefined" && module.exports) {
    module.exports = root.BoltOnShare;
  }
})(typeof window !== "undefined" ? window : globalThis);
