#!/usr/bin/env node
/* Stage, commit and push a workflow change only when something changed.
 *
 *   node tools/commit-if-changed.js --message "..." [--path assets/sounds]
 *
 * Without --path it stages the whole working tree (git add -A). The workflow
 * sets the git name and email first. Node only, so the same step works on
 * Linux and Windows without shell conditionals.
 */

"use strict";

const path = require("path");
const { spawnSync } = require("child_process");

const ROOT = path.resolve(__dirname, "..");

function git(args, quiet) {
  const result = spawnSync("git", args, {
    cwd: ROOT,
    encoding: "utf8",
    stdio: quiet ? ["ignore", "pipe", "pipe"] : "inherit"
  });
  if (result.error) {
    throw new Error("git " + args[0] + ": " + result.error.message);
  }
  return result;
}

function main() {
  const args = process.argv.slice(2);
  const paths = [];
  let message = null;
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--message" || args[i] === "-m") {
      message = args[++i];
    } else if (args[i] === "--path") {
      paths.push(args[++i]);
    } else {
      throw new Error("unknown argument: " + args[i]);
    }
  }
  if (!message) {
    throw new Error("a commit message is required");
  }

  const added = paths.length ? ["add", "--", ...paths] : ["add", "-A"];
  let result = git(added);
  if (result.status !== 0) {
    process.exit(result.status || 1);
  }

  const staged = git(["diff", "--cached", "--quiet"], true);
  if (staged.status === 0) {
    console.log("nothing to commit");
    return;
  }
  if (staged.status !== 1) {
    throw new Error("git diff --cached failed: " + (staged.stderr || "").trim());
  }

  result = git(["commit", "-m", message]);
  if (result.status !== 0) {
    process.exit(result.status || 1);
  }
  result = git(["push"]);
  if (result.status !== 0) {
    process.exit(result.status || 1);
  }
}

try {
  main();
} catch (error) {
  console.error("commit-if-changed.js: " + error.message);
  process.exit(1);
}
