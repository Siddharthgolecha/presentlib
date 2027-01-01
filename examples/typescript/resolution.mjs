/** Exercise the published loader against isolated dependency trees. */
import { createRequire } from "node:module";
import { strict as assert } from "node:assert";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
const require = createRequire(import.meta.url);
const path = require.resolve("@presentlib/native/package.json");
const manifest = require(path);
const name = "@presentlib/native-" + process.platform + "-" + process.arch;
const root = mkdtempSync(join(tmpdir(), "sdk-loader-"));
process.on("exit", () => rmSync(root, {recursive: true, force: true}));
const wrapper = join(root, "node_modules/@presentlib/native");
mkdirSync(wrapper, {recursive: true});
copyFileSync(path, join(wrapper, "package.json"));
copyFileSync(join(dirname(path), "loader.cjs"), join(wrapper, "loader.cjs"));

function rejected(reason) {
  const proc = spawnSync(process.execPath, ["-e", "require('./loader.cjs')"], {
    cwd: wrapper, encoding: "utf8", env: {...process.env, NODE_PATH: ""}
  });
  assert.equal(proc.status, 1, proc.stderr);
  assert(proc.stderr.includes(name + "@" + manifest.version), proc.stderr);
  assert.match(proc.stderr, reason);
}
rejected(/Cannot find module/);
const nested = join(wrapper, "node_modules", name);
mkdirSync(nested, {recursive: true});
writeFileSync(join(nested,"package.json"), JSON.stringify({name,version:"0.0.0"}));
rejected(/version mismatch/i);
writeFileSync(join(nested,"package.json"), JSON.stringify({name,version:manifest.version,main:"fixture.node"}));
writeFileSync(join(nested,"fixture.node"), "corrupt test fixture");
rejected(/ERR_DLOPEN_FAILED|not a valid|file too short|invalid ELF|mach-o/i);
console.log("Missing, mismatched and corrupt native archives rejected");
