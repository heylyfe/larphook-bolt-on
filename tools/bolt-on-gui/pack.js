/* Strip a page's own code down to what a browser needs to run it.
 *
 *   const pack = require("./pack.js");
 *   pack.js(read("app.js"));   // the same code, without comments or spare space
 *   pack.css(read("style.css"));
 *
 * The source files stay readable; only the copy that goes into the built page
 * is stripped. Nothing is renamed, reordered or joined, so a mistake cannot
 * change what the code does:
 *
 *   - comments and the space around them go, and a line break is kept where a
 *     comment was, so a line that ends a statement still ends one;
 *   - leading and trailing space on a line goes, and runs of blank lines
 *     become one line break;
 *   - a run of spaces inside a line becomes one, unless it sits next to a
 *     bracket or a comma, where JavaScript does not need it.
 *
 * Strings, template strings and regular expressions are copied as they are.
 */

"use strict";

const SAFE_BEFORE = " \t\n";
const TIGHT_AFTER = "([{,;:=+-*/%<>!&|?~^";

function js(source) {
  let out = "";
  let i = 0;
  let quote = null; // " or ' when inside a string
  let template = false;
  let line = false;
  let block = false;

  while (i < source.length) {
    const c = source[i];
    const next = source[i + 1];

    if (line) {
      if (c === "\n") {
        line = false;
        out += c;
      }
      i += 1;
      continue;
    }
    if (block) {
      if (c === "*" && next === "/") {
        block = false;
        out += "\n";
        i += 2;
        continue;
      }
      i += 1;
      continue;
    }
    if (quote) {
      out += c;
      if (c === "\\") {
        out += next || "";
        i += 2;
        continue;
      }
      if (c === quote) {
        quote = null;
      }
      i += 1;
      continue;
    }
    if (template) {
      out += c;
      if (c === "\\") {
        out += next || "";
        i += 2;
        continue;
      }
      if (c === "`") {
        template = false;
      }
      i += 1;
      continue;
    }
    if (c === "/" && next === "/") {
      line = true;
      i += 2;
      continue;
    }
    if (c === "/" && next === "*") {
      block = true;
      i += 2;
      continue;
    }
    if (c === '"' || c === "'") {
      quote = c;
      out += c;
      i += 1;
      continue;
    }
    if (c === "`") {
      template = true;
      out += c;
      i += 1;
      continue;
    }
    if (c === " " || c === "\t") {
      let j = i;
      while (source[j] === " " || source[j] === "\t") {
        j += 1;
      }
      const before = out[out.length - 1];
      const after = source[j];
      const keep =
        before !== undefined &&
        after !== undefined &&
        SAFE_BEFORE.indexOf(before) < 0 &&
        TIGHT_AFTER.indexOf(after) < 0 &&
        TIGHT_AFTER.indexOf(before) < 0;
      if (keep) {
        out += " ";
      }
      i = j;
      continue;
    }
    out += c;
    i += 1;
  }

  return out
    .split("\n")
    .map((text) => text.replace(/^[ \t]+/, "").replace(/[ \t]+$/, ""))
    .join("\n")
    .replace(/\n{2,}/g, "\n")
    .replace(/^\n+/, "")
    .replace(/\n+$/, "");
}

function css(source) {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\s*\n\s*/g, "\n")
    .replace(/[ \t]{2,}/g, " ")
    .replace(/\s*([{};:,>])\s*/g, "$1")
    .replace(/\n{2,}/g, "\n")
    .replace(/([{};])\n/g, "$1")
    .replace(/^\n+/, "")
    .replace(/\n+$/, "");
}

module.exports = { js, css };
