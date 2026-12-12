/* Built-in finishes for the Bolt-On attachment screen.
 *
 * A finish is a look, not a part: it changes no stat, no price and no fit rule.
 * The colours and the patterns are made in code, so there is no image file and
 * nothing to download. `pattern` tells the viewer which shader pattern to use:
 *
 *   0  no finish, the part keeps its own material
 *   1  flat colour
 *   2  brushed metal: fine stripes along the part with a brighter highlight
 *   3  two-tone camo: blotches of the colour over a darker shade of it
 */

(function (root) {
  "use strict";

  var FINISHES = [
    { id: "stock", name: "Stock", color: null, pattern: 0, shine: 1 },
    { id: "matte", name: "Matte black", color: [0.08, 0.09, 0.10], pattern: 1, shine: 0.4 },
    { id: "tan", name: "Tan", color: [0.52, 0.36, 0.16], pattern: 1, shine: 0.5 },
    { id: "olive", name: "Olive", color: [0.20, 0.26, 0.10], pattern: 1, shine: 0.5 },
    { id: "steel", name: "Brushed metal", color: [0.50, 0.54, 0.60], pattern: 2, shine: 1.7 },
    { id: "camo", name: "Two-tone camo", color: [0.19, 0.24, 0.11], pattern: 3, shine: 0.55 }
  ];

  var byId = {};
  FINISHES.forEach(function (finish) {
    byId[finish.id] = finish;
  });

  function list() {
    return FINISHES.slice();
  }

  function get(id) {
    return byId[id] || null;
  }

  function isFinish(id) {
    return Boolean(byId[id]);
  }

  /// The finishes that paint a part, without the stock entry.
  function paints() {
    return FINISHES.filter(function (finish) {
      return finish.pattern > 0;
    });
  }

  /// Keep only known finishes on mounts that carry a part. A stock finish is
  /// the same as no finish, so it is dropped.
  function normalize(map, items) {
    var out = {};
    Object.keys(map || {}).forEach(function (slot) {
      var id = map[slot];
      if (!items || !items[slot]) {
        return;
      }
      if (!isFinish(id) || id === "stock") {
        return;
      }
      out[slot] = id;
    });
    return out;
  }

  /// The same finish on every mount that carries a part.
  function all(items, id) {
    var out = {};
    if (!isFinish(id) || id === "stock") {
      return out;
    }
    Object.keys(items || {}).forEach(function (slot) {
      out[slot] = id;
    });
    return out;
  }

  root.BoltOnFinishes = {
    list: list,
    paints: paints,
    get: get,
    isFinish: isFinish,
    normalize: normalize,
    all: all,
    ids: FINISHES.map(function (finish) {
      return finish.id;
    })
  };
  if (typeof module !== "undefined" && module.exports) {
    module.exports = root.BoltOnFinishes;
  }
})(typeof window !== "undefined" ? window : globalThis);
