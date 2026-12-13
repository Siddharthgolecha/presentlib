#!/usr/bin/env node
// Native syntax check for every playground example.
//
// Convention (see src/examples/README.md): each example lives in src/examples/<id>/ and every regular
// file in that folder is a project file. The entry is deck.html. This script reads those folders directly
// from disk, copies each into a temp dir, and runs the ORIGINAL native presentlib compiler on it.
//
// Usage:
//   node scripts/check-examples-native.mjs [--strict] [--bin PATH] [id ...]
//
// Environment: PRESENTLIB_BIN overrides the compiler path (default /tmp/pl-baseline/presentlib).
// Exit code is non-zero when any example fails to build or reports an error. With --strict, any warning
// (overflow, out-of-bounds, missing asset ...) also fails the run.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const examplesDir = resolve(here, "../src/examples");

const args = process.argv.slice(2);
let strict = false;
let bin = process.env.PRESENTLIB_BIN ?? "/tmp/pl-baseline/presentlib";
const wanted = [];
for (let i = 0; i < args.length; i++) {
  const a = args[i];
  if (a === "--strict") strict = true;
  else if (a === "--bin") bin = args[++i] ?? bin;
  else wanted.push(a);
}

if (!existsSync(bin)) {
  console.error(`native compiler not found at ${bin} (set PRESENTLIB_BIN or pass --bin)`);
  process.exit(2);
}

const ids = readdirSync(examplesDir)
  .filter((name) => statSync(join(examplesDir, name)).isDirectory())
  .filter((name) => wanted.length === 0 || wanted.includes(name))
  .sort();

if (ids.length === 0) {
  console.error(`no example folders found in ${examplesDir}`);
  process.exit(2);
}

function listFiles(dir, prefix = "") {
  const out = [];
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) out.push(...listFiles(full, `${prefix}${name}/`));
    else out.push(`${prefix}${name}`);
  }
  return out;
}

function run(args, cwd) {
  const r = spawnSync(bin, args, { cwd, encoding: "utf8" });
  return { status: r.status ?? 1, out: `${r.stdout ?? ""}${r.stderr ?? ""}` };
}

const diagnosticLine = /warning|error|overflow|out of bounds|out-of-bounds|failed|missing/i;
const progressLine = /^(wrote |ok:)/;

const work = mkdtempSync(join(tmpdir(), "presentlib-examples-"));
let failures = 0;
let warningCount = 0;

for (const id of ids) {
  const src = join(examplesDir, id);
  const dst = join(work, id);
  const files = listFiles(src);
  for (const rel of files) {
    const target = join(dst, rel);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, readFileSync(join(src, rel)));
  }
  if (!files.includes("deck.html")) {
    console.log(`FAIL ${id}: no deck.html`);
    failures++;
    continue;
  }

  const pptx = join(dst, "out.pptx");
  const svgDir = join(dst, "svg");
  const build = run(["build", "deck.html", "-o", pptx, "--svg", svgDir], dst);
  const lint = run(["lint", "deck.html"], dst);
  const slides = /\((\d+) slides?/.exec(build.out)?.[1] ?? "?";

  const buildNotes = build.out.split("\n").filter((l) => l.trim() && !progressLine.test(l));
  const lintNotes = lint.out.split("\n").filter((l) => l.trim() && !progressLine.test(l) && diagnosticLine.test(l));
  const notes = [...new Set([...buildNotes, ...lintNotes])];

  const errored = build.status !== 0 || lint.status !== 0 || notes.some((l) => /\berror\b/i.test(l));
  const warned = notes.length > 0;
  if (warned && !errored) warningCount += notes.length;

  const label = errored ? "FAIL" : warned ? "WARN" : "ok  ";
  console.log(`${label} ${id} (${slides} slides)`);
  for (const line of notes) console.log(`       ${line}`);
  if (errored || (strict && warned)) failures++;
}

rmSync(work, { recursive: true, force: true });
console.log(`\n${ids.length} examples, ${failures} failing, ${warningCount} warning line(s)${strict ? " (strict)" : ""}`);
process.exit(failures === 0 ? 0 : 1);
