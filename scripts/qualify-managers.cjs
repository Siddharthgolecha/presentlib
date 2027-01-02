"use strict";
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const {execFileSync} = require("node:child_process");
const {createHash} = require("node:crypto");
const assert = require("node:assert/strict");

const archiveDir = path.resolve(process.argv[2]);
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "presentlib-managers-"));
const metadata = new Map();
for (const name of fs.readdirSync(archiveDir)) {
  if (!/^presentlib-native-.*\.tgz$/.test(name)) continue;
  const archive = path.join(archiveDir, name);
  const manifest = JSON.parse(execFileSync("tar", ["-xOf", archive, "package/package.json"], {encoding:"utf8"}));
  assert(!metadata.has(manifest.name), "Duplicate " + manifest.name);
  metadata.set(manifest.name, {manifest, archive});
}
const wrapper = "@presentlib/native";
const target = wrapper + "-" + process.platform + "-" + process.arch;
const {manifest} = metadata.get(wrapper);
const optional = Object.entries(manifest.optionalDependencies);
assert.equal(optional.length, 5);
assert.equal(metadata.size, optional.filter(([name]) => metadata.has(name)).length + 1);
assert(metadata.has(target));
for (const [name, version] of optional) {
  if (!metadata.has(name) && process.argv.includes("--host-only")) continue;
  assert.equal(metadata.get(name)?.manifest.version, version, "Missing or mismatched " + name);
}

// Only real release archives are mapped. Foreign targets absent in a local
// build stay unresolved; their optional status is controlled by the wrapper.
const smoke = `
const assert = require("node:assert/strict");
const {Deck,h1} = require("@presentlib/native");
const deck = new Deck("Consumer");
deck.addSlide("one").add(h1("From the package"));
deck.compile({outputs:["pptx"]}).then(result => assert.equal(result.pptxBytes()[0], 80))
  .catch(error => { console.error(error); process.exitCode = 1; });
`;
function install(manager) {
  const cwd = path.join(scratch, manager);
  const nested = path.join(cwd, "app", "src");
  fs.mkdirSync(nested,{recursive:true});
  const deps = {[wrapper]:manifest.version};
  const local = {};
  const locks = ["# yarn lockfile v1", ""];
  const relative = file => "file:" + path.relative(cwd,file).replaceAll("\\","/");
  // Host-only stress run: lock missing foreign URLs explicitly. Yarn Classic
  // treats an absent optional tarball differently from absent registry metadata.
  for (const [key, version] of optional) {
    if (metadata.has(key)) continue;
    const missing = path.join(archiveDir, key.replace("@presentlib/", "presentlib-") + "-" + version + ".tgz");
    locks.push('"' + key + '@' + version + '":', '  version "' + version + '"',
      '  resolved "' + relative(missing) + '"', "");
  }
  for (const [name, {manifest: pkg, archive}] of metadata) {
    const sha = createHash("sha1").update(fs.readFileSync(archive)).digest("hex");
    local[name] = "file:" + archive.replaceAll("\\", "/");
    locks.push('"' + name + '@' + pkg.version + '":', '  version "' + pkg.version + '"',
      '  resolved "' + relative(archive) + '#' + sha + '"');
    if (name === wrapper) {
      locks.push("  optionalDependencies:");
      for (const [key, version] of optional) locks.push('    "' + key + '" "' + version + '"');
    }
    locks.push("");
  }
  fs.writeFileSync(path.join(cwd,"package.json"), JSON.stringify({private:true,dependencies:deps}));
  const yarn = manager === "yarn";
  if (yarn) fs.writeFileSync(path.join(cwd,"yarn.lock"),locks.join("\n"));
  else fs.writeFileSync(path.join(cwd,"pnpm-workspace.yaml"),"overrides: " + JSON.stringify(local) + "\n");
  const args = yarn
    ? ["install","--offline","--ignore-scripts","--non-interactive","--frozen-lockfile","--cache-folder",path.join(cwd,"cache")]
    : ["install","--offline","--ignore-scripts","--store-dir",path.join(cwd,"store")];
  const cli = yarn ? process.env.YARN_CLI : process.env.PNPM_CLI;
  const windows = process.platform === "win32";
  const env = {...process.env, npm_config_registry:"http://127.0.0.1:1/", NODE_PATH:""};
  try {
    execFileSync(cli ? process.execPath : manager, cli ? [cli,...args] : args, {
      cwd, stdio:["ignore","pipe","pipe"], env, shell:windows && !cli,
    });
  } catch (error) {
    const details = String(error.stderr);
    if (yarn && metadata.size < 6 && details.includes("Tarball is not in network") &&
        optional.some(([key]) => !metadata.has(key) && details.includes(key.split("/")[1]))) {
      console.warn("Yarn Classic requires missing foreign tarballs. Host-only stress reproduced.");
      return;
    }
    throw error;
  }
  const file = path.join(nested,"smoke.cjs");
  fs.writeFileSync(file,smoke);
  execFileSync(process.execPath,[file],{cwd:nested,env,stdio:"inherit"});
  console.log(manager,"nested consumer passed");
  // Mutate only a detached consumer copy. Never edit a package-manager
  // hardlink, the input tarball, or a version in the release manifest.
  const {createRequire} = require("node:module");
  const fromWrapper = createRequire(createRequire(file).resolve(wrapper));
  const installed = fromWrapper.resolve(target + "/package.json");
  const pkg = JSON.parse(fs.readFileSync(installed, "utf8"));
  assert.equal(pkg.version, manifest.version);
  fs.unlinkSync(installed);
  fs.writeFileSync(installed, JSON.stringify({...pkg,version:"0.0.0"}));
  fs.writeFileSync(file,`
    const assert = require("node:assert/strict");
    assert.throws(() => require("@presentlib/native"), error =>
      error.cause?.message === "Platform package version mismatch");
  `);
  execFileSync(process.execPath,[file],{cwd:nested,env,stdio:"inherit"});
  console.log(manager,"version mismatch rejected");
}

console.log("Consumer fixture",scratch);
let failures = 0;
for (const manager of ["yarn","pnpm"]) {
  try { install(manager); }
  catch (error) { console.error(manager,error.message); failures++; }
}
if (failures) process.exitCode = 1;
else fs.rmSync(scratch,{recursive:true,force:true});
