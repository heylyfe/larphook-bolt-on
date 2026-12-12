/* Pure loadout maths for the Bolt-On editor. No DOM, so Node can test it.
 *
 * Mirrors examples/bolt-on/main.lua: percent effects add to a stock 100, zoom
 * and pen are absolute values, and a stance adds the conditional effects.
 */

(function (root) {
  "use strict";

  var FIELDS = [
    ["damage", "damage"],
    ["rate", "rate"],
    ["recoil", "recoil"],
    ["spread", "spread"],
    ["range", "range"],
    ["ads", "aim"],
    ["reload", "reload"],
    ["noise", "noise"],
    ["capacity", "capacity"],
    ["move", "move"],
    ["zoom", "zoom"],
    ["pen", "pen"]
  ];
  var ABSOLUTE = { zoom: true, pen: true };
  var LOWER_IS_BETTER = { recoil: true, spread: true, ads: true, reload: true, noise: true };
  var BASE = {
    damage: 100, rate: 100, recoil: 100, spread: 100, range: 100, ads: 100,
    reload: 100, noise: 100, capacity: 100, move: 100, zoom: 1, pen: 1
  };
  var STANCES = ["aim", "hip", "braced"];

  function signed(value, digits) {
    if (digits) {
      return (value >= 0 ? "+" : "") + value.toFixed(digits);
    }
    return (value >= 0 ? "+" : "") + Math.round(value);
  }

  function make(catalogue) {
    var byId = {};
    catalogue.items.forEach(function (item) {
      byId[item.id] = item;
    });

    // ---- The gun registry (assets/guns/guns.json, copied into the catalogue
    // by embed.js). main.lua carries the same data in its GUNS block and the
    // same rules below; test-fit.js and cargo test hold the two to one fixture.
    var registry = catalogue.guns || null;
    var gunById = {};
    if (registry) {
      registry.guns.forEach(function (gun) {
        gunById[gun.id] = gun;
      });
    }

    function familyFits(item, family) {
      var list = catalogue.families[item.slot] || [];
      return list.indexOf(family) !== -1;
    }

    /// Why a part does not fit, or null when it does. `target` is a gun id
    /// from the registry or one of the six families; a family keeps the old
    /// family-only rule, word for word. The words match main.lua's.
    function refusal(id, target) {
      var item = byId[id];
      if (!item) {
        return "no item " + id;
      }
      var gun = gunById[target];
      if (gun) {
        var group = registry.classes[gun.class];
        if (group.slots.indexOf(item.slot) === -1) {
          return item.id + " does not fit the " + gun.name + " (" + gun.class + "): no " + item.slot + " slot";
        }
        if (group.deny.indexOf(item.id) !== -1 || gun.deny.indexOf(item.id) !== -1) {
          return item.id + " does not fit the " + gun.name + " (" + gun.class + "): refused on this gun";
        }
        if (group.family !== null && !familyFits(item, group.family)) {
          return item.id + " does not fit a " + group.family;
        }
        return null;
      }
      if (familyFits(item, target)) {
        return null;
      }
      return item.id + " does not fit a " + target;
    }

    function fits(id, target) {
      return Boolean(byId[id]) && refusal(id, target) === null;
    }

    /// What the page fits against: the picked gun, or the family when no gun
    /// is picked.
    function targetOf(state) {
      return state.gun && gunById[state.gun] ? state.gun : state.family;
    }

    /// One registry gun with its class folded in, or null.
    function gun(id) {
      var entry = gunById[id];
      if (!entry) {
        return null;
      }
      var group = registry.classes[entry.class];
      return {
        id: entry.id,
        name: entry.name,
        class: entry.class,
        className: group.name,
        family: group.family,
        placeholder: group.placeholder,
        slots: group.slots.slice(),
        deny: group.deny.concat(entry.deny),
        sound: entry.sound || group.sound_fallback,
        basis: entry.sound ? "measured" : group.sound_fallback.basis
      };
    }

    // ---- The shot sound. One rule table decides the case from the fitted
    // parts; the gun gives the measured base; the case's transform is a fixed
    // rule on top of it. main.lua does the same sums in the same order.

    function soundCase(items) {
      var rules = registry ? registry.sound_rules : [];
      for (var i = 0; i < rules.length; i += 1) {
        var fitted = items && items[rules[i].slot];
        if (fitted && rules[i].items.indexOf(fitted) !== -1) {
          return rules[i].case;
        }
      }
      return registry ? registry.sound_default : "shot.plain";
    }

    /// The base sound for a gun id or a family: the gun's measurement, its
    /// class average when it has none, or the family's class average.
    function soundBase(target) {
      var entry = gunById[target];
      if (entry) {
        if (entry.sound) {
          return { sound: entry.sound, basis: "measured" };
        }
        var fallback = registry.classes[entry.class].sound_fallback;
        return { sound: fallback, basis: fallback.basis };
      }
      var group = registry.family_class[target];
      if (group) {
        var average = registry.classes[group].sound_fallback;
        return { sound: average, basis: average.basis };
      }
      return null;
    }

    /// The sound a shot makes: { case, bands, centroid_hz, decay_ms,
    /// decay_censored, level, basis }. The bands are the base shares times the
    /// case's band gains, made to add to one again; the centroid moves by the
    /// ratio the band means give; the decay is multiplied.
    function soundTarget(target, items) {
      return soundTargetCase(target, soundCase(items));
    }

    /// The same, for one named case: what a row in the editor plays.
    function soundTargetCase(target, name) {
      if (!registry) {
        return null;
      }
      var base = soundBase(target);
      var rule = registry.sound_transforms[name];
      if (!base || !rule) {
        return null;
      }
      var means = registry.band_means_hz;
      var weighted = [];
      var total = 0;
      for (var i = 0; i < 4; i += 1) {
        weighted[i] = base.sound.bands[i] * rule.bands[i];
        total = total + weighted[i];
      }
      var bands = [];
      for (var j = 0; j < 4; j += 1) {
        bands[j] = weighted[j] / total;
      }
      var before = 0;
      var after = 0;
      for (var k = 0; k < 4; k += 1) {
        before = before + base.sound.bands[k] * means[k];
        after = after + bands[k] * means[k];
      }
      return {
        case: name,
        bands: bands,
        centroid_hz: (base.sound.centroid_hz * after) / before,
        decay_ms: base.sound.decay_ms * rule.decay,
        decay_censored: Boolean(base.sound.decay_censored),
        level: rule.level,
        basis: base.basis
      };
    }

    function apply(stats, effect) {
      Object.keys(effect || {}).forEach(function (field) {
        if (ABSOLUTE[field]) {
          stats[field] = effect[field];
        } else {
          stats[field] = (stats[field] || 0) + effect[field];
        }
      });
    }

    function chosenItems(state) {
      var out = [];
      catalogue.slots.forEach(function (slot) {
        var item = byId[state.items[slot]];
        if (item) {
          out.push(item);
        }
      });
      return out;
    }

    function plan(state) {
      var stats = Object.assign({}, BASE);
      chosenItems(state).forEach(function (item) {
        apply(stats, item.effect);
        var conditional = item.conditional && item.conditional[state.stance];
        if (conditional) {
          apply(stats, conditional);
        }
      });
      if (state.rounds) {
        stats.rounds = Math.max(1, Math.floor((state.rounds * stats.capacity) / 100));
      }
      stats.price = chosenItems(state).reduce(function (sum, item) {
        return sum + item.price;
      }, 0);
      return stats;
    }

    function conflicts(state) {
      return catalogue.conflicts.filter(function (pair) {
        return picked(state, pair.a) && picked(state, pair.b);
      });
    }

    function picked(state, id) {
      var item = byId[id];
      return Boolean(item && state.items[item.slot] === id);
    }

    function changeOf(field, raw) {
      return ABSOLUTE[field] ? raw - BASE[field] : raw;
    }

    function itemChanges(item) {
      var parts = [];
      FIELDS.forEach(function (pair) {
        var field = pair[0];
        if (!(field in item.effect)) {
          return;
        }
        var change = changeOf(field, item.effect[field]);
        if (change === 0) {
          return;
        }
        parts.push(pair[1] + " " + signed(change, ABSOLUTE[field] ? 2 : 0));
      });
      if (item.price > 0) {
        parts.push("price " + item.price);
      }
      return parts;
    }

    function netLine(stats) {
      var parts = [];
      FIELDS.forEach(function (pair) {
        var field = pair[0];
        var change = stats[field] - BASE[field];
        if (change === 0) {
          return;
        }
        parts.push(pair[1] + " " + signed(change, ABSOLUTE[field] ? 2 : 0));
      });
      return "net vs stock: " + (parts.length ? parts.join(", ") : "none");
    }

    function tradeHints(item) {
      var best = null;
      var worst = null;
      FIELDS.forEach(function (pair) {
        var field = pair[0];
        if (!(field in item.effect)) {
          return;
        }
        var change = changeOf(field, item.effect[field]);
        if (change === 0) {
          return;
        }
        var good = LOWER_IS_BETTER[field] ? change < 0 : change > 0;
        var entry = {
          text: pair[1] + " " + signed(change, ABSOLUTE[field] ? 2 : 0),
          size: Math.abs(change)
        };
        if (good && (!best || entry.size > best.size)) {
          best = entry;
        }
        if (!good && (!worst || entry.size > worst.size)) {
          worst = entry;
        }
      });
      var out = [];
      if (best) {
        out.push("best " + best.text);
      }
      if (worst) {
        out.push("worst " + worst.text);
      }
      if (item.conditional) {
        out.push("only when " + Object.keys(item.conditional).join(" or "));
      }
      return out.length ? out.join(" · ") : "no stat change";
    }

    /// What a part would do to the current loadout, before it is fitted.
    /// `delta` holds only the fields that change, in the same way plan()
    /// computes them.
    function compare(state, id) {
      var item = byId[id];
      if (!item || !fits(id, targetOf(state))) {
        return null;
      }
      var next = {
        family: state.family,
        gun: state.gun,
        stance: state.stance,
        rounds: state.rounds,
        items: Object.assign({}, state.items)
      };
      next.items[item.slot] = id;
      var before = plan(state);
      var after = plan(next);
      var delta = {};
      FIELDS.forEach(function (pair) {
        var field = pair[0];
        var change = after[field] - before[field];
        if (change !== 0) {
          delta[field] = change;
        }
      });
      if (after.price !== before.price) {
        delta.price = after.price - before.price;
      }
      if (before.rounds !== undefined && after.rounds !== undefined) {
        var roundChange = after.rounds - before.rounds;
        if (roundChange !== 0) {
          delta.rounds = roundChange;
        }
      }
      return {
        id: id,
        slot: item.slot,
        price: item.price,
        before: before,
        after: after,
        delta: delta
      };
    }

    function configText(state) {
      var lines = ["# Bolt-On loadout. Written by tools/bolt-on-gui.", 'family = "' + state.family + '"'];
      // The gun, when one is picked: the mod fits the parts to it, not only to
      // the family.
      if (state.gun && gunById[state.gun]) {
        lines.push('gun = "' + state.gun + '"');
      }
      if (state.rounds) {
        lines.push("rounds = " + state.rounds);
      }
      var chosen = chosenItems(state);
      if (chosen.length) {
        lines.push("", "[items]");
        catalogue.slots.forEach(function (slot) {
          if (state.items[slot]) {
            lines.push(slot + ' = "' + state.items[slot] + '"');
          }
        });
      }
      // The finish on each part. A finish is a look, so the mod ignores this
      // table and the stats above do not change.
      var finishes = state.finishes || {};
      var painted = catalogue.slots.filter(function (slot) {
        return state.items[slot] && finishes[slot] && finishes[slot] !== "stock";
      });
      if (painted.length) {
        lines.push("", "[finishes]");
        painted.forEach(function (slot) {
          lines.push(slot + ' = "' + finishes[slot] + '"');
        });
      }
      return lines.join("\n") + "\n";
    }

    function summaryText(state) {
      var stats = plan(state);
      var lines = ["Bolt-On loadout (" + state.family + ", " + state.stance + ")"];
      lines.push(
        FIELDS.map(function (pair) {
          var field = pair[0];
          return pair[1] + " " + (ABSOLUTE[field] ? stats[field].toFixed(2) : stats[field]);
        }).join("  ")
      );
      if (stats.rounds) {
        lines.push("rounds " + stats.rounds);
      }
      lines.push("price " + stats.price);
      chosenItems(state).forEach(function (item) {
        lines.push("change " + item.id + ": " + itemChanges(item).join(", "));
      });
      lines.push(netLine(stats));
      return lines.join("\n");
    }

    return {
      byId: byId,
      fits: fits,
      refusal: refusal,
      targetOf: targetOf,
      gun: gun,
      guns: registry ? registry.guns.map(function (entry) {
        return entry.id;
      }) : [],
      soundCase: soundCase,
      soundTarget: soundTarget,
      soundTargetCase: soundTargetCase,
      plan: plan,
      compare: compare,
      chosenItems: chosenItems,
      conflicts: conflicts,
      itemChanges: itemChanges,
      netLine: netLine,
      tradeHints: tradeHints,
      configText: configText,
      summaryText: summaryText
    };
  }

  root.BoltOnLogic = {
    FIELDS: FIELDS,
    BASE: BASE,
    STANCES: STANCES,
    ABSOLUTE: ABSOLUTE,
    LOWER_IS_BETTER: LOWER_IS_BETTER,
    make: make
  };
  if (typeof module !== "undefined" && module.exports) {
    module.exports = root.BoltOnLogic;
  }
})(typeof window !== "undefined" ? window : globalThis);
