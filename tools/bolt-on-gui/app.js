/* Bolt-On attachment screen: page wiring only. The maths live in logic.js and
 * the 3D view lives in viewer.js, which only bolt-on-3d.html loads. */

(function () {
  "use strict";

  var CATALOGUE = readCatalogue();
  if (!CATALOGUE) {
    return;
  }

  var ICONS = readIcons();
  var STARTERS = [];
  var GUNS = readGuns();
  var FINISHES = window.BoltOnFinishes || null;
  var BUILDS = window.BoltOnBuilds || null;
  var SHARE = window.BoltOnShare || null;
  var LOGIC = window.BoltOnLogic;
  if (!LOGIC) {
    document.body.textContent = "logic.js did not load.";
    return;
  }
  var mod = LOGIC.make(CATALOGUE);
  var FIELDS = LOGIC.FIELDS;
  var BASE = LOGIC.BASE;
  var ABSOLUTE = LOGIC.ABSOLUTE;
  var LOWER_IS_BETTER = LOGIC.LOWER_IS_BETTER;
  var STORE_KEY = "bolt-on-loadout-v1";
  var FAMILIES = (BUILDS && BUILDS.FAMILIES) || ["pistol", "smg", "rifle", "sniper", "lmg", "shotgun"];
  // The stand-in rifle shown for each gun family. The fit rules do not change:
  // they still come from the family table in catalogue.json.
  var RIFLE_BY_FAMILY = {
    pistol: "carbine",
    smg: "carbine",
    rifle: "rifle",
    lmg: "rifle",
    sniper: "marksman",
    shotgun: "marksman"
  };
  var PAINT_TINT = {
    "paint.olive": [0.36, 0.4, 0.24],
    "paint.worn": [0.52, 0.5, 0.44]
  };

  var state = loadState();
  var store = makeBuildStore();
  var preview = null;
  var selectedPart = null;
  var pickerSlot = null;
  // What touched the page last. A tap on a part row fits it; a mouse click
  // keeps previewing it, as before.
  var lastPointerType = "mouse";
  document.addEventListener(
    "pointerdown",
    function (event) {
      lastPointerType = event.pointerType || "mouse";
    },
    true
  );
  var view = { canvas: null, viewer: null, mounts: null };

  // The shot sound state. It is set up here, before bind() runs, because the
  // rows and the saved settings are read on the way in.
  var SYNTH = window.BoltOnSynth || null;
  var soundIndex = null;
  var soundRows = {};
  var soundMade = 0;
  var soundShots = 0;
  var soundContext = null;
  var soundBuffers = {};
  var soundSource = null;
  var soundGain = null;
  var soundPlaying = null;
  var soundPlays = 0;
  var soundStops = 0;

  var els = {
    gun: document.getElementById("gun"),
    family: document.getElementById("family"),
    stance: document.getElementById("stance"),
    rounds: document.getElementById("rounds"),
    slots: document.getElementById("slots"),
    stats: document.getElementById("stats"),
    compareHead: document.getElementById("compare-head"),
    compareBar: document.getElementById("compare-bar"),
    compareName: document.getElementById("compare-name"),
    comparePrice: document.getElementById("compare-price"),
    compareFit: document.getElementById("compare-fit"),
    compareClear: document.getElementById("compare-clear"),
    changes: document.getElementById("changes"),
    net: document.getElementById("net"),
    price: document.getElementById("price"),
    conflict: document.getElementById("conflict"),
    status: document.getElementById("status"),
    exportButton: document.getElementById("export"),
    copyButton: document.getElementById("copy"),
    resetButton: document.getElementById("reset"),
    exportBox: document.getElementById("export-box"),
    exportText: document.getElementById("export-text"),
    picker: document.getElementById("picker"),
    pickerTitle: document.getElementById("picker-title"),
    pickerList: document.getElementById("picker-list"),
    pickerClose: document.getElementById("picker-close"),
    zoomIn: document.getElementById("zoom-in"),
    zoomOut: document.getElementById("zoom-out"),
    partsPanel: document.getElementById("parts-panel"),
    partsToggle: document.getElementById("parts-toggle"),
    partsClose: document.getElementById("parts-close"),
    partsScrim: document.getElementById("parts-scrim"),
    partCard: document.getElementById("part-card"),
    partCardIcon: document.getElementById("part-card-icon"),
    partCardName: document.getElementById("part-card-name"),
    partCardLine: document.getElementById("part-card-line"),
    partCardDesc: document.getElementById("part-card-desc"),
    finishAll: document.getElementById("finish-all"),
    finishAllPick: document.getElementById("finish-all-pick"),
    finishReset: document.getElementById("finish-reset"),
    buildName: document.getElementById("build-name"),
    buildSave: document.getElementById("build-save"),
    buildList: document.getElementById("build-list"),
    buildCount: document.getElementById("builds-count"),
    buildStatus: document.getElementById("build-status"),
    buildText: document.getElementById("build-text"),
    buildCopy: document.getElementById("build-copy"),
    buildRead: document.getElementById("build-read"),
    shareBuild: document.getElementById("share-build"),
    shareCode: document.getElementById("share-code"),
    shareCopy: document.getElementById("share-copy"),
    shareLength: document.getElementById("share-length"),
    shareStatus: document.getElementById("share-status"),
    shareInput: document.getElementById("share-input"),
    shareRead: document.getElementById("share-read"),
    shareLoad: document.getElementById("share-load"),
    sharePreview: document.getElementById("share-preview"),
    shareMessage: document.getElementById("share-message"),
    sounds: document.getElementById("sounds"),
    soundList: document.getElementById("sound-list"),
    soundVolume: document.getElementById("sound-volume"),
    soundMute: document.getElementById("sound-mute"),
    soundPick: document.getElementById("sound-pick"),
    soundNote: document.getElementById("sound-note"),
    soundDerived: document.getElementById("sound-derived"),
    soundFire: document.getElementById("sound-fire")
  };
  var rifleButtons = document.querySelectorAll(".rifle");

  // ---- Where the page is. The loading test reads these back, and
  // docs/GUIDE.md#offline-editor-and-load-times quotes the same names.
  var marks = {};
  var iconSheetApplied = false;

  function mark(name) {
    if (marks[name] !== undefined) {
      return;
    }
    var now =
      window.performance && window.performance.now ? window.performance.now() : Date.now();
    marks[name] = Math.round(now * 10) / 10;
  }
  mark("script");

  // The starters are checked against the catalogue, which needs every table
  // above to be in place already.
  STARTERS = readStarters();

  // A gallery picture: ?build=<starter id>&shot=1 opens one starter build with
  // the page chrome hidden, so a headless screenshot is just the gun. The guide
  // is built from those pictures.
  var shot = readShot();
  if (shot) {
    state = shotState(shot.build);
    if (shot.hide) {
      document.body.classList.add("shot");
    }
  }

  bind();
  buildMounts();
  render();
  mark("list");

  // The gun waits for the first paint. The layout, the mount list and the sheet
  // are on screen and clickable before any model is decoded, and the gun joins
  // them two frames later.
  var nextFrame = window.requestAnimationFrame
    ? function (run) {
        window.requestAnimationFrame(run);
      }
    : function (run) {
        setTimeout(run, 16);
      };
  nextFrame(function () {
    nextFrame(initView);
  });

  window.BoltOnPage = {
    marks: marks,
    ready: function () {
      return Boolean(view.viewer);
    },
    icons: function () {
      return iconSheetApplied;
    },
    viewer: function () {
      return view.viewer;
    },
    applyIcons: applyIconSheet,
    // The current build, and the share code, for the tests.
    build: function () {
      return JSON.parse(
        JSON.stringify({
          family: state.family,
          gun: state.gun,
          rifle: state.rifle,
          stance: state.stance,
          rounds: state.rounds,
          items: state.items,
          finishes: state.finishes,
          sound: state.sound
        })
      );
    },
    share: function () {
      return { code: shareCode, ready: shareReady ? shareReady.name : null };
    },
    // The shot sounds, for the tests: the rows, what is playing, and the two
    // settings that must survive a reload.
    sound: function () {
      var derived = soundNow();
      return {
        rows: soundIndex ? soundIndex.length : 0,
        playing: soundPlaying,
        plays: soundPlays,
        stops: soundStops,
        // How many clips the synth has made. None before the first play.
        made: soundMade,
        decoded: soundMade > 0,
        volume: state.volume,
        muted: state.muted,
        picked: state.sound,
        derived: derived ? derived.case : null,
        target: derived,
        gun: state.gun
      };
    },
    // The same steps a player takes, for the tests: pick a gun, fit a part,
    // press Fire.
    pickGun: function (id) {
      setGun(id);
    },
    fitPart: function (id) {
      fit(id);
    },
    fire: function () {
      fireSound();
    },
    setSoundVolume: function (value) {
      setVolume(value, true);
    },
    toggleSoundMute: function () {
      setMuted(!state.muted, true);
    }
  };

  /// The icon sheet: one picture and one rectangle per part, written in by
  /// build.js and build-3d.js.
  function readIcons() {
    var node = document.getElementById("icon-data");
    if (!node) {
      return null;
    }
    try {
      var data = JSON.parse(node.textContent || "{}");
      if (!data || !data.sheet || !data.icons || !data.cell) {
        return null;
      }
      return data;
    } catch (error) {
      return null;
    }
  }

  /// The sheet is a 112 KB picture. The page hands it to CSS after the gun is
  /// drawn, or as soon as a part row is opened. Until then a row shows its dark
  /// plate as a placeholder, so nothing is blank and nothing is blocked.
  function applyIconSheet() {
    if (iconSheetApplied || !ICONS) {
      return false;
    }
    document.documentElement.style.setProperty("--icon-sheet", 'url("' + ICONS.sheet + '")');
    iconSheetApplied = true;
    mark("icons");
    return true;
  }

  function applyIconsSoon() {
    if (iconSheetApplied || !ICONS) {
      return;
    }
    if (window.requestIdleCallback) {
      window.requestIdleCallback(
        function () {
          applyIconSheet();
        },
        { timeout: 700 }
      );
      return;
    }
    setTimeout(applyIconSheet, 150);
  }

  /// The starter builds, written into the page by build.js and build-3d.js.
  /// Each one is checked against the catalogue before it can be shown, so a
  /// starter that names a part that is gone does not reach the list.
  function readStarters() {
    var node = document.getElementById("starter-builds");
    if (!node || !BUILDS) {
      return [];
    }
    try {
      var data = JSON.parse(node.textContent || "{}");
      var checked = BUILDS.checkList(data.builds, buildContext());
      return checked.ok ? checked.builds : [];
    } catch (error) {
      return [];
    }
  }

  /// The starter build named in the address bar, and whether the page should
  /// show only its gun view. No query string means a normal page.
  function readShot() {
    var query = "";
    try {
      query = window.location.search || "";
    } catch (error) {
      return null;
    }
    if (query.length < 2) {
      return null;
    }
    var params = {};
    query.replace(/^\?/, "").split("&").forEach(function (pair) {
      var at = pair.indexOf("=");
      var key = at === -1 ? pair : pair.slice(0, at);
      var value = at === -1 ? "" : pair.slice(at + 1);
      params[decodeURIComponent(key)] = decodeURIComponent(value);
    });
    if (!params.build) {
      return null;
    }
    var build = STARTERS.filter(function (entry) {
      return entry.id === params.build;
    })[0];
    if (!build) {
      return null;
    }
    return { build: build, hide: params.shot === "1" };
  }

  /// A page state for one starter build, without touching the saved loadout.
  function shotState(build) {
    var out = defaults();
    out.family = build.family;
    out.rifle = build.rifle || RIFLE_BY_FAMILY[build.family] || out.rifle;
    out.stance = build.stance;
    out.rounds = build.rounds;
    out.items = Object.assign({}, build.items);
    out.finishes = Object.assign({}, build.finishes);
    return out;
  }

  /// Place one part's picture in a node, at `size` pixels square.
  function iconStyle(node, id, size) {
    if (!node || !ICONS || !ICONS.icons[id]) {
      return false;
    }
    var rect = ICONS.icons[id];
    var scale = size / ICONS.cell;
    node.style.width = size + "px";
    node.style.height = size + "px";
    node.style.backgroundSize = ICONS.width * scale + "px " + ICONS.height * scale + "px";
    node.style.backgroundPosition =
      -rect.x * scale + "px " + -rect.y * scale + "px";
    return true;
  }

  function iconNode(className, id, size) {
    var node = document.createElement("span");
    node.className = "icon " + className;
    node.setAttribute("aria-hidden", "true");
    return iconStyle(node, id, size) ? node : null;
  }

  function readCatalogue() {
    var node = document.getElementById("catalogue-data");
    if (!node) {
      document.body.textContent = "The catalogue block is missing from index.html. Run node embed.js.";
      return null;
    }
    try {
      var data = JSON.parse(node.textContent);
      if (!data || !Array.isArray(data.items) || !Array.isArray(data.slots)) {
        throw new Error("catalogue has no items or slots");
      }
      // The gun registry rides beside the catalogue in a block of its own. A
      // page without it keeps the family-only rules, as before.
      var registry = document.getElementById("gun-registry");
      if (registry) {
        var guns = JSON.parse(registry.textContent || "null");
        if (guns && Array.isArray(guns.guns) && guns.classes) {
          data.guns = guns;
        }
      }
      return data;
    } catch (error) {
      document.body.textContent = "The catalogue block is not valid JSON: " + error.message;
      return null;
    }
  }

  /// The three rifles and their mount tables, written in by build-3d.js. The
  /// mount tables are small and come in one block; each rifle's bytes have a
  /// block of their own and are only read when that rifle is shown.
  function readGuns() {
    var node = document.getElementById("gun-index");
    if (!node) {
      node = document.getElementById("gun-data");
    }
    if (!node) {
      return null;
    }
    try {
      var data = JSON.parse(node.textContent || "{}");
      // The page has the mount tables alone, under `gun-index`; an older build
      // had them wrapped with the bytes under `gun-data`. Both read the same.
      var index = data && data.index ? data.index : data;
      if (!index || !Array.isArray(index.rifles)) {
        return null;
      }
      return { index: index, models: (data && data.models) || {} };
    } catch (error) {
      return null;
    }
  }

  function rifleIds() {
    if (!GUNS) {
      return [];
    }
    return GUNS.index.rifles.map(function (entry) {
      return entry.id;
    });
  }

  function base64Bytes(text) {
    var raw = window.atob(text);
    var out = new Uint8Array(raw.length);
    for (var i = 0; i < raw.length; i += 1) {
      out[i] = raw.charCodeAt(i);
    }
    return out;
  }

  /// One model block, unpacked on first use. Each model has a block of its own,
  /// and every block is gzipped base64: the 1.86 MB of plain base64 became
  /// 365 KB, which is most of what a slow disk had to read for this page.
  function unpackBlock(node) {
    if (!node) {
      return Promise.resolve(null);
    }
    var text = node.textContent || "";
    if (!text) {
      return Promise.resolve(null);
    }
    if ((node.getAttribute("data-pack") || "") !== "gzip") {
      return Promise.resolve(text);
    }
    if (!window.DecompressionStream) {
      return Promise.resolve(null);
    }
    var stream = new Blob([base64Bytes(text)])
      .stream()
      .pipeThrough(new window.DecompressionStream("gzip"));
    return new Response(stream).arrayBuffer().then(
      function (buffer) {
        return new Uint8Array(buffer);
      },
      function () {
        return null;
      }
    );
  }

  function readPartModel(id) {
    return unpackBlock(document.getElementById("model-" + id));
  }

  function readRifleModel(id) {
    var node = document.getElementById("gun-" + id);
    if (!node && GUNS && GUNS.models && GUNS.models[id]) {
      return Promise.resolve(GUNS.models[id]);
    }
    return unpackBlock(node);
  }

  function defaults() {
    return {
      family: "rifle",
      // A gun from the registry, or null: then the parts fit the family, as
      // they always did.
      gun: null,
      rifle: "rifle",
      stance: "aim",
      rounds: 30,
      items: {},
      finishes: {},
      // The sound settings: the volume, the mute, and the sound picked for
      // this build. They live in the same saved state, so a reload keeps them.
      volume: 0.7,
      muted: false,
      sound: null,
      soundMutes: {}
    };
  }

  function loadState() {
    var raw = null;
    try {
      raw = window.localStorage.getItem(STORE_KEY);
    } catch (error) {
      return defaults();
    }
    if (!raw) {
      return defaults();
    }
    try {
      var saved = JSON.parse(raw);
      var out = defaults();
      if (FAMILIES.indexOf(saved.family) !== -1) {
        out.family = saved.family;
      }
      var savedGun = typeof saved.gun === "string" ? mod.gun(saved.gun) : null;
      if (savedGun) {
        out.gun = savedGun.id;
        if (savedGun.family) {
          out.family = savedGun.family;
        }
      }
      if (rifleIds().indexOf(saved.rifle) !== -1) {
        out.rifle = saved.rifle;
      } else {
        out.rifle = RIFLE_BY_FAMILY[out.family] || out.rifle;
      }
      if (LOGIC.STANCES.indexOf(saved.stance) !== -1) {
        out.stance = saved.stance;
      }
      if (Number.isFinite(saved.rounds) && saved.rounds >= 1) {
        out.rounds = Math.floor(saved.rounds);
      }
      if (saved.items && typeof saved.items === "object") {
        CATALOGUE.slots.forEach(function (slot) {
          var id = saved.items[slot];
          if (typeof id === "string" && mod.fits(id, mod.targetOf(out))) {
            out.items[slot] = id;
          }
        });
      }
      if (saved.finishes && typeof saved.finishes === "object" && FINISHES) {
        out.finishes = FINISHES.normalize(saved.finishes, out.items);
      }
      if (Number.isFinite(saved.volume)) {
        out.volume = Math.max(0, Math.min(1, saved.volume));
      }
      if (typeof saved.muted === "boolean") {
        out.muted = saved.muted;
      }
      if (typeof saved.sound === "string") {
        out.sound = saved.sound;
      }
      if (saved.soundMutes && typeof saved.soundMutes === "object") {
        Object.keys(saved.soundMutes).forEach(function (id) {
          if (saved.soundMutes[id] === true) {
            out.soundMutes[id] = true;
          }
        });
      }
      return out;
    } catch (error) {
      return defaults();
    }
  }

  function saveState() {
    try {
      window.localStorage.setItem(STORE_KEY, JSON.stringify(state));
    } catch (error) {
      /* A private window can refuse storage. The editor still works. */
    }
  }

  function bind() {
    buildGunPicker();
    els.family.value = state.family;
    els.stance.value = state.stance;
    els.rounds.value = String(state.rounds || 30);

    Array.prototype.forEach.call(rifleButtons, function (button) {
      button.addEventListener("click", function () {
        pickRifle(button.getAttribute("data-rifle"));
      });
    });
    syncRifleButtons();
    bindFinishes();
    bindSounds();
    bindShare();
    bindBuilds();
    bindPartsPanel();
    openFromHash();

    els.family.addEventListener("change", function () {
      state.family = els.family.value;
      // A picked gun of another family no longer applies.
      var picked = state.gun ? mod.gun(state.gun) : null;
      if (picked && picked.family !== state.family) {
        state.gun = null;
      }
      if (RIFLE_BY_FAMILY[state.family] && !state.gun) {
        state.rifle = RIFLE_BY_FAMILY[state.family];
      }
      dropUnfit();
      stopSound();
      dropPreview();
      persistAndRender();
    });

    if (els.gun) {
      els.gun.addEventListener("change", function () {
        setGun(els.gun.value || null);
      });
    }

    els.stance.addEventListener("change", function () {
      state.stance = els.stance.value;
      persistAndRender();
    });

    els.rounds.addEventListener("input", function () {
      var value = Number(els.rounds.value);
      state.rounds = Number.isFinite(value) && value >= 1 ? Math.floor(value) : null;
      persistAndRender();
    });

    els.resetButton.addEventListener("click", function () {
      state.items = {};
      state.finishes = {};
      state.rounds = 30;
      stopSound();
      els.rounds.value = "30";
      dropPreview();
      persistAndRender();
      setStatus("Reset. Every mount is stock again.");
    });

    els.exportButton.addEventListener("click", exportConfig);
    els.copyButton.addEventListener("click", copySummary);
    els.pickerClose.addEventListener("click", closePicker);
    els.compareClear.addEventListener("click", dropPreview);
    els.compareFit.addEventListener("click", function () {
      if (preview) {
        fit(preview);
      }
    });

    if (els.zoomIn) {
      els.zoomIn.addEventListener("click", function () {
        zoomBy(1);
      });
    }
    if (els.zoomOut) {
      els.zoomOut.addEventListener("click", function () {
        zoomBy(-1);
      });
    }

    document.addEventListener("keydown", function (event) {
      if (event.key === "Escape") {
        if (!els.picker.hidden) {
          closePicker();
        } else {
          dropPreview();
        }
      }
    });
  }

  // ---- The gun picker. Every gun on the list, grouped by class. Picking one
  // fits the parts to that gun; "Any" keeps the old family-only rule.

  function buildGunPicker() {
    if (!els.gun) {
      return;
    }
    els.gun.textContent = "";
    var any = document.createElement("option");
    any.value = "";
    any.textContent = "Any gun in the family";
    els.gun.appendChild(any);
    var registry = CATALOGUE.guns;
    if (!registry) {
      els.gun.disabled = true;
      return;
    }
    Object.keys(registry.classes).forEach(function (name) {
      var group = document.createElement("optgroup");
      group.label = registry.classes[name].name;
      registry.guns.forEach(function (entry) {
        if (entry.class !== name) {
          return;
        }
        var option = document.createElement("option");
        option.value = entry.id;
        option.textContent = entry.name;
        group.appendChild(option);
      });
      els.gun.appendChild(group);
    });
    els.gun.value = state.gun || "";
  }

  /// Take every fitted part off that the current gun or family refuses, and
  /// say which and why. The sheet, the price and the export then match what
  /// the view draws.
  function dropUnfit() {
    var removed = [];
    var target = mod.targetOf(state);
    CATALOGUE.slots.forEach(function (slot) {
      var id = state.items[slot];
      if (id && !mod.fits(id, target)) {
        removed.push({ id: id, why: mod.refusal(id, target) });
        delete state.items[slot];
        delete state.finishes[slot];
      }
    });
    if (selectedPart && !mod.fits(selectedPart, target)) {
      selectedPart = null;
    }
    return removed;
  }

  function setGun(id) {
    var picked = id ? mod.gun(id) : null;
    state.gun = picked ? picked.id : null;
    if (picked) {
      if (picked.family) {
        state.family = picked.family;
        els.family.value = state.family;
      }
      state.rifle = picked.placeholder;
    } else if (RIFLE_BY_FAMILY[state.family]) {
      state.rifle = RIFLE_BY_FAMILY[state.family];
    }
    if (els.gun) {
      els.gun.value = state.gun || "";
    }
    var removed = dropUnfit();
    stopSound();
    preview = null;
    persistAndRender();
    var line;
    if (picked) {
      line = "Picked the " + picked.name + " (" + picked.className.toLowerCase() + ").";
      line += " The 3D view shows the " + picked.placeholder + " stand-in, not a model of this gun.";
    } else {
      line = "No gun picked: the parts fit the " + state.family + " family.";
    }
    if (removed.length) {
      line +=
        " Removed " +
        removed
          .map(function (entry) {
            var item = mod.byId[entry.id];
            return (item ? item.name : entry.id) + " (" + entry.why.split("): ").pop() + ")";
          })
          .join(", ") +
        ".";
    }
    setStatus(line);
  }

  /// The small switch over the gun: carbine, rifle, marksman.
  function pickRifle(id) {
    if (!id || id === state.rifle) {
      return;
    }
    state.rifle = id;
    persistAndRender();
    var entry = GUNS ? GUNS.index.rifles.filter(function (rifle) {
      return rifle.id === id;
    })[0] : null;
    setStatus("Showing the " + (entry ? entry.name.toLowerCase() : id) + ". The parts re-seat on it.");
  }

  function syncRifleButtons() {
    Array.prototype.forEach.call(rifleButtons, function (button) {
      var on = button.getAttribute("data-rifle") === state.rifle;
      button.classList.toggle("on", on);
      button.setAttribute("aria-pressed", on ? "true" : "false");
    });
  }

  function zoomBy(steps) {
    if (!view.viewer) {
      return;
    }
    view.viewer.zoom(steps);
    placeMounts();
  }

  /// The ten mount buttons over the gun. They belong to the page, not to the
  /// view, so they are built with the rest of the first screen and stay
  /// clickable while the gun is still being drawn.
  function buildMounts() {
    view.mounts = document.getElementById("mounts");
    if (!view.mounts || view.mounts.children.length) {
      return;
    }
    CATALOGUE.slots.forEach(function (slot) {
      var button = document.createElement("button");
      button.type = "button";
      button.className = "mount";
      button.setAttribute("data-slot", slot);
      button.setAttribute("aria-label", "Fit a part to the " + slot);
      var plus = document.createElement("span");
      plus.className = "plus";
      plus.textContent = "+";
      var name = document.createElement("span");
      name.className = "mount-name";
      name.textContent = slot;
      button.appendChild(plus);
      button.appendChild(name);
      button.addEventListener("click", function () {
        openPicker(slot);
      });
      view.mounts.appendChild(button);
    });
  }

  /// The gun view. Runs after the first paint, and decodes only the rifle on
  /// screen and the parts already fitted.
  function initView() {
    if (view.viewer) {
      return;
    }
    view.canvas = document.getElementById("view-canvas");
    if (!view.canvas || !window.BoltOnViewer) {
      setLoading(false);
      return;
    }
    if (
      !window.DecompressionStream &&
      document.querySelector('script[data-pack="gzip"]')
    ) {
      setLoading(false);
      showViewNote(
        "This browser cannot unpack the model blocks. Every part still fits from the list."
      );
      return;
    }
    try {
      view.viewer = window.BoltOnViewer.create(view.canvas, {
        readModel: readPartModel,
        readRifle: readRifleModel,
        gunIndex: GUNS ? GUNS.index : null,
        rifle: state.rifle,
        parts: state.items,
        finishes: FINISHES ? FINISHES.list() : [],
        paint: state.items.paint || null,
        tintFor: function (id) {
          return PAINT_TINT[id] || null;
        }
      });
    } catch (error) {
      setLoading(false);
      showViewNote("The 3D view did not start (" + error.message + "). The list still fits every part.");
      return;
    }

    mark("gun");
    setLoading(false);
    buildMounts();

    ["pointermove", "pointerup", "pointerleave"].forEach(function (type) {
      view.canvas.addEventListener(type, placeMounts);
    });
    view.canvas.addEventListener("wheel", placeMounts, { passive: true });
    window.addEventListener("resize", function () {
      if (!view.viewer) {
        return;
      }
      view.viewer.resize();
      placeMounts();
    });
    view.viewer.resize();
    placeMounts();
    applyIconsSoon();
  }

  /// Take the small line away once the gun is there. It is never the only
  /// thing on screen: the part list and the sheet are drawn before it.
  function setLoading(on) {
    var node = document.getElementById("view-loading");
    if (!node) {
      return;
    }
    if (on) {
      node.hidden = false;
      return;
    }
    node.hidden = true;
    if (node.parentNode) {
      node.parentNode.removeChild(node);
    }
  }

  function showViewNote(text) {
    var node = document.getElementById("view-fallback");
    if (!node) {
      return;
    }
    node.hidden = false;
    node.textContent = text;
  }

  function placeMounts() {
    if (!view.viewer || !view.mounts) {
      return;
    }
    // On a tablet the mounts are a row of tabs under the gun, not markers on
    // it, so every one of them shows and nothing depends on the view angle.
    // A finger layout makes the strip a bar along the foot of the screen, so
    // any position but the desktop overlay counts as tabs.
    var asTabs = window.getComputedStyle(view.mounts).position !== "absolute";
    Array.prototype.forEach.call(view.mounts.children, function (button) {
      var slot = button.getAttribute("data-slot");
      var item = mod.byId[state.items[slot]];
      var fitted = Boolean(item && item.slot !== "paint");
      button.classList.toggle("has", fitted);
      button.querySelector(".plus").textContent = fitted ? "\u2713" : "+";
      button.querySelector(".mount-name").textContent = fitted ? item.name : slot;
      button.setAttribute(
        "aria-label",
        fitted ? item.name + " on the " + slot + ". Click to change it." : "Fit a part to the " + slot
      );
      if (asTabs) {
        button.hidden = false;
        button.style.left = "";
        button.style.top = "";
        return;
      }
      var point = view.viewer.project(slot);
      if (!point || !point.visible) {
        button.hidden = true;
        return;
      }
      // Keep the tag inside the view: a mount at the muzzle or the stock
      // must not run off the edge when the gun turns or zooms.
      var wide = Math.max(48, view.mounts.clientWidth - 48);
      var tall = Math.max(24, view.mounts.clientHeight - 24);
      button.hidden = false;
      button.style.left = Math.min(Math.max(point.x, 48), wide) + "px";
      button.style.top = Math.min(Math.max(point.y, 24), tall) + "px";
    });
  }

  function persistAndRender() {
    saveState();
    render();
  }

  function render() {
    var stats = mod.plan(state);
    var comparison = preview ? mod.compare(state, preview) : null;
    renderSlots();
    renderStats(stats, comparison);
    renderCompareBar(comparison);
    renderLog(stats);
    renderConflict();
    els.price.textContent = String(stats.price);
    renderView();
    renderBuilds();
    renderPartCard();
    paintSounds();
  }

  /// The picture of the part you are looking at, in the left panel.
  function renderPartCard() {
    if (!els.partCard) {
      return;
    }
    var id = preview || selectedPart;
    var item = id ? mod.byId[id] : null;
    if (!item || !ICONS) {
      els.partCard.hidden = true;
      return;
    }
    els.partCard.hidden = false;
    els.partCardName.textContent = item.name;
    els.partCardLine.textContent =
      (item.price ? "Buy " + item.price : "Free") + " · " + item.slot;
    if (els.partCardDesc) {
      els.partCardDesc.textContent = item.desc || "";
    }
    iconStyle(els.partCardIcon, item.id, 48);
  }

  function renderView() {
    if (!view.viewer) {
      return;
    }
    view.viewer.setRifle(state.rifle);
    view.viewer.setParts(state.items);
    view.viewer.setFinishes(state.finishes);
    view.viewer.setPaint(state.items.paint || null);
    syncRifleButtons();
    placeMounts();
  }

  function renderSlots() {
    els.slots.textContent = "";
    CATALOGUE.slots.forEach(function (slot) {
      var current = mod.byId[state.items[slot]];
      var wrap = document.createElement("div");
      wrap.className = "slot";
      wrap.setAttribute("data-slot", slot);

      var head = document.createElement("div");
      head.className = "slot-head";

      var label = document.createElement("span");
      label.className = "slot-name";
      label.textContent = slot;

      var add = document.createElement("button");
      add.type = "button";
      add.className = "add";
      add.setAttribute("data-slot", slot);
      add.setAttribute("aria-label", "Browse " + slot + " parts");
      add.textContent = current ? "Change" : "+ Fit";
      add.addEventListener("click", function () {
        openPicker(slot);
      });

      head.appendChild(label);
      head.appendChild(add);
      wrap.appendChild(head);

      var fitted = document.createElement("p");
      fitted.className = "fitted";
      if (current) {
        var slotIcon = iconNode("slot-icon", current.id, 36);
        if (slotIcon) {
          fitted.appendChild(slotIcon);
        }
        var name = document.createElement("span");
        name.textContent = current.name;
        fitted.appendChild(name);
      } else {
        fitted.textContent = "Stock";
      }
      wrap.appendChild(fitted);

      var row = document.createElement("div");
      row.className = "row";

      var select = document.createElement("select");
      select.id = "slot-" + slot;
      select.setAttribute("aria-label", slot + " part");
      var stock = document.createElement("option");
      stock.value = "";
      stock.textContent = "Stock (none)";
      select.appendChild(stock);

      itemsFor(slot).forEach(function (item) {
        var option = document.createElement("option");
        option.value = item.id;
        option.textContent = item.name + " - " + item.price;
        select.appendChild(option);
      });

      select.value = state.items[slot] || "";
      select.addEventListener("change", function () {
        if (select.value) {
          fit(select.value);
        } else {
          removePart(slot);
        }
      });

      var cost = document.createElement("span");
      cost.className = "cost";
      cost.textContent = current ? "Buy " + current.price : "Stock";

      row.appendChild(select);
      row.appendChild(cost);
      wrap.appendChild(row);

      if (current && FINISHES) {
        var finishRow = document.createElement("label");
        finishRow.className = "finish";
        var finishName = document.createElement("span");
        finishName.textContent = "Finish";
        var finishSelect = document.createElement("select");
        finishSelect.setAttribute("data-finish", slot);
        finishSelect.setAttribute("aria-label", "Finish on the " + slot);
        FINISHES.list().forEach(function (finish) {
          var option = document.createElement("option");
          option.value = finish.id;
          option.textContent = finish.name;
          finishSelect.appendChild(option);
        });
        finishSelect.value = state.finishes[slot] || "stock";
        finishSelect.addEventListener("change", function () {
          setFinish(slot, finishSelect.value);
        });
        finishRow.appendChild(finishName);
        finishRow.appendChild(finishSelect);
        wrap.appendChild(finishRow);
      }

      if (current) {
        var trade = document.createElement("div");
        trade.className = "trade";
        trade.textContent = mod.tradeHints(current);
        wrap.appendChild(trade);
      }
      els.slots.appendChild(wrap);
    });
  }

  function itemsFor(slot) {
    return CATALOGUE.items
      .filter(function (item) {
        return item.slot === slot && mod.fits(item.id, mod.targetOf(state));
      })
      .sort(function (a, b) {
        if (a.price !== b.price) {
          return a.price - b.price;
        }
        return a.id < b.id ? -1 : 1;
      });
  }

  function renderStats(stats, comparison) {
    els.stats.textContent = "";
    els.compareHead.hidden = !comparison;
    FIELDS.forEach(function (pair) {
      var field = pair[0];
      var change = stats[field] - BASE[field];
      var row = document.createElement("tr");

      var name = document.createElement("td");
      name.textContent = pair[1];

      var value = document.createElement("td");
      value.className = "num";
      value.textContent = display(field, stats[field]);

      var delta = document.createElement("td");
      delta.className = "change";
      if (change === 0) {
        delta.textContent = "0";
        delta.classList.add("flat");
      } else {
        var good = LOWER_IS_BETTER[field] ? change < 0 : change > 0;
        delta.textContent = signed(field, change);
        delta.classList.add(good ? "up" : "down");
      }

      row.appendChild(name);
      row.appendChild(value);
      row.appendChild(delta);
      if (comparison) {
        row.appendChild(compareCell(field, comparison));
      }
      els.stats.appendChild(row);
    });

    if (stats.rounds) {
      var roundsRow = document.createElement("tr");
      var roundsName = document.createElement("td");
      roundsName.textContent = "rounds";
      var roundsValue = document.createElement("td");
      roundsValue.className = "num";
      roundsValue.textContent = String(stats.rounds);
      var roundsDelta = document.createElement("td");
      roundsDelta.className = "change flat";
      roundsDelta.textContent = "from " + state.rounds;
      roundsRow.appendChild(roundsName);
      roundsRow.appendChild(roundsValue);
      roundsRow.appendChild(roundsDelta);
      if (comparison) {
        roundsRow.appendChild(compareCell("rounds", comparison));
      }
      els.stats.appendChild(roundsRow);
    }
  }

  /// One cell of the "if fitted" column: the new value and its change.
  function compareCell(field, comparison) {
    var cell = document.createElement("td");
    cell.className = "num compare";
    var change = comparison.delta[field] || 0;
    var after = comparison.after[field];
    if (after === undefined) {
      cell.textContent = "-";
      cell.classList.add("flat");
      return cell;
    }
    cell.textContent = display(field, after);
    if (change === 0) {
      cell.classList.add("flat");
      return cell;
    }
    var good = LOWER_IS_BETTER[field] ? change < 0 : change > 0;
    var suffix = document.createElement("span");
    suffix.className = "change " + (good ? "up" : "down");
    suffix.textContent = " " + signed(field, change);
    cell.appendChild(suffix);
    return cell;
  }

  function display(field, value) {
    return ABSOLUTE[field] ? Number(value).toFixed(2) : String(value);
  }

  function signed(field, change) {
    var sign = change >= 0 ? "+" : "";
    return sign + (ABSOLUTE[field] ? Number(change).toFixed(2) : Math.round(change));
  }

  function renderCompareBar(comparison) {
    var visible = Boolean(comparison);
    els.compareBar.hidden = !visible;
    if (!visible) {
      els.compareName.textContent = "";
      els.comparePrice.textContent = "";
      return;
    }
    var item = mod.byId[comparison.id];
    els.compareName.textContent = item.name + " (" + item.slot + ")";
    els.comparePrice.textContent =
      "Buy " + item.price + " · build " + comparison.after.price;
  }

  function renderLog(stats) {
    var lines = mod.chosenItems(state).map(function (item) {
      return "change " + item.id + ": " + mod.itemChanges(item).join(", ");
    });
    els.changes.textContent = lines.length ? lines.join("\n") : "No part fitted.";
    els.net.textContent = mod.netLine(stats);
  }

  function renderConflict() {
    var found = mod.conflicts(state);
    Array.prototype.forEach.call(els.slots.querySelectorAll(".slot"), function (node) {
      node.classList.remove("bad");
    });
    if (!found.length) {
      els.conflict.hidden = true;
      els.conflict.textContent = "";
      els.exportButton.disabled = false;
      return;
    }
    els.conflict.hidden = false;
    els.conflict.textContent = found
      .map(function (pair) {
        return pair.a + " and " + pair.b + ": " + pair.reason;
      })
      .join(" ");
    els.exportButton.disabled = true;
    found.forEach(function (pair) {
      [pair.a, pair.b].forEach(function (id) {
        var item = mod.byId[id];
        if (!item) {
          return;
        }
        var node = els.slots.querySelector('.slot[data-slot="' + item.slot + '"]');
        if (node) {
          node.classList.add("bad");
        }
      });
    });
  }

  // ---- The part list for one mount.

  function openPicker(slot) {
    pickerSlot = slot;
    // The rows are about to show pictures, so the sheet is needed now.
    applyIconSheet();
    els.pickerTitle.textContent = slot + " parts";
    buildPickerList();
    els.picker.hidden = false;
    var first = els.pickerList.querySelector(".pick-main");
    if (first) {
      first.focus();
    }
  }

  function closePicker() {
    els.picker.hidden = true;
    pickerSlot = null;
    dropPreview();
  }

  function buildPickerList() {
    els.pickerList.textContent = "";
    var slot = pickerSlot;
    if (!slot) {
      return;
    }

    if (state.items[slot]) {
      els.pickerList.appendChild(pickRow("stock", "Stock (no part)", 0, [], true));
    }

    CATALOGUE.items
      .filter(function (item) {
        return item.slot === slot;
      })
      .sort(function (a, b) {
        if (a.price !== b.price) {
          return a.price - b.price;
        }
        return a.id < b.id ? -1 : 1;
      })
      .forEach(function (item) {
        var fits = mod.fits(item.id, mod.targetOf(state));
        var comparison = fits ? mod.compare(state, item.id) : null;
        var changes = comparison ? deltaList(comparison.delta) : [];
        if (!fits) {
          var picked = state.gun ? mod.gun(state.gun) : null;
          changes.push({
            text: picked ? "does not fit the " + picked.name : "does not fit a " + state.family,
            good: false,
            note: true
          });
        }
        els.pickerList.appendChild(
          pickRow(item.id, item.name, item.price, changes, fits)
        );
      });
  }

  function pickRow(id, name, price, changes, enabled) {
    var row = document.createElement("li");
    row.className = "pick-row";

    var main = document.createElement("button");
    main.type = "button";
    main.className = "pick-main";
    main.setAttribute("data-id", id);
    if (!enabled) {
      main.disabled = true;
    }

    var picture = iconNode("pick-icon", id, 44);
    if (picture) {
      main.appendChild(picture);
    } else {
      // A row with no picture keeps the name in the same place as the others.
      var blank = document.createElement("span");
      blank.className = "icon pick-icon pick-icon-blank";
      blank.setAttribute("aria-hidden", "true");
      blank.style.width = "44px";
      blank.style.height = "44px";
      main.appendChild(blank);
    }

    var title = document.createElement("span");
    title.className = "pick-name";
    title.textContent = name;
    main.appendChild(title);

    var cost = document.createElement("span");
    cost.className = "pick-price";
    cost.textContent = price ? "Buy " + price : "Free";
    main.appendChild(cost);

    // One line under the name, so the row says what the part is for.
    var detail = mod.byId[id] ? mod.byId[id].desc : "";
    if (detail) {
      var note = document.createElement("span");
      note.className = "pick-desc";
      note.textContent = detail;
      main.appendChild(note);
    }

    var delta = document.createElement("span");
    delta.className = "pick-delta";
    changes.slice(0, 4).forEach(function (entry) {
      var chip = document.createElement("span");
      chip.className = "chip " + (entry.note || entry.neutral ? "flat" : entry.good ? "up" : "down");
      chip.textContent = entry.text;
      delta.appendChild(chip);
    });
    main.appendChild(delta);

    if (enabled) {
      main.addEventListener("mouseenter", function () {
        setPreview(id);
      });
      main.addEventListener("focus", function () {
        setPreview(id);
      });
      main.addEventListener("click", function () {
        // A finger has no hover and no second click: a tap on the row fits the
        // part. The mouse keeps its preview click and its Fit button.
        if (lastPointerType !== "mouse") {
          fit(id);
          closePicker();
          return;
        }
        setPreview(id);
      });
    }

    var fitButton = document.createElement("button");
    fitButton.type = "button";
    fitButton.className = "pick-fit";
    fitButton.setAttribute("data-id", id);
    fitButton.textContent = id === "stock" ? "Remove" : "Fit";
    fitButton.disabled = !enabled;
    fitButton.addEventListener("click", function () {
      if (id === "stock") {
        removePart(pickerSlot);
        closePicker();
      } else {
        fit(id);
        closePicker();
      }
    });

    row.appendChild(main);
    row.appendChild(fitButton);
    return row;
  }

  /// The gain and the loss, biggest first, in the order the sheet uses.
  function deltaList(delta) {
    var out = [];
    FIELDS.forEach(function (pair) {
      var field = pair[0];
      var change = delta[field];
      if (!change) {
        return;
      }
      var good = LOWER_IS_BETTER[field] ? change < 0 : change > 0;
      out.push({ field: field, size: Math.abs(change), text: pair[1] + " " + signed(field, change), good: good });
    });
    out.sort(function (a, b) {
      return b.size - a.size;
    });
    if (delta.rounds) {
      out.push({ field: "rounds", size: 0, text: "rounds " + signed("rounds", delta.rounds), good: delta.rounds > 0 });
    }
    if (delta.price) {
      out.push({ field: "price", size: 0, text: "build " + signed("price", delta.price), note: true });
    }
    return out;
  }

  function setPreview(id) {
    preview = id;
    if (id && mod.byId[id]) {
      selectedPart = id;
    }
    render();
  }

  function dropPreview() {
    if (!preview) {
      return;
    }
    preview = null;
    render();
  }

  function fit(id) {
    var item = mod.byId[id];
    if (!item) {
      return;
    }
    state.items[item.slot] = id;
    preview = null;
    selectedPart = id;
    persistAndRender();
    setPartsOpen(false);
    setStatus("Fitted " + item.name + " on the " + item.slot + (item.price ? " for " + item.price + "." : "."));
  }

  function removePart(slot) {
    delete state.items[slot];
    delete state.finishes[slot];
    preview = null;
    if (selectedPart && mod.byId[selectedPart] && mod.byId[selectedPart].slot === slot) {
      selectedPart = null;
    }
    persistAndRender();
    setStatus("Removed the " + slot + " part. It is stock again.");
  }

  function exportConfig() {
    if (mod.conflicts(state).length) {
      setStatus("Fix the conflict before you export.");
      return;
    }
    var text = mod.configText(state);
    els.exportText.value = text;
    els.exportBox.hidden = false;
    els.exportBox.open = true;
    var blob = new Blob([text], { type: "text/plain;charset=utf-8" });
    var url = URL.createObjectURL(blob);
    var link = document.createElement("a");
    link.href = url;
    link.download = "config.toml";
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    setTimeout(function () {
      URL.revokeObjectURL(url);
    }, 1000);
    setStatus("config.toml written. Copy the text below if the download did not start.");
  }

  function copySummary() {
    var text = mod.summaryText(state);
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(function () {
        setStatus("Summary copied.");
      }, function () {
        fallbackCopy(text);
      });
      return;
    }
    fallbackCopy(text);
  }

  function fallbackCopy(text) {
    els.exportText.value = text;
    els.exportBox.hidden = false;
    els.exportBox.open = true;
    els.exportText.select();
    try {
      document.execCommand("copy");
      setStatus("Summary copied.");
    } catch (error) {
      setStatus("Copy the text from the box below.");
    }
  }

  function setStatus(message) {
    els.status.textContent = message;
  }

  // ---- Shot sounds, made in the page. The rows are the four cases in three
  // takes, played on the gun you picked: synth.js builds each clip from that
  // gun's measured numbers and the case's fixed rule, the first time it is
  // played. Nothing is made before a play, so the first screen costs nothing.

  var SOUND_NOTE =
    "The loader cannot play a sound in the game yet. The mod picks its sound from the parts, as the bold row shows; a sound picked by hand stays with the build as an override in this editor only. Every clip here is synthesised from measured numbers; nobody has listened to them against the game.";

  /// The twelve rows: each case of the gun registry, three takes each, in the
  /// order the mod's index lists its files (a share code stores a row by its
  /// place in this list).
  function readSoundIndex() {
    var registry = CATALOGUE.guns;
    if (!registry || !SYNTH || !Array.isArray(registry.sound_cases)) {
      return null;
    }
    var list = [];
    registry.sound_cases.forEach(function (entry) {
      for (var take = 1; take <= entry.takes; take += 1) {
        list.push({ id: entry.case + "." + take, case: entry.case, take: take, use: entry.use });
      }
    });
    return list.length ? list : null;
  }

  function soundLabel(id) {
    var parts = String(id).replace(/^shot\./, "").split(".");
    var group = parts[0] || id;
    if (group === "long-barrel") {
      group = "Long barrel";
    } else {
      group = group.charAt(0).toUpperCase() + group.slice(1);
    }
    return group + (parts[1] ? " " + parts[1] : "");
  }

  function soundEntry(id) {
    if (!soundIndex) {
      return null;
    }
    for (var i = 0; i < soundIndex.length; i += 1) {
      if (soundIndex[i].id === id) {
        return soundIndex[i];
      }
    }
    return null;
  }

  /// The sound this build makes with its parts, worked out by the same rule
  /// table the native plugin uses.
  function soundNow() {
    return CATALOGUE.guns ? mod.soundTarget(mod.targetOf(state), state.items) : null;
  }

  /// The numbers one row plays: the row's case on the current gun.
  function soundTargetFor(entry) {
    var target = mod.targetOf(state);
    var numbers = mod.soundTargetCase(target, entry.case);
    if (!numbers) {
      return null;
    }
    return Object.assign({ seed: target + "|" + entry.case }, numbers);
  }

  function ensureSoundContext() {
    if (soundContext) {
      return soundContext;
    }
    var Ctor = window.AudioContext || window.webkitAudioContext;
    if (!Ctor) {
      return null;
    }
    try {
      soundContext = new Ctor();
    } catch (error) {
      return null;
    }
    return soundContext;
  }

  /// The volume the player set, with the mute taken out.
  function soundLevel() {
    var volume = Number(state.volume);
    if (!Number.isFinite(volume)) {
      volume = 0.7;
    }
    return Math.max(0, Math.min(1, volume));
  }

  function soundGainFor(id) {
    return state.soundMutes[id] ? 0 : state.muted ? 0 : soundLevel();
  }

  /// One clip, made on first play and kept for this gun.
  function decodeSound(entry) {
    var context = ensureSoundContext();
    var numbers = soundTargetFor(entry);
    if (!numbers) {
      return Promise.resolve(null);
    }
    var key = numbers.seed + "#" + entry.take;
    if (soundBuffers[key]) {
      return Promise.resolve(soundBuffers[key]);
    }
    var clip = SYNTH.render(numbers, entry.take);
    soundMade += 1;
    if (!context) {
      return Promise.resolve(null);
    }
    var buffer = context.createBuffer(1, clip.samples.length, clip.rate);
    buffer.getChannelData(0).set(clip.samples);
    soundBuffers[key] = buffer;
    return Promise.resolve(buffer);
  }

  function stopSound() {
    if (soundSource) {
      soundSource.onended = null;
      try {
        soundSource.stop();
      } catch (error) {
        // A source that already ended only throws here.
      }
      soundSource = null;
    }
    soundGain = null;
    if (soundPlaying) {
      soundStops += 1;
    }
    soundPlaying = null;
    paintSounds();
  }

  function playSound(id) {
    var entry = soundEntry(id);
    if (!entry) {
      return;
    }
    stopSound();
    var context = ensureSoundContext();
    soundPlays += 1;
    soundPlaying = id;
    paintSounds();
    if (!context) {
      return;
    }
    if (context.state === "suspended" && context.resume) {
      context.resume();
    }
    decodeSound(entry).then(
      function (buffer) {
        if (!buffer || soundPlaying !== id) {
          return;
        }
        soundSource = context.createBufferSource();
        soundSource.buffer = buffer;
        soundGain = context.createGain();
        soundGain.gain.value = soundGainFor(id);
        soundSource.connect(soundGain);
        soundGain.connect(context.destination);
        soundSource.onended = function () {
          if (soundPlaying === id) {
            soundPlaying = null;
            paintSounds();
          }
        };
        soundSource.start();
      },
      function () {
        if (soundPlaying === id) {
          soundPlaying = null;
          paintSounds();
        }
      }
    );
  }

  function toggleSound(id) {
    if (soundPlaying === id) {
      stopSound();
      return;
    }
    playSound(id);
  }

  /// Fire: the build's own sound. A hand-picked sound wins; otherwise the
  /// case comes from the parts and each shot takes the next take, as the mod
  /// does.
  function fireSound() {
    if (!soundIndex) {
      return;
    }
    if (state.sound && soundEntry(state.sound)) {
      playSound(state.sound);
      return;
    }
    var now = soundNow();
    var takes = soundIndex.filter(function (entry) {
      return now && entry.case === now.case;
    });
    if (!takes.length) {
      return;
    }
    soundShots += 1;
    playSound(takes[(soundShots - 1) % takes.length].id);
  }

  function setVolume(value, save) {
    var level = Number(value);
    state.volume = Number.isFinite(level) ? Math.max(0, Math.min(1, level)) : 0.7;
    if (soundGain) {
      soundGain.gain.value = soundGainFor(soundPlaying);
    }
    if (save) {
      saveState();
    }
    paintSounds();
  }

  function setMuted(muted, save) {
    state.muted = Boolean(muted);
    if (soundGain) {
      soundGain.gain.value = soundGainFor(soundPlaying);
    }
    if (save) {
      saveState();
    }
    paintSounds();
  }

  function soundBasisText(now) {
    var picked = state.gun ? mod.gun(state.gun) : null;
    var whose = picked ? "the " + picked.name : "the " + state.family + " family";
    if (now.basis === "measured") {
      return whose + "'s measured shot";
    }
    if (now.basis === "class-average") {
      return "an average of the measured " + (picked ? picked.className.toLowerCase() : state.family) + " guns (" + whose + " has no recording)";
    }
    return "an average of every measured gun (" + whose + " has no recording)";
  }

  function paintSounds() {
    if (!soundIndex) {
      return;
    }
    var now = soundNow();
    if (els.soundDerived && now) {
      var text = "This build fires the " + soundLabel(now.case).toLowerCase() + " shot, built from " + soundBasisText(now) + ".";
      if (state.sound) {
        text += " Fire plays " + soundLabel(state.sound) + ", picked by hand.";
      }
      els.soundDerived.textContent = text;
    }
    soundIndex.forEach(function (entry) {
      var row = soundRows[entry.id];
      if (!row) {
        return;
      }
      row.classList.toggle("derived", Boolean(now && entry.case === now.case));
      var length = row.querySelector(".sound-len");
      var numbers = soundTargetFor(entry);
      if (length && numbers) {
        length.textContent = SYNTH.seconds(numbers).toFixed(2) + " s";
      }
      var on = soundPlaying === entry.id;
      row.classList.toggle("playing", on);
      var play = row.querySelector("[data-play]");
      if (play) {
        play.textContent = on ? "■" : "▶";
        play.setAttribute("aria-pressed", on ? "true" : "false");
        play.setAttribute("aria-label", (on ? "Stop " : "Play ") + soundLabel(entry.id));
      }
      var mute = row.querySelector("[data-mute]");
      var muted = Boolean(state.soundMutes[entry.id]);
      if (mute) {
        mute.setAttribute("aria-pressed", muted ? "true" : "false");
        mute.textContent = muted ? "Muted" : "Mute";
      }
    });
    if (els.soundMute) {
      els.soundMute.setAttribute("aria-pressed", state.muted ? "true" : "false");
      els.soundMute.textContent = state.muted ? "Unmute" : "Mute";
    }
    if (els.soundVolume) {
      els.soundVolume.value = String(Math.round(soundLevel() * 100));
    }
    if (els.soundPick) {
      if (els.soundPick.options.length && now) {
        els.soundPick.options[0].textContent = "From the parts: " + soundLabel(now.case).toLowerCase();
      }
      els.soundPick.value = state.sound || "";
    }
  }

  /// The rows, the volume, the mute and the pick. Nothing runs when the page
  /// has no gun registry or no synth, so such a page shows no section.
  function buildSounds() {
    soundIndex = readSoundIndex();
    if (!soundIndex || !els.soundList || !els.sounds) {
      soundIndex = null;
      return;
    }
    if (state.sound && !soundEntry(state.sound)) {
      state.sound = null;
    }
    Object.keys(state.soundMutes).forEach(function (id) {
      if (!soundEntry(id)) {
        delete state.soundMutes[id];
      }
    });

    els.soundList.textContent = "";
    soundIndex.forEach(function (entry) {
      var row = document.createElement("li");
      row.className = "sound-row";
      row.setAttribute("data-sound", entry.id);

      var play = document.createElement("button");
      play.type = "button";
      play.className = "sound-play";
      play.setAttribute("data-play", entry.id);
      play.setAttribute("aria-pressed", "false");
      play.setAttribute("aria-label", "Play " + soundLabel(entry.id));
      play.textContent = "▶";

      var name = document.createElement("span");
      name.className = "sound-name";
      name.textContent = soundLabel(entry.id);

      var length = document.createElement("span");
      length.className = "sound-len";
      length.textContent = "0.00 s";

      var use = document.createElement("span");
      use.className = "sound-use";
      use.textContent = entry.use || "";

      var mute = document.createElement("button");
      mute.type = "button";
      mute.className = "sound-mute ghost small";
      mute.setAttribute("data-mute", entry.id);
      mute.setAttribute("aria-pressed", "false");
      mute.textContent = "Mute";

      row.appendChild(play);
      row.appendChild(name);
      row.appendChild(length);
      row.appendChild(use);
      row.appendChild(mute);

      row.addEventListener("click", function (event) {
        if (event.target && event.target.closest && event.target.closest("[data-mute]")) {
          return;
        }
        toggleSound(entry.id);
      });
      mute.addEventListener("click", function (event) {
        event.stopPropagation();
        if (state.soundMutes[entry.id]) {
          delete state.soundMutes[entry.id];
        } else {
          state.soundMutes[entry.id] = true;
        }
        saveState();
        paintSounds();
      });

      els.soundList.appendChild(row);
      soundRows[entry.id] = row;
    });

    if (els.soundPick) {
      els.soundPick.textContent = "";
      var none = document.createElement("option");
      none.value = "";
      none.textContent = "From the parts";
      els.soundPick.appendChild(none);
      soundIndex.forEach(function (entry) {
        var option = document.createElement("option");
        option.value = entry.id;
        option.textContent = "Always " + soundLabel(entry.id);
        els.soundPick.appendChild(option);
      });
    }
    if (els.soundNote) {
      els.soundNote.textContent = SOUND_NOTE;
    }
    els.sounds.hidden = false;
    paintSounds();
  }

  function bindSounds() {
    buildSounds();
    if (!soundIndex) {
      return;
    }
    if (els.soundVolume) {
      els.soundVolume.addEventListener("input", function () {
        setVolume(Number(els.soundVolume.value) / 100, true);
      });
    }
    if (els.soundMute) {
      els.soundMute.addEventListener("click", function () {
        setMuted(!state.muted, true);
      });
    }
    if (els.soundPick) {
      els.soundPick.addEventListener("change", function () {
        state.sound = els.soundPick.value || null;
        saveState();
        paintSounds();
      });
    }
    if (els.soundFire) {
      els.soundFire.addEventListener("click", fireSound);
    }
  }

  // ---- Share a build as one short code. A code changes nothing until the
  // second press: the first press only reads it and shows what would load.

  var shareCode = "";
  var shareReady = null;

  function shareContext() {
    return {
      slots: CATALOGUE.slots,
      itemIds: CATALOGUE.items.map(function (item) {
        return item.id;
      }),
      items: mod.byId,
      finishIds: FINISHES ? FINISHES.ids : [],
      soundIds: soundIndex
        ? soundIndex.map(function (entry) {
            return entry.id;
          })
        : [],
      families: FAMILIES,
      rifles: rifleIds(),
      stances: LOGIC.STANCES,
      fits: function (id, target) {
        return mod.fits(id, target);
      }
    };
  }

  function shareNote(text) {
    if (els.shareStatus) {
      els.shareStatus.textContent = text;
    }
  }

  function shareMessage(text) {
    if (els.shareMessage) {
      els.shareMessage.textContent = text;
    }
  }

  function shareName() {
    var typed = els.buildName ? els.buildName.value.trim() : "";
    return typed || "Shared build";
  }

  function makeShareCode() {
    if (!SHARE) {
      shareNote("This page cannot make a build code.");
      return "";
    }
    shareCode = SHARE.encode(currentBuild(shareName()), shareContext());
    if (els.shareCode) {
      els.shareCode.value = shareCode;
    }
    if (els.shareLength) {
      els.shareLength.textContent = shareCode.length + " characters";
    }
    shareNote("Code made. Press Copy code, or select the text and copy it by hand.");
    return shareCode;
  }

  function copyShareCode() {
    var code = els.shareCode ? els.shareCode.value : "";
    if (!code) {
      code = makeShareCode();
    }
    if (!code) {
      return;
    }
    var byHand = function () {
      if (els.shareCode) {
        els.shareCode.focus();
        els.shareCode.select();
      }
      shareNote(
        "The clipboard is not allowed here. The code is selected: copy it by hand."
      );
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(code).then(function () {
        shareNote("Code copied. Send it as text.");
      }, byHand);
      return;
    }
    byHand();
  }

  function showSharePreview(build) {
    var box = els.sharePreview;
    if (!box) {
      return;
    }
    box.textContent = "";
    var plan = mod.plan(build);
    var fitted = mod.chosenItems(build);

    var name = document.createElement("p");
    name.className = "share-name";
    name.textContent = build.name;
    box.appendChild(name);

    var line = document.createElement("p");
    line.className = "share-line";
    line.textContent =
      fitted.length +
      (fitted.length === 1 ? " part · " : " parts · ") +
      plan.price +
      " build price · " +
      build.family +
      " · " +
      (build.rifle || "no rifle") +
      " · " +
      build.stance;
    box.appendChild(line);

    var list = document.createElement("ul");
    list.className = "share-parts";
    if (!fitted.length) {
      var empty = document.createElement("li");
      empty.textContent = "Stock gun, no parts fitted.";
      list.appendChild(empty);
    }
    fitted.forEach(function (item) {
      var entry = document.createElement("li");
      var finish = build.finishes ? build.finishes[item.slot] : "";
      entry.textContent =
        item.slot + ": " + item.name + (finish ? " (" + finish + ")" : "");
      list.appendChild(entry);
    });
    box.appendChild(list);

    var stats = document.createElement("p");
    stats.className = "share-line";
    stats.textContent =
      FIELDS.map(function (pair) {
        var field = pair[0];
        return pair[1] + " " + (ABSOLUTE[field] ? plan[field].toFixed(2) : plan[field]);
      }).join(" · ") +
      (plan.rounds ? " · rounds " + plan.rounds : "");
    box.appendChild(stats);

    if (build.sound) {
      var sound = document.createElement("p");
      sound.className = "share-line share-sound";
      sound.textContent =
        "sound: " + build.sound + " (saved with the build; the game cannot play it yet)";
      box.appendChild(sound);
    }

    box.hidden = false;
  }

  function readShare() {
    if (!SHARE) {
      shareMessage("This page cannot read a build code.");
      return;
    }
    var result = SHARE.decode(els.shareInput ? els.shareInput.value : "", shareContext());
    shareReady = null;
    if (els.shareLoad) {
      els.shareLoad.hidden = true;
    }
    if (els.sharePreview) {
      els.sharePreview.hidden = true;
      els.sharePreview.textContent = "";
    }
    if (!result.ok) {
      shareMessage(result.error);
      return;
    }
    shareReady = result.build;
    showSharePreview(result.build);
    if (els.shareLoad) {
      els.shareLoad.hidden = false;
    }
    shareMessage("Read it. Nothing has changed yet: press Load this build to use it.");
  }

  function loadShareBuild() {
    if (!shareReady) {
      shareMessage("Press Read code first, so the build can be shown before it loads.");
      return;
    }
    applyBuild(shareReady);
    if (els.buildName) {
      els.buildName.value = shareReady.name;
    }
    setBuildStatus('Loaded "' + shareReady.name + '" from a code.');
    shareMessage("Loaded. The build is in the editor and kept with its settings.");
    if (els.sharePreview) {
      els.sharePreview.hidden = true;
    }
    if (els.shareLoad) {
      els.shareLoad.hidden = true;
    }
    shareReady = null;
  }

  function bindShare() {
    if (!SHARE || !els.shareBuild) {
      return;
    }
    els.shareBuild.addEventListener("click", makeShareCode);
    if (els.shareCopy) {
      els.shareCopy.addEventListener("click", copyShareCode);
    }
    if (els.shareRead) {
      els.shareRead.addEventListener("click", readShare);
    }
    if (els.shareLoad) {
      els.shareLoad.addEventListener("click", loadShareBuild);
    }
  }

  // ---- The parts panel: a slide-over on a tablet, a column on a desktop.

  function setPartsOpen(open) {
    if (!els.partsPanel) {
      return;
    }
    if (open) {
      applyIconSheet();
    }
    els.partsPanel.classList.toggle("open", open);
    document.body.classList.toggle("parts-open", open);
    if (els.partsToggle) {
      els.partsToggle.setAttribute("aria-expanded", open ? "true" : "false");
    }
    if (els.partsScrim) {
      els.partsScrim.hidden = !open;
    }
    if (!open) {
      closePicker();
    }
  }

  function bindPartsPanel() {
    if (els.partsToggle) {
      els.partsToggle.addEventListener("click", function () {
        setPartsOpen(!els.partsPanel.classList.contains("open"));
      });
    }
    if (els.partsClose) {
      els.partsClose.addEventListener("click", function () {
        setPartsOpen(false);
      });
    }
    if (els.partsScrim) {
      els.partsScrim.addEventListener("click", function () {
        setPartsOpen(false);
      });
    }
  }

  /// A link like #parts opens the panel, so a tablet can start there.
  function openFromHash() {
    if (window.location && window.location.hash === "#parts") {
      setPartsOpen(true);
    }
  }

  // ---- Finishes: a look on one part, and nothing else.

  function setFinish(slot, id) {
    if (!FINISHES || !state.items[slot]) {
      return;
    }
    if (!id || id === "stock") {
      delete state.finishes[slot];
    } else if (FINISHES.isFinish(id)) {
      state.finishes[slot] = id;
    }
    persistAndRender();
    var finish = FINISHES.get(id);
    setStatus(
      finish && finish.pattern > 0
        ? "The " + slot + " part is " + finish.name.toLowerCase() + ". A finish changes no stat."
        : "The " + slot + " part is back to stock."
    );
  }

  function finishAll() {
    if (!FINISHES || !els.finishAllPick) {
      return;
    }
    var id = els.finishAllPick.value;
    state.finishes = FINISHES.all(state.items, id);
    persistAndRender();
    var finish = FINISHES.get(id);
    setStatus(
      Object.keys(state.finishes).length
        ? "Every fitted part is " + finish.name.toLowerCase() + ". A finish changes no stat."
        : "No part is fitted, so there is nothing to paint."
    );
  }

  function finishReset() {
    state.finishes = {};
    persistAndRender();
    setStatus("Every finish is back to stock. The parts are unchanged.");
  }

  function bindFinishes() {
    if (!FINISHES) {
      return;
    }
    if (els.finishAllPick) {
      FINISHES.paints().forEach(function (finish) {
        var option = document.createElement("option");
        option.value = finish.id;
        option.textContent = finish.name;
        els.finishAllPick.appendChild(option);
      });
    }
    if (els.finishAll) {
      els.finishAll.addEventListener("click", finishAll);
    }
    if (els.finishReset) {
      els.finishReset.addEventListener("click", finishReset);
    }
  }

  // ---- Saved builds: the list, the text form and the checks.

  function makeBuildStore() {
    if (!BUILDS) {
      return null;
    }
    try {
      return BUILDS.makeStore(window.localStorage);
    } catch (error) {
      return null;
    }
  }

  function buildContext() {
    return {
      slots: CATALOGUE.slots,
      items: mod.byId,
      finishIds: FINISHES ? FINISHES.ids : [],
      rifles: rifleIds(),
      guns: mod.guns,
      soundIds: soundIndex
        ? soundIndex.map(function (entry) {
            return entry.id;
          })
        : []
    };
  }

  function currentBuild(name, id) {
    return {
      id: id || BUILDS.newId(),
      name: name,
      family: state.family,
      gun: state.gun || null,
      rifle: state.rifle,
      stance: state.stance,
      rounds: state.rounds,
      items: Object.assign({}, state.items),
      finishes: Object.assign({}, state.finishes),
      // A sound picked by hand travels with the build as an override. With
      // none, the build's sound is worked out from its parts.
      sound: state.sound || null
    };
  }

  function saveBuild() {
    if (!store) {
      setBuildStatus("This browser will not keep a build list.");
      return;
    }
    var name = els.buildName ? els.buildName.value.trim() : "";
    if (!name) {
      setBuildStatus("Give the build a name first.");
      if (els.buildName) {
        els.buildName.focus();
      }
      return;
    }
    var checked = BUILDS.checkBuild(currentBuild(name), buildContext());
    if (!checked.ok) {
      setBuildStatus(checked.error + ".");
      return;
    }
    store.save(checked.build);
    if (els.buildName) {
      els.buildName.value = "";
    }
    renderBuilds();
    setBuildStatus('Saved "' + checked.build.name + '".');
  }

  function loadBuild(id) {
    var build = findBuild(id);
    if (!build) {
      return;
    }
    applyBuild(build);
    setBuildStatus('Loaded "' + build.name + '".');
  }

  /// A starter build goes into the editor as a copy: the starter itself stays
  /// as it shipped, and Save build keeps whatever you change.
  function copyStarter(id) {
    var build = STARTERS.filter(function (entry) {
      return entry.id === id;
    })[0];
    if (!build) {
      return;
    }
    applyBuild(build);
    if (els.buildName) {
      els.buildName.value = build.name + " copy";
      els.buildName.focus();
    }
    setBuildStatus('\u201c' + build.name + '\u201d is in the editor. Give it a name and press Save build to keep it.');
  }

  function applyBuild(build) {
    state.family = build.family;
    var picked = build.gun ? mod.gun(build.gun) : null;
    state.gun = picked && (!picked.family || picked.family === build.family) ? picked.id : null;
    state.rifle = build.rifle || (picked ? picked.placeholder : null) || RIFLE_BY_FAMILY[build.family] || state.rifle;
    state.stance = build.stance;
    state.rounds = build.rounds;
    state.items = Object.assign({}, build.items);
    state.finishes = Object.assign({}, build.finishes);
    state.sound = build.sound || null;
    paintSounds();
    preview = null;
    els.family.value = state.family;
    if (els.gun) {
      els.gun.value = state.gun || "";
    }
    els.stance.value = state.stance;
    els.rounds.value = String(state.rounds || 30);
    dropUnfit();
    persistAndRender();
  }

  function renameBuild(id, name) {
    if (!store) {
      return;
    }
    var clean = String(name || "").trim();
    if (!clean) {
      renderBuilds();
      setBuildStatus("A build needs a name.");
      return;
    }
    store.rename(id, clean);
    renderBuilds();
    setBuildStatus('Renamed to "' + clean + '".');
  }

  function deleteBuild(id) {
    if (!store) {
      return;
    }
    var build = findBuild(id);
    store.remove(id);
    renderBuilds();
    setBuildStatus(build ? 'Deleted "' + build.name + '".' : "Build deleted.");
  }

  function findBuild(id) {
    if (!store) {
      return null;
    }
    return (
      store.list().filter(function (build) {
        return build.id === id;
      })[0] || null
    );
  }

  function copyBuilds() {
    if (!store) {
      return;
    }
    var list = store.list();
    if (!list.length) {
      setBuildStatus("There is no saved build to copy yet.");
      return;
    }
    var text = BUILDS.serialize(list);
    if (els.buildText) {
      els.buildText.value = text;
      els.buildText.select();
    }
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(
        function () {
          setBuildStatus("Copied " + list.length + " builds. Paste the text in the other browser.");
        },
        function () {
          setBuildStatus("The text is in the box. Copy it from there.");
        }
      );
      return;
    }
    setBuildStatus("The text is in the box. Copy it from there.");
  }

  function readBuilds() {
    if (!store || !els.buildText) {
      return;
    }
    var result = BUILDS.parseList(els.buildText.value, buildContext());
    if (!result.ok) {
      setBuildStatus("Refused: " + result.error + ". Nothing changed.");
      return;
    }
    var saved = store.list().slice();
    result.builds.forEach(function (build) {
      var at = -1;
      for (var i = 0; i < saved.length; i += 1) {
        if (saved[i].name.toLowerCase() === build.name.toLowerCase()) {
          at = i;
        }
      }
      var entry = Object.assign({}, build, {
        id: at === -1 ? BUILDS.newId() : saved[at].id
      });
      if (at === -1) {
        saved.push(entry);
      } else {
        saved[at] = entry;
      }
    });
    store.replaceAll(saved);
    renderBuilds();
    setBuildStatus("Read in " + result.builds.length + " builds. " + saved.length + " saved in all.");
  }

  function renderBuilds() {
    if (!els.buildList) {
      return;
    }
    var list = store ? store.list() : [];
    els.buildList.textContent = "";
    if (els.buildCount) {
      var counts = [];
      if (STARTERS.length) {
        counts.push(STARTERS.length + (STARTERS.length === 1 ? " starter" : " starters"));
      }
      counts.push(list.length + " saved");
      els.buildCount.textContent = counts.join(" \u00b7 ");
    }

    // The starters always come first. They are read-only: no name box, no
    // Delete, and Copy puts a copy in the editor.
    STARTERS.forEach(function (build) {
      var row = document.createElement("li");
      row.className = "build-row starter";
      row.setAttribute("data-starter", build.id);

      var tag = document.createElement("span");
      tag.className = "build-tag";
      tag.textContent = "Starter";

      var name = document.createElement("span");
      name.className = "build-name";
      name.textContent = build.name;

      var line = document.createElement("span");
      line.className = "build-line";
      line.textContent = BUILDS.summary(build, buildContext());

      var copy = document.createElement("button");
      copy.type = "button";
      copy.className = "small";
      copy.setAttribute("data-copy", build.id);
      copy.textContent = "Copy";
      copy.addEventListener("click", function () {
        copyStarter(build.id);
      });

      row.appendChild(tag);
      row.appendChild(name);
      row.appendChild(line);
      row.appendChild(copy);
      els.buildList.appendChild(row);
    });

    if (!list.length) {
      if (STARTERS.length) {
        return;
      }
      var empty = document.createElement("li");
      empty.className = "build-empty";
      empty.textContent =
        "No saved build yet. Fit some parts, give the build a name and press Save build.";
      els.buildList.appendChild(empty);
      return;
    }
    list.forEach(function (build) {
      var row = document.createElement("li");
      row.className = "build-row";
      row.setAttribute("data-build", build.id);

      var name = document.createElement("input");
      name.type = "text";
      name.className = "build-name";
      name.value = build.name;
      name.maxLength = BUILDS.NAME_MAX;
      name.setAttribute("aria-label", "Name of the saved build");
      name.addEventListener("change", function () {
        renameBuild(build.id, name.value);
      });

      var line = document.createElement("span");
      line.className = "build-line";
      line.textContent = BUILDS.summary(build, buildContext());

      var load = document.createElement("button");
      load.type = "button";
      load.className = "small";
      load.setAttribute("data-load", build.id);
      load.textContent = "Load";
      load.addEventListener("click", function () {
        loadBuild(build.id);
      });

      var remove = document.createElement("button");
      remove.type = "button";
      remove.className = "ghost small";
      remove.setAttribute("data-delete", build.id);
      remove.textContent = "Delete";
      remove.addEventListener("click", function () {
        deleteBuild(build.id);
      });

      row.appendChild(name);
      row.appendChild(line);
      row.appendChild(load);
      row.appendChild(remove);
      els.buildList.appendChild(row);
    });
  }

  function setBuildStatus(message) {
    if (els.buildStatus) {
      els.buildStatus.textContent = message;
    }
  }

  function bindBuilds() {
    if (!BUILDS || !els.buildList) {
      return;
    }
    if (els.buildSave) {
      els.buildSave.addEventListener("click", saveBuild);
    }
    if (els.buildCopy) {
      els.buildCopy.addEventListener("click", copyBuilds);
    }
    if (els.buildRead) {
      els.buildRead.addEventListener("click", readBuilds);
    }
    if (els.buildName) {
      els.buildName.addEventListener("keydown", function (event) {
        if (event.key === "Enter") {
          event.preventDefault();
          saveBuild();
        }
      });
    }
    renderBuilds();
  }
})();
