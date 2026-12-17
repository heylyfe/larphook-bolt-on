(function () {
  "use strict";

  var DATA = JSON.parse(document.getElementById("viewer-data").textContent);
  var TUNING = window.BoltOnTuning;
  var FIT = window.BoltOnFit;
  var byId = {};
  DATA.parts.forEach(function (part) { byId[part.id] = part; });
  var partsBySlot = {};
  DATA.slots.forEach(function (slot) { partsBySlot[slot] = []; });
  DATA.parts.forEach(function (part) {
    if (!partsBySlot[part.slot]) partsBySlot[part.slot] = [];
    partsBySlot[part.slot].push(part);
  });

  var defaultStarter = DATA.starterBuilds.filter(function (build) {
    return build.id === DATA.defaultStarter;
  })[0] || DATA.starterBuilds[0] || { items: {} };

  if (window.BoltOnFit) {
    window.BoltOnFit.setSlotScaleLimits(DATA.rules.slotScaleLimits);
  }

  function cloneRecipe(recipe) {
    return recipe.map(function (spec) {
      return {
        model: spec.model,
        offset: spec.offset.slice(),
        rotation: spec.rotation.slice(),
        scale: spec.scale,
        tint: spec.tint.slice()
      };
    });
  }

  function shippedRecipes() {
    var out = {};
    DATA.parts.forEach(function (part) { out[part.id] = cloneRecipe(part.recipes); });
    return out;
  }

  var state = {
    tab: "parts",
    filterSlot: "all",
    query: "",
    partId: "barrel.long",
    detailFamily: "rifle",
    gunId: DATA.defaultGun,
    loadout: Object.assign({}, defaultStarter.items || {}),
    fitPartId: "barrel.long",
    fitFamily: "rifle",
    fitRecipes: shippedRecipes(),
    fitBaseText: DATA.configFile || "",
    fitEuler: {},
    fitStatus: "",
    fitImportName: "",
    fitAutoPreview: null,
    fitAutoTable: null
  };
  if (!byId[state.partId]) state.partId = DATA.parts[0].id;
  if (!byId[state.fitPartId]) state.fitPartId = state.partId;

  function esc(value) {
    return String(value === undefined || value === null ? "" : value)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function zeroSmall(value) {
    return Math.abs(value) < 1e-9 ? 0 : value;
  }

  function fmtNum(value, digits) {
    return zeroSmall(value).toFixed(digits);
  }

  function fmtM(value, digits) {
    return fmtNum(value, digits === undefined ? 3 : digits) + " m";
  }

  function fmtMm(value, digits) {
    return fmtNum(value * 1000, digits === undefined ? 1 : digits) + " mm";
  }

  function vecMm(vec) {
    return vec.map(function (value) { return fmtMm(value, 1); }).join(", ");
  }

  function vecM(vec) {
    return "[" + vec.map(function (value) { return fmtNum(value, 3); }).join(", ") + "]";
  }

  function vecShortMm(vec) {
    return "[" + vec.map(function (value) { return fmtNum(value * 1000, 0); }).join(", ") + "] mm";
  }

  function colorRgba(hex, alpha) {
    var clean = String(hex || "#888888").replace("#", "");
    if (clean.length === 3) {
      clean = clean[0] + clean[0] + clean[1] + clean[1] + clean[2] + clean[2];
    }
    var r = parseInt(clean.slice(0, 2), 16);
    var g = parseInt(clean.slice(2, 4), 16);
    var b = parseInt(clean.slice(4, 6), 16);
    return "rgba(" + r + "," + g + "," + b + "," + alpha + ")";
  }

  function tintHex(tint) {
    var channels = [tint[0], tint[1], tint[2]].map(function (value) {
      return Math.round(Math.max(0, Math.min(1, value)) * 255)
        .toString(16)
        .padStart(2, "0");
    });
    return "#" + channels.join("");
  }

  function getGun(id) {
    for (var i = 0; i < DATA.guns.length; i += 1) {
      if (DATA.guns[i].id === id) return DATA.guns[i];
    }
    return DATA.guns.filter(function (gun) { return gun.id === DATA.defaultGun; })[0] || DATA.guns[0];
  }

  function allowedPart(part, gun) {
    return Boolean(part && gun && gun.slots.indexOf(part.slot) !== -1 && gun.deny.indexOf(part.id) === -1);
  }

  function sanitizeLoadout(gun, loadout) {
    var out = {};
    Object.keys(loadout).forEach(function (slot) {
      var part = byId[loadout[slot]];
      if (part && allowedPart(part, gun)) out[slot] = part.id;
    });
    return out;
  }

  function syntheticFamilyGun(family) {
    var fam = DATA.families[family];
    return {
      id: "family-" + family,
      name: fam.label + " proxy",
      className: "proxy",
      classLabel: "Fit family proxy",
      family: family,
      familyIsProxy: true,
      slots: DATA.slots.slice(),
      deny: []
    };
  }

  function loadoutEntries(gun, loadout) {
    var out = [];
    DATA.slots.forEach(function (slot) {
      if (gun.slots.indexOf(slot) === -1) return;
      var part = byId[loadout[slot]];
      if (!part || !allowedPart(part, gun)) return;
      var fit = part.fits[gun.family];
      if (fit && fit.ok) out.push({ slot: slot, part: part, fit: fit });
    });
    return out;
  }

  /* Plain gun silhouette boxes, derived only from the proxy gun bounds. */
  function gunShapes(family) {
    if (TUNING && TUNING.gunShapes) return TUNING.gunShapes(family, DATA.families);
    return [];
  }

  function boundsCorners(box) {
    var out = [];
    [box.min[0], box.max[0]].forEach(function (x) {
      [box.min[1], box.max[1]].forEach(function (y) {
        [box.min[2], box.max[2]].forEach(function (z) {
          out.push([x, y, z]);
        });
      });
    });
    return out;
  }

  var EDGES = [
    [0, 1], [2, 3], [4, 5], [6, 7],
    [0, 2], [1, 3], [4, 6], [5, 7],
    [0, 4], [1, 5], [2, 6], [3, 7]
  ];

  var VIEWS = {
    side: { label: "Left side", axes: "X forward, Y up", u: function (p) { return p[0]; }, v: function (p) { return -p[1]; } },
    top: { label: "Top", axes: "X forward, Z width", u: function (p) { return p[0]; }, v: function (p) { return p[2]; } },
    front: { label: "Front", axes: "Z width, Y up", u: function (p) { return p[2]; }, v: function (p) { return -p[1]; } }
  };

  function hull2d(points) {
    if (points.length <= 2) return points.slice();
    var pts = points.map(function (p) { return [p[0], p[1]]; });
    pts.sort(function (a, b) { return a[0] - b[0] || a[1] - b[1]; });
    var dedup = [];
    pts.forEach(function (p) {
      if (!dedup.length || dedup[dedup.length - 1][0] !== p[0] || dedup[dedup.length - 1][1] !== p[1]) dedup.push(p);
    });
    if (dedup.length <= 2) return dedup;
    var cross = function (o, a, b) {
      return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    };
    var lower = [];
    dedup.forEach(function (p) {
      while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], p) <= 0) lower.pop();
      lower.push(p);
    });
    var upper = [];
    for (var i = dedup.length - 1; i >= 0; i -= 1) {
      var p = dedup[i];
      while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], p) <= 0) upper.pop();
      upper.push(p);
    }
    lower.pop();
    upper.pop();
    return lower.concat(upper);
  }

  function pointsAttr(points) {
    return points.map(function (p) {
      return fmtNum(p[0], 2) + "," + fmtNum(p[1], 2);
    }).join(" ");
  }

  function renderScene(options) {
    var view = VIEWS[options.view] || VIEWS.side;
    var family = options.family || "rifle";
    var parts = options.parts || [];
    var shapes = gunShapes(family);
    var allPoints = [];
    shapes.forEach(function (box) {
      boundsCorners(box).forEach(function (p) { allPoints.push(p); });
    });
    parts.forEach(function (entry) {
      if (!entry.fit || !entry.fit.models) return;
      entry.fit.models.forEach(function (model) {
        model.corners.forEach(function (p) { allPoints.push(p); });
      });
    });
    var us = allPoints.map(view.u);
    var vs = allPoints.map(view.v);
    var minU = Math.min.apply(null, us);
    var maxU = Math.max.apply(null, us);
    var minV = Math.min.apply(null, vs);
    var maxV = Math.max.apply(null, vs);
    var spanU = Math.max(maxU - minU, 0.01);
    var spanV = Math.max(maxV - minV, 0.01);
    var pad = options.thumb ? 13 : 20;
    var width = options.thumb ? 300 : 360;
    var height = options.thumb ? 180 : 220;
    var scale = Math.min((width - pad * 2) / spanU, (height - pad * 2) / spanV);
    var midU = (minU + maxU) / 2;
    var midV = (minV + maxV) / 2;
    function screen(point) {
      var u = view.u(point);
      var v = view.v(point);
      return [
        width / 2 + (u - midU) * scale,
        height / 2 + (v - midV) * scale
      ];
    }
    var out = [];
    out.push('<svg viewBox="0 0 ' + width + " " + height + '" role="img" aria-label="' + esc(options.label || (view.label + " view")) + '">');

    shapes.forEach(function (box) {
      var projected = boundsCorners(box).map(screen);
      var hull = hull2d(projected);
      out.push('<polygon points="' + pointsAttr(hull) + '" fill="' +
        (options.stock ? "rgba(148,163,184,0.30)" : "rgba(148,163,184,0.10)") +
        '" stroke="' + (options.stock ? "#a8b7ca" : "#607089") + '" stroke-width="' + (options.thumb ? 1.1 : 1.3) + '" stroke-linejoin="round"/>');
      if (!options.thumb) {
        EDGES.forEach(function (edge) {
          var a = projected[edge[0]];
          var b = projected[edge[1]];
          out.push('<line x1="' + fmtNum(a[0], 2) + '" y1="' + fmtNum(a[1], 2) + '" x2="' + fmtNum(b[0], 2) + '" y2="' + fmtNum(b[1], 2) + '" stroke="rgba(148,163,184,0.18)" stroke-width="0.8"/>');
        });
      }
    });

    parts.forEach(function (entry) {
      if (!entry.fit || !entry.fit.ok) return;
      var color = DATA.slotColors[entry.part.slot] || "#a9b4c2";
      entry.fit.models.forEach(function (model, index) {
        var projected = model.corners.map(screen);
        var hull = hull2d(projected);
        var alpha = entry.highlighted ? 0.72 : 0.52;
        if (options.thumb) alpha = 0.78;
        out.push('<polygon points="' + pointsAttr(hull) + '" fill="' + colorRgba(color, alpha) + '" stroke="' + color + '" stroke-width="' + (options.thumb ? 1.2 : 1.8) + '" stroke-linejoin="round"/>');
        if (!options.thumb) {
          EDGES.forEach(function (edge) {
            var a = projected[edge[0]];
            var b = projected[edge[1]];
            out.push('<line x1="' + fmtNum(a[0], 2) + '" y1="' + fmtNum(a[1], 2) + '" x2="' + fmtNum(b[0], 2) + '" y2="' + fmtNum(b[1], 2) + '" stroke="rgba(255,255,255,0.42)" stroke-width="0.9"/>');
          });
        }
        if (!options.thumb && entry.fit.models.length > 1) {
          var cx = 0;
          var cy = 0;
          projected.forEach(function (p) { cx += p[0]; cy += p[1]; });
          cx /= projected.length;
          cy /= projected.length;
          out.push('<circle cx="' + fmtNum(cx, 2) + '" cy="' + fmtNum(cy, 2) + '" r="8" fill="#0d1117" stroke="' + color + '" stroke-width="1.4"/>');
          out.push('<text x="' + fmtNum(cx, 2) + '" y="' + fmtNum(cy + 3.5, 2) + '" text-anchor="middle" font-size="10" font-family="system-ui,sans-serif" font-weight="700" fill="#e7edf5">' + (index + 1) + "</text>");
        }
      });
      if (!options.thumb && entry.fit.anchor) {
        var a = screen(entry.fit.anchor);
        out.push('<circle cx="' + fmtNum(a[0], 2) + '" cy="' + fmtNum(a[1], 2) + '" r="3" fill="none" stroke="' + color + '" stroke-width="1.6"/>');
        out.push('<line x1="' + fmtNum(a[0] - 6, 2) + '" y1="' + fmtNum(a[1], 2) + '" x2="' + fmtNum(a[0] + 6, 2) + '" y2="' + fmtNum(a[1], 2) + '" stroke="' + color + '" stroke-width="1"/>');
        out.push('<line x1="' + fmtNum(a[0], 2) + '" y1="' + fmtNum(a[1] - 6, 2) + '" x2="' + fmtNum(a[0], 2) + '" y2="' + fmtNum(a[1] + 6, 2) + '" stroke="' + color + '" stroke-width="1"/>');
      }
    });
    out.push("</svg>");
    return out.join("");
  }

  function partScene(part, family, view, thumb) {
    var fit = part.fits[family];
    if (!fit || !fit.ok) {
      return '<svg viewBox="0 0 360 200" role="img"><text x="180" y="104" text-anchor="middle" fill="#9aa9bd" font-size="13">Fit failed: ' + esc(fit ? fit.error : "no data") + "</text></svg>";
    }
    return renderScene({
      family: family,
      view: view,
      thumb: Boolean(thumb),
      label: part.id + " " + VIEWS[view].label.toLowerCase() + " view on " + family + " proxy gun",
      parts: [{ part: part, fit: fit, highlighted: true }]
    });
  }

  function loadoutScene(gun, loadout, view, stock) {
    var entries = stock ? [] : loadoutEntries(gun, loadout);
    return renderScene({
      family: gun.family,
      view: view,
      stock: stock,
      label: stock ? ("Stock " + gun.name + " silhouette") : ("Fitted " + gun.name + " " + VIEWS[view].label.toLowerCase() + " view"),
      parts: entries
    });
  }

  function slotChip(slot) {
    var color = DATA.slotColors[slot] || "#a9b4c2";
    return '<span class="chip" style="color:' + color + '"><span class="dot"></span>' + esc(slot) + "</span>";
  }

  function modelSummary(part) {
    var first = part.recipes[0].model;
    if (part.recipes.length === 1) return first;
    return first + " +" + (part.recipes.length - 1) + " more";
  }

  function fitMini(part, family) {
    var fit = part.fits[family];
    if (!fit || !fit.ok) return "no fit data";
    return "×" + fmtNum(fit.uniformScale, 2) + " · Δ " + vecShortMm(fit.localOrigin) +
      " · flush " + fmtNum(fit.flushDistance * 1000, 2) + " mm";
  }

  function coverageLine() {
    if (DATA.coverage && DATA.coverage.line) return DATA.coverage.line;
    var total = 0, real = 0;
    Object.keys(DATA.modelCatalog).forEach(function (name) {
      total += 1;
      if (DATA.modelCatalog[name].source === "real") real += 1;
    });
    return real + " of " + total + " models have real boxes";
  }

  function partSourceCounts(part) {
    var counts = { real: 0, proxy: 0 };
    part.recipes.forEach(function (spec) {
      var entry = DATA.modelCatalog[spec.model];
      if (entry && entry.source === "real") counts.real += 1;
      else counts.proxy += 1;
    });
    return counts;
  }

  function partBoxSummary(part) {
    var counts = partSourceCounts(part);
    if (counts.proxy === 0) return "real box";
    if (counts.real === 0) return "proxy box";
    return counts.real + " real, " + counts.proxy + " proxy";
  }

  function fitReadoutPanel(part, family) {
    var fit = part.fits[family];
    if (!fit || !fit.ok) {
      return '<div class="panel readout"><h3>Fit readout</h3><p class="note">No fit: ' + esc(fit ? fit.error : "missing data") + "</p></div>";
    }
    var sourceCounts = { proxy: 0, real: 0 };
    part.recipes.forEach(function (spec) {
      var entry = DATA.modelCatalog[spec.model];
      if (entry && entry.source === "real") sourceCounts.real += 1;
      else sourceCounts.proxy += 1;
    });
    var axisName = fit.flushAxis === 0 ? "X (mount axis)" : "Y (mount axis)";
    var html = '<aside class="panel readout" aria-label="Fit readout">';
    html += "<h3>Fit readout</h3>";
    html += '<div class="readout-grid">';
    html += '<div class="stat"><div class="label">Scale</div><div class="value">×' + fmtNum(fit.uniformScale, 4) + "</div><div class=\"detail\">raw ×" + fmtNum(fit.rawScale, 4) +
      " · clamp " + fmtNum(fit.lowScale, 2) + "–" + fmtNum(fit.highScale, 2) + (fit.clamped ? " · clamped" : " · inside clamp") + "</div></div>";
    html += '<div class="stat"><div class="label">Offset from anchor</div><div class="value">' + vecMm(fit.localOrigin) + "</div><div class=\"detail\">" + vecM(fit.localOrigin) + "</div></div>";
    html += '<div class="stat"><div class="label">Flush distance</div><div class="value">' + fmtNum(fit.flushDistance * 1000, 3) + " mm</div><div class=\"detail\">mounting face gap on " + axisName + "</div></div>";
    html += "</div>";
    html += '<p class="mini" style="color:var(--muted);font-size:0.74rem;margin:0">Family: <strong>' + esc(DATA.families[family].label) + " proxy</strong>. Anchor [" + fit.anchor.map(function (v) { return fmtNum(v, 3); }).join(", ") +
      "] m. Bounds: " + (sourceCounts.proxy ? sourceCounts.proxy + " proxy" : "") + (sourceCounts.proxy && sourceCounts.real ? " + " : "") + (sourceCounts.real ? sourceCounts.real + " real" : "") + " model box(es).</p>";
    html += "</aside>";
    return html;
  }

  function modelCards(part, family) {
    var fit = part.fits[family];
    var html = '<div class="model-block"><h3>Recipe models and fitted boxes</h3><div class="model-list">';
    if (!fit || !fit.ok) {
      html += '<p class="empty">No model fit data for this family.</p></div></div>';
      return html;
    }
    fit.models.forEach(function (model, index) {
      var spec = part.recipes[index];
      var box = DATA.modelCatalog[model.name] || {};
      var source = box.source || model.boundsSource || "proxy";
      html += '<article class="model-card">';
      html += "<h4>" + (index + 1) + ". " + esc(model.name) + ' <span class="badge ' + esc(source) + '">' + esc(source) + " box</span></h4>";
      html += '<div class="mono" style="color:var(--muted)">key 0x' + esc(model.key) + " · " + esc(box.group || "?") + " / " + esc(box.runtimeGroup || "?") + "</div>";
      html += "<dl>";
      html += "<dt>" + (source === "real" ? "Real box from game dump" : "Proxy box estimate") + "</dt><dd>" + esc((box.dims || []).map(function (v) { return fmtNum(v, 3); }).join(" × ")) + " m" +
        "<br>min [" + (box.min || []).map(function (v) { return fmtNum(v, 3); }).join(", ") + "] max [" + (box.max || []).map(function (v) { return fmtNum(v, 3); }).join(", ") + "]</dd>";
      html += "<dt>Input offset</dt><dd>" + vecM(spec.offset) + " (" + vecMm(spec.offset) + ")</dd>";
      html += "<dt>Input rotation</dt><dd>[" + spec.rotation.map(function (v) { return fmtNum(v, 6); }).join(", ") + "]</dd>";
      html += "<dt>Recipe scale</dt><dd>×" + fmtNum(spec.scale, 4) + "</dd>";
      html += "<dt>Fitted scale</dt><dd>×" + fmtNum(model.scale[0], 4) + " (uniform × recipe scale)</dd>";
      html += "<dt>Tint</dt><dd><span class=\"swatch\" style=\"background:" + tintHex(spec.tint) + "\"></span>[" + spec.tint.map(function (v) { return fmtNum(v, 2); }).join(", ") + "]</dd>";
      html += "<dt>Fitted origin</dt><dd>" + vecMm(model.localOrigin) + " from anchor</dd>";
      html += "<dt>World box</dt><dd>min [" + model.worldMin.map(function (v) { return fmtNum(v, 3); }).join(", ") + "] max [" + model.worldMax.map(function (v) { return fmtNum(v, 3); }).join(", ") + "] m</dd>";
      html += "</dl></article>";
    });
    html += "</div></div>";
    return html;
  }

  function renderPartsPage() {
    var app = document.getElementById("app");
    var counts = {};
    DATA.parts.forEach(function (part) { counts[part.slot] = (counts[part.slot] || 0) + 1; });
    var chips = '<button type="button" class="filter-chip" data-slot="all" aria-pressed="' + (state.filterSlot === "all") + '">All ' + DATA.parts.length + "</button>";
    DATA.slots.forEach(function (slot) {
      chips += '<button type="button" class="filter-chip" data-slot="' + esc(slot) + '" aria-pressed="' + (state.filterSlot === slot) + '" style="color:' + DATA.slotColors[slot] + '">' + esc(slot) + " " + (counts[slot] || 0) + "</button>";
    });
    app.innerHTML =
      '<div class="page-head"><div><h2>All 58 parts</h2><p class="sub">One thumbnail per fitted part on a plain rifle proxy outline. Press a card for three views, the assembled loadout and the full fit readout.</p></div></div>' +
      '<p class="coverage-line" id="coverage-line"><strong>' + esc(coverageLine()) + '</strong> · each model row is marked real or proxy.</p>' +
      '<p class="note">Real boxes come from the in-game dump (<code>bolt-on-model-boxes.json</code>); proxy boxes are hand-sized estimates. Fit maths ports shape.rs line for line (float64 vs the game\'s float32); gun boxes are proxies, so readouts are indicative.</p>' +
      '<div class="filters" role="search"><input type="search" id="part-search" value="' + esc(state.query) + '" placeholder="Search part id, model, slot…" aria-label="Search parts">' + chips + "</div>" +
      '<div class="parts-grid" id="parts-grid"></div>';
    var grid = document.getElementById("parts-grid");
    var resultCount = document.createElement("p");
    resultCount.className = "sub";
    resultCount.id = "parts-count";
    app.insertBefore(resultCount, grid);

    function fillGrid() {
      var query = state.query.trim().toLowerCase();
      var visible = DATA.parts.filter(function (part) {
        if (state.filterSlot !== "all" && part.slot !== state.filterSlot) return false;
        if (!query) return true;
        var haystack = [part.id, part.slot, part.displayName, part.description].concat(
          part.recipes.map(function (spec) { return spec.model; })
        ).join(" ").toLowerCase();
        return haystack.indexOf(query) !== -1;
      });
      resultCount.textContent = visible.length + " of " + DATA.parts.length + " parts" + (state.filterSlot === "all" ? "" : " · " + state.filterSlot);
      if (!visible.length) {
        grid.innerHTML = '<p class="empty">No part matches that search.</p>';
        return;
      }
      grid.innerHTML = visible.map(function (part) {
        var color = DATA.slotColors[part.slot];
        var fit = part.fits.rifle;
        return '<a class="card" href="#part/' + encodeURIComponent(part.id) + '" title="' + esc(part.slot + " · " + part.id + " · " + part.recipes.map(function (spec) { return spec.model; }).join(", ")) + '">' +
          '<div class="thumb">' + partScene(part, "rifle", "side", true) + "</div>" +
          '<div class="card-body"><div class="row">' + slotChip(part.slot) + '<span class="count">' + part.recipes.length + (part.recipes.length === 1 ? " model" : " models") + " · " + esc(partBoxSummary(part)) + "</span></div>" +
          '<div class="pid">' + esc(part.id) + "</div>" +
          '<div class="model">' + esc(modelSummary(part)) + "</div>" +
          '<div class="mini" style="color:' + color + '">×' + (fit && fit.ok ? fmtNum(fit.uniformScale, 2) : "?") + " · flush " + (fit && fit.ok ? fmtNum(fit.flushDistance * 1000, 2) : "?") + " mm</div>" +
          '<div class="mini">' + (fit && fit.ok ? "Δ " + vecShortMm(fit.localOrigin) : "no fit") + "</div>" +
          "</div></a>";
      }).join("");
    }
    fillGrid();

    var search = document.getElementById("part-search");
    search.addEventListener("input", function () {
      state.query = search.value;
      fillGrid();
    });
    Array.prototype.forEach.call(app.querySelectorAll(".filter-chip"), function (button) {
      button.addEventListener("click", function () {
        state.filterSlot = button.getAttribute("data-slot");
        Array.prototype.forEach.call(app.querySelectorAll(".filter-chip"), function (other) {
          other.setAttribute("aria-pressed", other === button ? "true" : "false");
        });
        fillGrid();
      });
    });
  }

  function renderPartDetail() {
    var part = byId[state.partId] || DATA.parts[0];
    var family = state.detailFamily;
    if (!DATA.families[family]) family = "rifle";
    state.detailFamily = family;
    var gun = getGun(state.gunId);
    var assembledGun = gun;
    if (!allowedPart(part, gun) || !part.fits[gun.family] || !part.fits[gun.family].ok) {
      assembledGun = syntheticFamilyGun(family);
    }
    var assembledLoadout = {};
    loadoutEntries(assembledGun, state.loadout).forEach(function (entry) {
      assembledLoadout[entry.slot] = entry.part.id;
    });
    if (allowedPart(part, assembledGun)) {
      assembledLoadout[part.slot] = part.id;
    } else if (assembledGun.id !== gun.id && assembledGun.slots.indexOf(part.slot) !== -1) {
      assembledLoadout[part.slot] = part.id;
    }
    var familyOptions = Object.keys(DATA.families).map(function (name) {
      return '<option value="' + esc(name) + '"' + (name === family ? " selected" : "") + ">" + esc(DATA.families[name].label) + "</option>";
    }).join("");
    var modelNames = part.recipes.map(function (spec) { return spec.model; }).join(", ");
    var partLabel = part.slot + " · " + part.id + " · " + modelNames;
    var views = ["side", "top", "front"].map(function (viewKey) {
      var view = VIEWS[viewKey];
      return '<figure class="view"><div class="canvas">' + partScene(part, family, viewKey, false) + "</div>" +
        "<figcaption><strong>" + esc(view.label) + "</strong><span>" + esc(view.axes) + "</span></figcaption>" +
        '<div class="view-meta">' + esc(partLabel) + "</div></figure>";
    }).join("");
    var assembledModels = loadoutEntries(assembledGun, assembledLoadout).map(function (entry) {
      return entry.part.id + " (" + entry.part.recipes.map(function (spec) { return spec.model; }).join(" + ") + ")";
    }).join(" · ");

    var app = document.getElementById("app");
    app.innerHTML =
      '<div class="breadcrumb"><a href="#parts">All parts</a> / ' + esc(part.id) + "</div>" +
      '<div class="page-head"><div><h2>' + esc(part.displayName) + ' <span class="mono" style="font-weight:400;color:var(--muted)">' + esc(part.id) + "</span></h2>" +
      '<div class="part-head">' + slotChip(part.slot) + '<span class="count">' + part.recipes.length + (part.recipes.length === 1 ? " model" : " models") + "</span>" +
      (partSourceCounts(part).real ? '<span class="badge real">' + partSourceCounts(part).real + ' real</span>' : '') +
      (partSourceCounts(part).proxy ? '<span class="badge proxy">' + partSourceCounts(part).proxy + ' proxy</span>' : '') + '</div>' +
      '<p class="part-desc">' + esc(part.description || "") + "</p></div></div>" +
      '<div class="controls-row"><label for="family-select">Preview family</label><select id="family-select">' + familyOptions + "</select>" +
      '<span class="sub">Fit rule: ' + esc(family) + " proxy gun box · " + esc(part.recipes.length) + " recipe model(s)</span></div>" +
      '<div class="part-layout"><div>' +
      '<div class="view-grid">' + views +
      '<figure class="view assembled"><div class="canvas">' + loadoutScene(assembledGun, assembledLoadout, "side", false) + "</div>" +
      '<figcaption><strong>Assembled loadout on ' + esc(assembledGun.name) + "</strong><span>" +
      (assembledGun.id === gun.id ? "whole selected loadout, this part included" : "this part does not fit " + esc(gun.name) + "; using " + esc(family) + " family proxy") +
      ' · <a href="#gun">open fitted gun</a></span></figcaption>' +
      '<div class="view-meta">Loadout: ' + esc(assembledModels) + "</div></figure>" +
      "</div>" + modelCards(part, family) + "</div>" +
      fitReadoutPanel(part, family) + "</div>";

    var familySelect = document.getElementById("family-select");
    familySelect.addEventListener("change", function () {
      state.detailFamily = familySelect.value;
      renderPartDetail();
    });
  }

  function renderGunPage() {
    var gun = getGun(state.gunId);
    state.loadout = sanitizeLoadout(gun, state.loadout);
    var slotOptions = DATA.slots.filter(function (slot) {
      return gun.slots.indexOf(slot) !== -1;
    }).map(function (slot) {
      var current = state.loadout[slot] || "";
      var options = '<option value="">Stock / none</option>' + partsBySlot[slot].filter(function (part) {
        return allowedPart(part, gun);
      }).map(function (part) {
        return '<option value="' + esc(part.id) + '"' + (part.id === current ? " selected" : "") + ">" + esc(part.id) + " — " + esc(part.displayName) + "</option>";
      }).join("");
      return '<div class="slot-pick"><label for="pick-' + esc(slot) + '">' + slotChip(slot) + "</label>" +
        '<select id="pick-' + esc(slot) + '" data-slot="' + esc(slot) + '">' + options + "</select></div>";
    }).join("");

    var classGroups = {};
    DATA.guns.forEach(function (entry) {
      if (!classGroups[entry.classLabel]) classGroups[entry.classLabel] = [];
      classGroups[entry.classLabel].push(entry);
    });
    var gunOptions = Object.keys(classGroups).map(function (label) {
      return '<optgroup label="' + esc(label) + '">' + classGroups[label].map(function (entry) {
        return '<option value="' + esc(entry.id) + '"' + (entry.id === gun.id ? " selected" : "") + ">" + esc(entry.name) + "</option>";
      }).join("") + "</optgroup>";
    }).join("");

    var entries = loadoutEntries(gun, state.loadout);
    var summary = entries.map(function (entry) {
      return '<a class="summary-card" href="#part/' + encodeURIComponent(entry.part.id) + '">' +
        '<div class="row">' + slotChip(entry.slot) + "</div>" +
        '<div class="id">' + esc(entry.part.id) + "</div>" +
        '<div class="nums">' + esc(entry.part.recipes.map(function (spec) { return spec.model; }).join(", ")) + "</div>" +
        '<div class="nums">' + esc(fitMini(entry.part, gun.family)) + " · " + entry.fit.models.length + " box(es)</div></a>";
    }).join("");

    var stockTopFront = ["top", "front"].map(function (viewKey) {
      return '<figure class="view"><div class="canvas">' + loadoutScene(gun, state.loadout, viewKey, false) + "</div>" +
        '<figcaption><strong>Fitted ' + esc(VIEWS[viewKey].label.toLowerCase()) + '</strong><span>whole loadout</span></figcaption></figure>' +
        '<figure class="view"><div class="canvas">' + loadoutScene(gun, {}, viewKey, true) + "</div>" +
        '<figcaption><strong>Stock ' + esc(VIEWS[viewKey].label.toLowerCase()) + '</strong><span>silhouette</span></figcaption></figure>';
    }).join("");

    var app = document.getElementById("app");
    app.innerHTML =
      '<div class="page-head"><div><h2>Fitted gun beside stock silhouette</h2>' +
      '<p class="sub">Pick any of the 59 guns, choose its fitted parts, and compare the whole loadout with the stock outline.</p></div></div>' +
      '<p class="coverage-line" id="coverage-line"><strong>' + esc(coverageLine()) + '</strong> · each model row is marked real or proxy.</p>' +
      '<p class="note">Gun class and slot fit come from <code>assets/guns/guns.json</code>. Gun outline boxes are proxies; model boxes follow the coverage line above. A launcher has no fit family and uses the shotgun proxy, and the stun gun uses the pistol proxy. No stock part is drawn on the stock silhouette.</p>' +
      '<div class="gun-layout">' +
      '<section class="panel"><div class="gun-picker-row"><label for="gun-select"><strong>Gun</strong></label>' +
      '<select id="gun-select">' + gunOptions + "</select>" +
      '<span class="sub">' + esc(gun.classLabel) + " · fit family " + esc(DATA.families[gun.family].label) + (gun.familyIsProxy ? " (proxy for this class)" : "") + "</span></div></section>" +
      '<div class="compare-grid">' +
      '<figure class="view"><div class="canvas">' + loadoutScene(gun, state.loadout, "side", false) + "</div>" +
      '<figcaption><strong>Fitted loadout</strong><span>' + esc(gun.name) + " · " + entries.length + " part(s)</span></figcaption></figure>" +
      '<figure class="view"><div class="canvas">' + loadoutScene(gun, {}, "side", true) + "</div>" +
      '<figcaption><strong>Stock gun silhouette</strong><span>' + esc(gun.name) + " · no parts</span></figcaption></figure>" +
      "</div>" +
      '<section class="panel"><h3>Fitted set (' + esc(gun.name) + ")</h3>" +
      '<div class="loadout-grid">' + slotOptions + "</div>" +
      '<div class="summary-list" style="margin-top:12px">' + (summary || '<p class="empty">No fitted parts selected. Choose parts above.</p>') + "</div></section>" +
      '<section><h3>Top and front comparison</h3><div class="compare-grid">' + stockTopFront + "</div></section>" +
      "</div>";

    var gunSelect = document.getElementById("gun-select");
    gunSelect.addEventListener("change", function () {
      state.gunId = gunSelect.value;
      state.loadout = sanitizeLoadout(getGun(state.gunId), state.loadout);
      renderGunPage();
    });
    Array.prototype.forEach.call(app.querySelectorAll(".slot-pick select"), function (select) {
      select.addEventListener("change", function () {
        var slot = select.getAttribute("data-slot");
        if (select.value) state.loadout[slot] = select.value;
        else delete state.loadout[slot];
        renderGunPage();
      });
    });
  }

  function fitEulerKey(partId, index) {
    return partId + ":" + index;
  }

  function fitEuler(part, index) {
    var key = fitEulerKey(part.id, index);
    if (!state.fitEuler[key]) {
      state.fitEuler[key] = TUNING.eulerDegreesFromQuaternion(state.fitRecipes[part.id][index].rotation);
    }
    return state.fitEuler[key];
  }

  function slotLimitText(slot) {
    var limits = DATA.rules.slotScaleLimits;
    var pair = limits[slot] || limits.other || [0.25, 2.5];
    return fmtNum(pair[0], 2) + " to " + fmtNum(pair[1], 2);
  }

  function fitControlValue(part, index, kind, axis) {
    var spec = state.fitRecipes[part.id][index];
    if (kind === "offset") return spec.offset[axis];
    if (kind === "rot") return fitEuler(part, index)[axis];
    return spec.scale;
  }

  function syncFitInputs(part) {
    Array.prototype.forEach.call(document.querySelectorAll(".fit-control"), function (input) {
      var index = Number(input.getAttribute("data-model"));
      var kind = input.getAttribute("data-kind");
      var axis = Number(input.getAttribute("data-axis") || "0");
      var value = fitControlValue(part, index, kind, axis);
      input.value = kind === "offset" || kind === "scale" ? fmtNum(value, 4) : fmtNum(value, 1);
    });
  }

  function fitWarningHtml(evaluated) {
    if (!evaluated.ok) {
      return '<p class="fit-warn bad">Fit failed: ' + esc(evaluated.error) + "</p>";
    }
    if (!evaluated.warnings.length) {
      return '<p class="fit-warn good">No box warnings. The part meets the gun proxy and its models do not overlap.</p>';
    }
    return evaluated.warnings.map(function (warning) {
      return '<p class="fit-warn bad">' + esc(warning) + "</p>";
    }).join("");
  }

  function previewRecipeFor(part, family) {
    if (state.fitAutoPreview && state.fitAutoPreview.partId === part.id && state.fitAutoPreview.family === family) {
      return state.fitAutoPreview.recipe;
    }
    return null;
  }

  function currentFitRecipe(part, family) {
    return previewRecipeFor(part, family) || state.fitRecipes[part.id];
  }

  function fitReadoutHtml(part, evaluated, recipe) {
    if (!evaluated.ok) return "<p class=\"empty\">No fit result.</p>";
    var fit = evaluated.fit;
    var lowHigh = DATA.rules.slotScaleLimits[part.slot] || DATA.rules.slotScaleLimits.other;
    var boxes = TUNING.boxSource(recipe || state.fitRecipes[part.id], DATA);
    return '<div class="readout-grid">' +
      '<div class="stat"><div class="label">Fitted scale</div><div class="value">×' + fmtNum(fit.uniformScale, 3) + '</div><div class="detail">raw ×' + fmtNum(fit.rawScale, 3) + (fit.clamped ? " · clamped" : " · inside limit") + '</div></div>' +
      '<div class="stat"><div class="label">Slot limit</div><div class="value">' + fmtNum(lowHigh[0], 2) + " to " + fmtNum(lowHigh[1], 2) + '</div><div class="detail">shared with the mod</div></div>' +
      '<div class="stat"><div class="label">Flush gap</div><div class="value">' + fmtNum(fit.flushDistance * 1000, 2) + ' mm</div><div class="detail">mount face to slot anchor</div></div>' +
      "</div>" +
      '<p class="fit-source ' + esc(boxes.kind) + '" id="fit-box-source"><strong>' + esc(boxes.label) + '.</strong> ' + esc(boxes.note) + '</p>';
  }

  function fitPreviewHtml(part, family, recipeOverride) {
    var recipe = recipeOverride || currentFitRecipe(part, family);
    var evaluated = TUNING.evaluatePart(part, family, recipe, DATA, FIT);
    var body = function (view) {
      if (!evaluated.ok) {
        return '<svg viewBox="0 0 420 240" role="img"><text x="210" y="124" text-anchor="middle" fill="#ffb4a8" font-size="13">Fit failed: ' + esc(evaluated.error) + "</text></svg>";
      }
      var html = renderScene({
        family: family,
        view: view,
        label: part.id + " " + VIEWS[view].label.toLowerCase() + " view on " + family + " proxy gun",
        parts: [{ part: part, fit: evaluated.fit, highlighted: true }]
      });
      return html;
    };
    return "<div class=\"fit-preview-grid\"><figure class=\"view\"><div class=\"canvas\" id=\"fit-side\">" + body("side") + "</div><figcaption><strong>Left side</strong><span>gun and part share one scale</span></figcaption></figure>" +
      "<figure class=\"view\"><div class=\"canvas\" id=\"fit-top\">" + body("top") + "</div><figcaption><strong>Top</strong><span>check width and rail line-up</span></figcaption></figure>" +
      "<figure class=\"view\"><div class=\"canvas\" id=\"fit-front\">" + body("front") + "</div><figcaption><strong>Front</strong><span>check height and centring</span></figcaption></figure></div>" +
      "<div class=\"panel readout\"><h3>Fit readout</h3><div id=\"fit-readout\">" + fitReadoutHtml(part, evaluated, recipe) + "</div><div id=\"fit-warnings\">" + fitWarningHtml(evaluated) + "</div></div>";
  }

  function renderFitControls(part) {
    var limits = DATA.rules.slotScaleLimits[part.slot] || DATA.rules.slotScaleLimits.other;
    var html = "";
    state.fitRecipes[part.id].forEach(function (spec, index) {
      var box = DATA.modelCatalog[spec.model] || {};
      var euler = fitEuler(part, index);
      function slider(kind, axis, min, max, step, label, value, digits) {
        return '<label class="fit-field"><span>' + label + '</span>' +
          '<input type="range" class="fit-control fit-range" data-model="' + index + '" data-kind="' + kind + '" data-axis="' + axis + '" min="' + min + '" max="' + max + '" step="' + step + '" value="' + fmtNum(value, digits) + '">' +
          '<input type="number" class="fit-control fit-number" data-model="' + index + '" data-kind="' + kind + '" data-axis="' + axis + '" min="' + min + '" max="' + max + '" step="' + step + '" value="' + fmtNum(value, digits) + '" aria-label="' + esc(label + ' ' + (index + 1)) + '"></label>';
      }
      html += '<article class="model-card fit-card" data-model-index="' + index + '">';
      html += "<h4>" + (index + 1) + ". " + esc(spec.model) + ' <span class="badge ' + esc(box.source || "proxy") + '">' + esc(box.source || "proxy") + " box</span></h4>";
      html += '<div class="mono" style="color:var(--muted)">offset in metres · rotation in degrees · scale ×' + fmtNum(spec.scale, 2) + " · slot limit " + esc(slotLimitText(part.slot)) + "</div>";
      html += '<div class="fit-axis"><strong>Offset (m)</strong>' + slider("offset", 0, -0.5, 0.5, 0.001, "X forward", spec.offset[0], 4) + slider("offset", 1, -0.5, 0.5, 0.001, "Y up", spec.offset[1], 4) + slider("offset", 2, -0.5, 0.5, 0.001, "Z width", spec.offset[2], 4);
      html += "</div><div class=\"fit-axis\"><strong>Rotation (degrees)</strong>" + slider("rot", 0, -180, 180, 0.5, "X pitch", euler[0], 1) + slider("rot", 1, -180, 180, 0.5, "Y yaw", euler[1], 1) + slider("rot", 2, -180, 180, 0.5, "Z roll", euler[2], 1);
      html += "</div><div class=\"fit-axis\"><strong>Scale</strong>" + slider("scale", 0, limits[0], limits[1], 0.01, "Recipe scale", spec.scale, 3) + "</div></article>";
    });
    return html;
  }

  function updateFitInputs(part) {
    var html = renderFitControls(part);
    var controls = document.getElementById("fit-controls");
    if (controls) controls.innerHTML = html;
    bindFitControls(part);
    syncFitInputs(part);
  }

  function updateFitLive(part, family) {
    var recipe = currentFitRecipe(part, family);
    var evaluated = TUNING.evaluatePart(part, family, recipe, DATA, FIT);
    var preview = document.getElementById("fit-preview");
    if (preview) preview.innerHTML = fitPreviewHtml(part, family, recipe);
    var warnings = document.getElementById("fit-warnings");
    if (warnings) warnings.innerHTML = fitWarningHtml(evaluated);
    var readout = document.getElementById("fit-readout");
    if (readout) readout.innerHTML = fitReadoutHtml(part, evaluated, recipe);
    var summary = document.getElementById("fit-scale-summary");
    if (summary) {
      summary.textContent = evaluated.ok
        ? "Fitted scale ×" + fmtNum(evaluated.fit.uniformScale, 3) + (evaluated.fit.clamped ? " (clamped by slot limit)" : " (inside slot limit)")
        : "Fit failed";
    }
  }

  function bindFitControls(part) {
    var family = state.fitFamily;
    Array.prototype.forEach.call(document.querySelectorAll(".fit-control"), function (input) {
      input.addEventListener("input", function () {
        var index = Number(input.getAttribute("data-model"));
        var kind = input.getAttribute("data-kind");
        var axis = Number(input.getAttribute("data-axis") || "0");
        var value = Number(input.value);
        if (!Number.isFinite(value)) return;
        var recipe = state.fitRecipes[part.id];
        if (kind === "offset") {
          recipe[index].offset[axis] = value;
        } else if (kind === "scale") {
          recipe[index].scale = value;
        } else if (kind === "rot") {
          var euler = fitEuler(part, index).slice();
          euler[axis] = value;
          state.fitEuler[fitEulerKey(part.id, index)] = euler;
          recipe[index].rotation = TUNING.quaternionFromEulerDegrees(euler[0], euler[1], euler[2]);
        }
        state.fitRecipes[part.id] = TUNING.clampRecipe(part.slot, recipe, DATA.rules.slotScaleLimits);
        if (state.fitAutoPreview) {
          state.fitAutoPreview = null;
          var autoBar = document.getElementById("fit-auto-preview");
          if (autoBar) autoBar.innerHTML = "";
        }
        syncFitInputs(part);
        updateFitLive(part, family);
      });
    });
  }

  function downloadText(filename, text) {
    var blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    var url = URL.createObjectURL(blob);
    var link = document.createElement("a");
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
  }

  function autoPreviewBarHtml(part, family) {
    var preview = previewRecipeFor(part, family);
    if (!preview) {
      return "";
    }
    var result = state.fitAutoPreview.result;
    var clampText = result.clampHits.length ? result.clampHits.join("; ") : "none";
    var warnText = result.warnings.length ? result.warnings.length + " warning(s)" : "no warnings";
    return '<div class="auto-bar" id="fit-auto-bar"><div><strong>Auto-fit preview — not kept yet</strong>' +
      '<p class="sub">' + esc(result.boxes.label) + " · clamp hit: " + esc(clampText) + " · " + esc(warnText) + '</p></div>' +
      '<div class="auto-actions"><button type="button" id="fit-auto-keep">Keep it</button>' +
      '<button type="button" id="fit-auto-discard" class="ghost">Discard</button></div></div>';
  }

  function autoTableHtml(batch) {
    if (!batch) {
      return "";
    }
    var counts = batch.counts;
    var html = '<section class="panel auto-table" id="fit-auto-table"><h3>Auto-fit all parts on the ' + esc(batch.family) + ' proxy</h3>' +
      '<p class="sub">' + counts.total + " parts: " + counts.real + " real boxes, " + counts.proxy + " proxy boxes (guess), " + counts.mixed + " mixed; " + counts.clamped + " with a clamp hit; " + counts.warned + " with a warning.</p>" +
      '<div class="table-wrap auto-wide"><table><thead><tr><th>Part</th><th>Slot</th><th>Boxes</th><th>Clamp hit</th><th>Warning</th></tr></thead><tbody>';
    batch.rows.forEach(function (row) {
      var boxCell = row.ok
        ? '<span class="badge ' + (row.boxKind === "real" ? "real" : "proxy") + '">' + esc(row.boxesLabel) + "</span>"
        : "—";
      var clampCell = row.ok ? (row.clampHits.length ? row.clampHits.join("; ") : "None") : "—";
      var warningCell = row.ok
        ? (row.warnings.length ? row.warnings.join(" ") : "None")
        : "Fit failed: " + row.error;
      html += '<tr class="auto-row-' + (row.boxKind === "real" ? "real" : "proxy") + '"><td><span class="mono">' + esc(row.id) + "</span></td><td>" + esc(row.slot) + "</td><td>" + boxCell + "</td><td>" + esc(clampCell) + "</td><td>" + esc(warningCell) + "</td></tr>";
    });
    html += '</tbody></table></div>';
    html += '<div class="auto-narrow" aria-label="Auto-fit all parts, one part per block">';
    batch.rows.forEach(function (row) {
      var boxCell = row.ok
        ? '<span class="badge ' + (row.boxKind === "real" ? "real" : "proxy") + '">' + esc(row.boxesLabel) + "</span>"
        : "—";
      var clampCell = row.ok ? (row.clampHits.length ? row.clampHits.join("; ") : "None") : "—";
      var warningCell = row.ok
        ? (row.warnings.length ? row.warnings.join(" ") : "None")
        : "Fit failed: " + row.error;
      html += '<article class="auto-card auto-row-' + (row.boxKind === "real" ? "real" : "proxy") + '">' +
        '<h4 class="mono">' + esc(row.id) + '</h4>' +
        '<p><span class="auto-label">Slot:</span> ' + esc(row.slot) + '</p>' +
        '<p><span class="auto-label">Boxes:</span> ' + boxCell + '</p>' +
        '<p><span class="auto-label">Clamp:</span> ' + esc(clampCell) + '</p>' +
        '<p><span class="auto-label">Warning:</span> ' + esc(warningCell) + '</p>' +
        '</article>';
    });
    html += '</div>' +
      '<div class="actions"><button type="button" id="fit-export-all-button">Download tuned config-attachment-models.toml</button></div></section>';
    return html;
  }

  function clearFitEulerFor(partId) {
    Object.keys(state.fitEuler).forEach(function (key) {
      if (key.indexOf(partId + ":") === 0) delete state.fitEuler[key];
    });
  }

  function renderFitPage() {
    var part = byId[state.fitPartId] || byId[state.partId] || DATA.parts[0];
    state.fitPartId = part.id;
    var family = state.fitFamily;
    if (!DATA.families[family]) family = "rifle";
    state.fitFamily = family;
    var partOptions = DATA.slots.map(function (slot) {
      return '<optgroup label="' + esc(slot) + '">' + partsBySlot[slot].map(function (entry) {
        return '<option value="' + esc(entry.id) + '"' + (entry.id === part.id ? " selected" : "") + '>' + esc(entry.id) + " — " + esc(entry.displayName) + "</option>";
      }).join("") + "</optgroup>";
    }).join("");
    var familyOptions = Object.keys(DATA.families).map(function (name) {
      return '<option value="' + esc(name) + '"' + (name === family ? " selected" : "") + ">" + esc(DATA.families[name].label) + " proxy</option>";
    }).join("");
    var app = document.getElementById("app");
    app.innerHTML =
      '<div class="page-head"><div><h2>Offline fit editor</h2><p class="sub">Move, turn and scale every recipe model, see the gun and part together to scale, then export a ready config file. Auto-fit works out the values from the model boxes; you preview them first and keep them when they look right.</p></div></div>' +
      '<p class="coverage-line"><strong>Shared slot limits: ' + esc(slotLimitText(part.slot)) + '</strong> · values stay inside the range the mod uses. <strong>' + esc(coverageLine()) + '</strong></p>' +
      '<div class="fit-layout">' +
      '<aside class="panel fit-side"><h3>Part</h3><label for="fit-part">Part to tune</label><select id="fit-part">' + partOptions + '</select>' +
      '<label for="fit-family">Gun preview</label><select id="fit-family">' + familyOptions + '</select>' +
      '<div class="fit-actions"><button type="button" id="fit-auto-button">Auto-fit</button>' +
      '<button type="button" id="fit-auto-all-button">Auto-fit all parts</button>' +
      '<button type="button" id="fit-import-button">Import config-attachment-models.toml</button><input type="file" id="fit-import" accept=".toml,text/plain" style="display:none">' +
      '<button type="button" id="fit-export-button">Download config-attachment-models.toml</button>' +
      '<p class="sub">If the tuned part is not selected in <code>config.toml</code>, the export also downloads a ready <code>config.toml</code>.</p>' +
      '<button type="button" id="fit-reset-button">Reset all to shipped values</button></div>' +
      '<p class="sub" id="fit-status">' + esc(state.fitStatus || 'Drop the downloaded file into mods\\Bolt-On\\ and restart.') + '</p>' +
      '<p class="sub">Fit values live in <code>config-attachment-models.toml</code>. The mod clamps the final fit scale to the slot limit; the editor clamps recipe scale to the same limit and normalises rotation.</p>' +
      '<p class="sub"><strong id="fit-scale-summary"></strong></p></aside>' +
      '<div class="fit-main"><div id="fit-auto-preview">' + autoPreviewBarHtml(part, family) + '</div>' +
      '<div id="fit-preview">' + fitPreviewHtml(part, family, currentFitRecipe(part, family)) + '</div>' +
      '<div class="model-block"><h3>Recipe models</h3><div id="fit-controls">' + renderFitControls(part) + '</div></div>' +
      autoTableHtml(state.fitAutoTable) +
      '</div>' +
      '</div>';

    var partSelect = document.getElementById("fit-part");
    partSelect.addEventListener("change", function () {
      state.fitPartId = partSelect.value;
      state.partId = state.fitPartId;
      state.fitStatus = "";
      state.fitAutoPreview = null;
      renderFitPage();
    });
    var familySelect = document.getElementById("fit-family");
    familySelect.addEventListener("change", function () {
      state.fitFamily = familySelect.value;
      state.fitAutoPreview = null;
      state.fitAutoTable = null;
      renderFitPage();
    });
    document.getElementById("fit-auto-button").addEventListener("click", function () {
      var result = TUNING.autoFitPart(part, family, DATA, FIT, state.fitRecipes[part.id]);
      if (!result.ok) {
        state.fitAutoPreview = null;
        state.fitStatus = "Auto-fit failed for " + part.id + ": " + result.error;
        renderFitPage();
        return;
      }
      state.fitAutoPreview = { partId: part.id, family: family, recipe: result.recipe, result: result };
      state.fitStatus = "Auto-fit preview ready for " + part.id + ". Check the three views and the warnings, then press Keep it to fill the sliders.";
      renderFitPage();
    });
    var keepButton = document.getElementById("fit-auto-keep");
    if (keepButton) {
      keepButton.addEventListener("click", function () {
        var preview = state.fitAutoPreview;
        if (!preview || preview.partId !== part.id) return;
        state.fitRecipes = TUNING.withAutoFitRecipe(state.fitRecipes, part.id, preview.recipe);
        clearFitEulerFor(part.id);
        state.fitAutoPreview = null;
        state.fitStatus = "Kept auto-fit for " + part.id + ". The sliders now hold these values; adjust by hand if needed.";
        renderFitPage();
      });
    }
    var discardButton = document.getElementById("fit-auto-discard");
    if (discardButton) {
      discardButton.addEventListener("click", function () {
        state.fitAutoPreview = null;
        state.fitStatus = "Auto-fit preview discarded. The recipe is unchanged.";
        renderFitPage();
      });
    }
    document.getElementById("fit-auto-all-button").addEventListener("click", function () {
      var batch = TUNING.autoFitAll(DATA.parts, family, state.fitRecipes, DATA, FIT);
      state.fitRecipes = batch.recipes;
      state.fitAutoTable = batch;
      state.fitAutoPreview = null;
      state.fitEuler = {};
      state.fitStatus = "Auto-fit all parts on the " + family + " proxy: " + batch.counts.total + " parts, " + batch.counts.proxy + " use proxy boxes (guess), " + batch.counts.mixed + " mixed, " + batch.counts.clamped + " with a clamp hit. Download the tuned config-attachment-models.toml to keep.";
      renderFitPage();
    });
    document.getElementById("fit-import-button").addEventListener("click", function () {
      document.getElementById("fit-import").click();
    });
    document.getElementById("fit-import").addEventListener("change", function (event) {
      var file = event.target.files && event.target.files[0];
      if (!file) return;
      var reader = new FileReader();
      reader.onload = function () {
        try {
          var parsed = TUNING.parseModelsToml(String(reader.result));
          var imported = shippedRecipes();
          parsed.rows.forEach(function (row) {
            if (byId[row.key]) imported[row.key] = cloneRecipe(row.recipe);
          });
          state.fitRecipes = imported;
          state.fitBaseText = parsed.source;
          state.fitEuler = {};
          state.fitAutoPreview = null;
          state.fitAutoTable = null;
          state.fitImportName = file.name;
          state.fitStatus = "Imported " + parsed.rows.length + " row(s) from " + file.name + ".";
          renderFitPage();
        } catch (error) {
          state.fitStatus = "Import failed: " + error.message;
          renderFitPage();
        }
      };
      reader.readAsText(file);
    });
    document.getElementById("fit-reset-button").addEventListener("click", function () {
      state.fitRecipes = shippedRecipes();
      state.fitBaseText = DATA.configFile || "";
      state.fitEuler = {};
      state.fitAutoPreview = null;
      state.fitAutoTable = null;
      state.fitStatus = "Reset to shipped values.";
      state.fitImportName = "";
      renderFitPage();
    });
    function exportTuned() {
      var recipes = {};
      DATA.parts.forEach(function (entry) {
        recipes[entry.id] = TUNING.clampRecipe(entry.slot, state.fitRecipes[entry.id], DATA.rules.slotScaleLimits);
      });
      var modelsText = TUNING.writeModelsToml(state.fitBaseText || DATA.configFile || "", recipes);
      var names = ["config-attachment-models.toml"];
      downloadText("config-attachment-models.toml", modelsText);
      var configResult = TUNING.updateConfigItems(DATA.configTomlFile || "", part.id);
      if (configResult.changed) {
        downloadText("config.toml", configResult.text);
        names.push("config.toml");
      }
      state.fitStatus = "Exported " + names.join(" and ") + ". Drop them into mods\\Bolt-On\\ and restart.";
      var status = document.getElementById("fit-status");
      if (status) status.textContent = state.fitStatus;
    }
    document.getElementById("fit-export-button").addEventListener("click", exportTuned);
    var exportAll = document.getElementById("fit-export-all-button");
    if (exportAll) exportAll.addEventListener("click", exportTuned);
    bindFitControls(part);
    updateFitLive(part, family);
  }

  function parseHash() {
    var hash = decodeURIComponent((location.hash || "").replace(/^#/, ""));
    if (hash.indexOf("part/") === 0) {
      state.tab = "part";
      var id = hash.slice(5);
      if (byId[id]) state.partId = id;
    } else if (hash.indexOf("gun") === 0) {
      state.tab = "gun";
    } else if (hash.indexOf("fit") === 0) {
      state.tab = "fit";
      var fitId = hash.slice(4).replace(/^\//, "");
      if (byId[fitId]) state.fitPartId = fitId;
    } else {
      state.tab = "parts";
    }
  }

  function updateChrome() {
    Array.prototype.forEach.call(document.querySelectorAll(".nav a"), function (link) {
      var target = link.getAttribute("data-nav");
      var current = state.tab === "part" ? "parts" : state.tab;
      if (target === current) link.setAttribute("aria-current", "page");
      else link.removeAttribute("aria-current");
    });
    document.getElementById("accuracy-note").textContent =
      "Accuracy: " + coverageLine() + ". Gun comparison boxes are proxies; real model boxes come from the in-game dump and proxy rows stay estimates. Fit uses the mod's shape.rs maths, but scale, offset and flush readouts are not in-game measurements. Tint is preview-only; the game has no verified tint call.";
    document.getElementById("foot").innerHTML =
      "Built offline from <code>config-attachment-models.toml</code>, <code>model_key.rs</code> and <code>shape.rs</code>. " +
      DATA.parts.length + " parts · " + DATA.parts.reduce(function (sum, part) { return sum + part.recipes.length; }, 0) +
      " recipe models · " + DATA.guns.length + " guns. No network, no CDN, no server.";
  }

  function render() {
    parseHash();
    updateChrome();
    if (state.tab === "part") renderPartDetail();
    else if (state.tab === "gun") renderGunPage();
    else if (state.tab === "fit") renderFitPage();
    else renderPartsPage();
  }

  window.addEventListener("hashchange", render);
  if (!location.hash) location.hash = "#parts";
  render();
})();
