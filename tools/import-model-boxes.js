#!/usr/bin/env node
/* Import the in-game model box dump into the viewer's model catalog.
 *
 *   node tools/import-model-boxes.js "C:\Larp\logs\bolt-on-model-boxes.json"
 *   node tools/import-model-boxes.js            (uses ./bolt-on-model-boxes.json)
 *   node tools/import-model-boxes.js dump.json --no-build
 *
 * Only rows with found=true and a finite min/max box (max > min on every axis)
 * are imported. Every other catalog row keeps its current proxy or real box;
 * no box is invented. The script then rebuilds the offline viewer and preview
 * PNGs unless --no-build is given.
 */

"use strict";

const fs = require("node:fs");
const path = require("node:path");

const HERE = __dirname;
const ROOT = path.resolve(HERE, "..");
const CATALOG_PATH = path.join(HERE, "parts-viewer", "model-catalog.json");
const DEFAULT_DUMP_PATH = path.join(ROOT, "bolt-on-model-boxes.json");

function validBox(min, max) {
  return (
    Array.isArray(min) &&
    min.length === 3 &&
    min.every(Number.isFinite) &&
    Array.isArray(max) &&
    max.length === 3 &&
    max.every(Number.isFinite) &&
    max.every((value, axis) => value > min[axis])
  );
}

function importBoxes(dump, catalog) {
  if (!dump || typeof dump !== "object" || !Array.isArray(dump.rows)) {
    throw new Error("model box dump has no rows array");
  }
  if (!catalog || typeof catalog !== "object" || !catalog.models) {
    throw new Error("model catalog has no models object");
  }
  const rowsByName = new Map();
  for (const row of dump.rows) {
    if (row && typeof row.name === "string" && row.name.trim()) {
      rowsByName.set(row.name.trim().toLowerCase(), row);
    }
  }
  const nextCatalog = JSON.parse(JSON.stringify(catalog));
  const usedNames = Object.keys(nextCatalog.models);
  const usedSet = new Set(usedNames.map((name) => name.toLowerCase()));
  const summary = {
    totalUsed: usedNames.length,
    imported: 0,
    notFound: 0,
    invalid: 0,
    missingRows: 0,
    unusedRows: 0,
    importedNames: [],
  };

  for (const name of usedNames) {
    const entry = nextCatalog.models[name];
    const row = rowsByName.get(name.toLowerCase());
    if (!row) {
      summary.missingRows += 1;
      continue;
    }
    if (row.found !== true) {
      summary.notFound += 1;
      continue;
    }
    if (!validBox(row.min, row.max)) {
      summary.invalid += 1;
      continue;
    }
    const updated = {
      source: "real",
      group: entry.group,
      min: row.min.slice(),
      max: row.max.slice(),
    };
    if (entry.note) updated.note = entry.note;
    if (row.model_index !== undefined && row.model_index !== null) {
      updated.model_index = row.model_index;
    }
    if (row.handle !== undefined && row.handle !== null) {
      updated.handle = row.handle;
    }
    if (typeof row.timestamp === "string" && row.timestamp) {
      updated.imported_at = row.timestamp;
    }
    nextCatalog.models[name] = updated;
    summary.imported += 1;
    summary.importedNames.push(name);
  }

  for (const lower of rowsByName.keys()) {
    if (!usedSet.has(lower)) summary.unusedRows += 1;
  }
  summary.realAfter = 0;
  summary.proxyAfter = 0;
  for (const name of usedNames) {
    if (nextCatalog.models[name].source === "real") summary.realAfter += 1;
    else summary.proxyAfter += 1;
  }
  nextCatalog.about =
    "Bounding boxes for the game models used by config-attachment-models.toml. " +
    "Rows with source=real carry min/max imported from the in-game LookupModelByKey dump " +
    "(metres, X forward, Y up, Z width); rows with source=proxy are hand-sized estimates. " +
    "The viewer and fit code use a real box when present and the proxy otherwise.";
  return { catalog: nextCatalog, summary };
}

function main(argv) {
  const args = argv.filter((arg) => arg !== "--no-build");
  const rebuild = !argv.includes("--no-build");
  const dumpPath = args[0] ? path.resolve(process.cwd(), args[0]) : DEFAULT_DUMP_PATH;
  if (!fs.existsSync(dumpPath)) {
    throw new Error(
      `model box dump not found: ${dumpPath}\n` +
        "Copy <Larp>\\logs\\bolt-on-model-boxes.json here, or pass its path."
    );
  }
  const dump = JSON.parse(fs.readFileSync(dumpPath, "utf8"));
  const catalog = JSON.parse(fs.readFileSync(CATALOG_PATH, "utf8"));
  const { catalog: updated, summary } = importBoxes(dump, catalog);
  fs.writeFileSync(CATALOG_PATH, JSON.stringify(updated, null, 2) + "\n");
  console.log(
    `imported ${summary.imported} of ${summary.totalUsed} used model boxes from ` +
      `${path.relative(ROOT, dumpPath)}; ${summary.realAfter} real, ${summary.proxyAfter} proxy; ` +
      `${summary.notFound} not found, ${summary.invalid} invalid, ` +
      `${summary.missingRows} missing rows, ${summary.unusedRows} dump rows not used`
  );
  if (rebuild) {
    const viewer = require("./parts-viewer/build.js");
    const result = viewer.build();
    console.log(
      `rebuilt ${path.relative(ROOT, result.outFile)}: ${result.data.coverage.line}`
    );
  }
  return summary;
}

if (require.main === module) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(`import-model-boxes: ${error.message}`);
    process.exit(1);
  }
}

module.exports = {
  importBoxes,
  validBox,
  main,
  CATALOG_PATH,
  DEFAULT_DUMP_PATH,
};
