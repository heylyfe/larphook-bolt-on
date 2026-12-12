/* Saved builds for the Bolt-On attachment screen: the store, the text form and
 * the checks. No DOM, so Node can test it.
 *
 * A build holds the gun family, the gun picked from the registry (or none), the
 * stand-in rifle, the stance, the magazine size, the fitted parts and the
 * finish on each of them. The store keeps the
 * list in the browser's own storage, so it survives a reload. The text form is
 * plain JSON, so a build can move to another browser by copy and paste.
 *
 * Reading text is strict: one bad build refuses the whole text with one line,
 * and the saved list is left alone.
 */

(function (root) {
  "use strict";

  var VERSION = 1;
  var KEY = "bolt-on-builds-v1";
  var NAME_MAX = 40;
  var FAMILIES = ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
  var STANCES = ["aim", "hip", "braced"];

  function text(value) {
    return typeof value === "string" ? value.trim() : "";
  }

  function isPlainObject(value) {
    return Boolean(value) && typeof value === "object" && !Array.isArray(value);
  }

  function fail(message) {
    return { ok: false, error: message };
  }

  function commas(value) {
    return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  }

  /// Check one build against the catalogue. Returns the clean build or one line.
  function checkBuild(raw, ctx) {
    if (!isPlainObject(raw)) {
      return fail("a build must be an object");
    }
    var name = text(raw.name);
    if (!name) {
      return fail("a build has no name");
    }
    if (name.length > NAME_MAX) {
      return fail("a build name is longer than " + NAME_MAX + " characters");
    }
    if (FAMILIES.indexOf(raw.family) === -1) {
      return fail('"' + name + '" has no known gun family');
    }
    var stance = raw.stance === undefined ? "aim" : raw.stance;
    if (STANCES.indexOf(stance) === -1) {
      return fail('"' + name + '" has no known stance');
    }
    var rounds = raw.rounds === undefined || raw.rounds === null ? null : raw.rounds;
    if (rounds !== null && (!Number.isInteger(rounds) || rounds < 1 || rounds > 999)) {
      return fail('"' + name + '" has a magazine size that is not a whole number from 1 to 999');
    }

    var items = raw.items === undefined ? {} : raw.items;
    if (!isPlainObject(items)) {
      return fail('"' + name + '" has no part list');
    }
    var cleanItems = {};
    var slots = Object.keys(items);
    for (var i = 0; i < slots.length; i += 1) {
      var slot = slots[i];
      if (ctx.slots.indexOf(slot) === -1) {
        return fail('"' + name + '" has an unknown mount: ' + slot);
      }
      var id = items[slot];
      if (typeof id !== "string") {
        return fail('"' + name + '" has a part that is not an id on the ' + slot + " mount");
      }
      var item = ctx.items[id];
      if (!item) {
        return fail('"' + name + '" has an unknown part: ' + id);
      }
      if (item.slot !== slot) {
        return fail('"' + name + '" puts ' + id + " on the " + slot + " mount");
      }
      cleanItems[slot] = id;
    }

    var finishes = raw.finishes === undefined ? {} : raw.finishes;
    if (!isPlainObject(finishes)) {
      return fail('"' + name + '" has no finish list');
    }
    var cleanFinishes = {};
    var keys = Object.keys(finishes);
    for (var k = 0; k < keys.length; k += 1) {
      var fslot = keys[k];
      if (ctx.slots.indexOf(fslot) === -1) {
        return fail('"' + name + '" has a finish on an unknown mount: ' + fslot);
      }
      if (!cleanItems[fslot]) {
        return fail('"' + name + '" has a finish on the ' + fslot + " mount, which has no part");
      }
      var finish = finishes[fslot];
      if (typeof finish !== "string" || ctx.finishIds.indexOf(finish) === -1) {
        return fail('"' + name + '" has an unknown finish: ' + String(finish));
      }
      if (finish !== "stock") {
        cleanFinishes[fslot] = finish;
      }
    }

    // The sound picked for this build. It changes nothing in the game; the
    // loader has no audio yet. An id this page does not know is dropped, not
    // refused, so a build from another version still loads.
    var sound = null;
    if (typeof raw.sound === "string" && raw.sound) {
      if (!ctx.soundIds || ctx.soundIds.indexOf(raw.sound) !== -1) {
        sound = ctx.soundIds ? raw.sound : null;
      }
    }

    var rifle = null;
    if (typeof raw.rifle === "string" && ctx.rifles.indexOf(raw.rifle) !== -1) {
      rifle = raw.rifle;
    }

    // The gun from the registry. Like the sound, an id this page does not know
    // is dropped, not refused, so a build from another version still loads;
    // a build without one fits its parts to the family, as before.
    var gun = null;
    if (typeof raw.gun === "string" && ctx.guns && ctx.guns.indexOf(raw.gun) !== -1) {
      gun = raw.gun;
    }
    return {
      ok: true,
      build: {
        id: typeof raw.id === "string" && raw.id ? raw.id : null,
        name: name,
        family: raw.family,
        gun: gun,
        rifle: rifle,
        stance: stance,
        rounds: rounds,
        items: cleanItems,
        finishes: cleanFinishes,
        sound: sound
      }
    };
  }

  /// The build as it goes into the store and into the text form.
  function plain(build) {
    return {
      id: build.id,
      name: build.name,
      family: build.family,
      gun: build.gun || null,
      rifle: build.rifle || null,
      stance: build.stance,
      rounds: build.rounds === undefined ? null : build.rounds,
      items: Object.assign({}, build.items),
      finishes: Object.assign({}, build.finishes),
      sound: build.sound || null
    };
  }

  function serialize(builds) {
    return (
      JSON.stringify(
        {
          version: VERSION,
          builds: (builds || []).map(plain)
        },
        null,
        2
      ) + "\n"
    );
  }

  /// Read a build list back in. One bad build refuses the whole text.
  function parseList(source, ctx) {
    if (typeof source !== "string" || !source.trim()) {
      return fail("the text is empty");
    }
    var data;
    try {
      data = JSON.parse(source);
    } catch (error) {
      return fail("the text is not a build list");
    }
    var list = Array.isArray(data) ? data : data && data.builds;
    if (!Array.isArray(list)) {
      return fail("the text has no build list in it");
    }
    if (!Array.isArray(data) && data.version !== undefined && data.version !== VERSION) {
      return fail("the text comes from a different version of this screen");
    }
    if (!list.length) {
      return fail("the build list in the text is empty");
    }
    var out = [];
    for (var i = 0; i < list.length; i += 1) {
      var checked = checkBuild(list[i], ctx);
      if (!checked.ok) {
        return fail("build " + (i + 1) + ": " + checked.error);
      }
      out.push(checked.build);
    }
    return { ok: true, builds: out };
  }

  /// Check a whole list, as the page does for the starter builds.
  function checkList(list, ctx) {
    if (!Array.isArray(list) || !list.length) {
      return fail("there are no builds to check");
    }
    var out = [];
    for (var i = 0; i < list.length; i += 1) {
      var checked = checkBuild(list[i], ctx);
      if (!checked.ok) {
        return fail("build " + (i + 1) + ": " + checked.error);
      }
      out.push(checked.build);
    }
    return { ok: true, builds: out };
  }

  /// One line for the list: the gun, how many parts, and the build price.
  function summary(build, ctx) {
    var count = 0;
    var price = 0;
    Object.keys(build.items || {}).forEach(function (slot) {
      var item = ctx.items[build.items[slot]];
      if (!item) {
        return;
      }
      count += 1;
      price += item.price;
    });
    var gun = build.family.charAt(0).toUpperCase() + build.family.slice(1);
    return gun + " · " + count + (count === 1 ? " part" : " parts") + " · " + commas(price);
  }

  function newId() {
    return "b" + Date.now().toString(36) + Math.floor(Math.random() * 46656).toString(36);
  }

  /// The saved list, in the browser's own storage.
  function makeStore(storage, key) {
    var name = key || KEY;

    function read() {
      var raw = null;
      try {
        raw = storage.getItem(name);
      } catch (error) {
        return [];
      }
      if (!raw) {
        return [];
      }
      try {
        var data = JSON.parse(raw);
        if (!data || data.version !== VERSION || !Array.isArray(data.builds)) {
          return [];
        }
        return data.builds;
      } catch (error) {
        return [];
      }
    }

    function write(builds) {
      try {
        storage.setItem(name, JSON.stringify({ version: VERSION, builds: builds }));
      } catch (error) {
        /* A private window can refuse storage. The screen still works. */
      }
      return builds;
    }

    return {
      list: read,
      save: function (build) {
        var builds = read().slice();
        var at = -1;
        for (var i = 0; i < builds.length; i += 1) {
          if (builds[i].id === build.id) {
            at = i;
          }
        }
        if (at === -1) {
          builds.push(plain(build));
        } else {
          builds[at] = plain(build);
        }
        return write(builds);
      },
      rename: function (id, next) {
        var clean = text(next);
        if (!clean || clean.length > NAME_MAX) {
          return read();
        }
        var builds = read().map(function (build) {
          return build.id === id ? Object.assign({}, build, { name: clean }) : build;
        });
        return write(builds);
      },
      remove: function (id) {
        return write(
          read().filter(function (build) {
            return build.id !== id;
          })
        );
      },
      replaceAll: function (builds) {
        return write(builds.map(plain));
      }
    };
  }

  /// Read back the part of config.toml this screen writes: family, rounds,
  /// [items] and [finishes]. Enough for a round trip, no more.
  function parseConfig(source) {
    var out = { family: null, rounds: null, items: {}, finishes: {} };
    if (typeof source !== "string") {
      return out;
    }
    var table = null;
    source.split(/\r?\n/).forEach(function (line) {
      var trimmed = line.trim();
      if (!trimmed || trimmed.charAt(0) === "#") {
        return;
      }
      var head = trimmed.match(/^\[([A-Za-z0-9_.-]+)\]$/);
      if (head) {
        table = head[1];
        return;
      }
      var pair = trimmed.match(/^([A-Za-z0-9_.-]+)\s*=\s*(.+)$/);
      if (!pair) {
        return;
      }
      var key = pair[1];
      var value = pair[2].trim();
      var quoted = value.match(/^"([^"]*)"$/);
      var body = quoted ? quoted[1] : value;
      if (table === "items") {
        out.items[key] = body;
      } else if (table === "finishes") {
        out.finishes[key] = body;
      } else if (key === "family") {
        out.family = body;
      } else if (key === "rounds") {
        out.rounds = Number(body);
      }
    });
    return out;
  }

  root.BoltOnBuilds = {
    VERSION: VERSION,
    KEY: KEY,
    NAME_MAX: NAME_MAX,
    FAMILIES: FAMILIES,
    STANCES: STANCES,
    checkBuild: checkBuild,
    plain: plain,
    serialize: serialize,
    parseList: parseList,
    checkList: checkList,
    summary: summary,
    newId: newId,
    makeStore: makeStore,
    parseConfig: parseConfig
  };
  if (typeof module !== "undefined" && module.exports) {
    module.exports = root.BoltOnBuilds;
  }
})(typeof window !== "undefined" ? window : globalThis);
