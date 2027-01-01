const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const root = path.resolve(__dirname, "..");
const source = path.join(root, "crates/presentlib-node");
const [destination, addon, mode] = process.argv.slice(2);
if (!destination || !addon || (mode !== undefined && mode !== "--local-only")) {
  throw new Error("Usage: node scripts/stage-native.cjs DESTINATION ADDON [--local-only]");
}
const out = path.resolve(destination);
const binary = path.resolve(addon);
fs.mkdirSync(out, {recursive: true});
// An earlier pack may have left an addon next to the wrapper. Always build
// both archives from new directories, even when repeating a release check.
const staging = fs.mkdtempSync(path.join(out, "stage-"));
const wrapper = path.join(staging, "wrapper");
const platform = path.join(staging, "platform");
const manifest = require(path.join(source, "package.json"));
const name = "@presentlib/native-" + process.platform + "-" + process.arch;
if (manifest.optionalDependencies[name] !== manifest.version) throw Error("Unconfigured platform or version " + name);
const hashes = {};
function pack(directory, metadata) {
  fs.copyFileSync(path.join(root, "LICENSE"), path.join(directory, "LICENSE"));
  fs.writeFileSync(path.join(directory, "package.json"), JSON.stringify(metadata, null, 2));
  const npm = process.env.npm_execpath;
  const args = ["pack", "--json", "--ignore-scripts"];
  const options = {
    cwd: directory,
    env: {...process.env, npm_config_pack_destination: out}
  };
  const result = npm
    ? execFileSync(process.execPath, [npm, ...args], options)
    : execFileSync("npm", args, { ...options, shell: process.platform === "win32" });
  const [{filename, files}] = JSON.parse(result);
  const allowed = new Set([...(metadata.files || [metadata.main]), "LICENSE", "package.json"]);
  if (files.length !== allowed.size || files.some(file => !allowed.has(file.path))) {
    throw new Error("Unexpected npm archive contents: " + filename);
  }
  console.log(filename, files.map(file => file.path));
  hashes[filename] = createHash("sha256").update(fs.readFileSync(path.join(out, filename))).digest("hex");
}
fs.mkdirSync(platform, { recursive: true });
fs.mkdirSync(wrapper, { recursive: true });
fs.copyFileSync(binary, path.join(platform, "presentlib_node.node"));
const notices = require("./pack-font-licenses.cjs")(platform);
pack(platform, {
  files: ["presentlib_node.node", ...notices],
  name, version: manifest.version, license: manifest.license, main: "presentlib_node.node",
  os: [process.platform], cpu: [process.arch],
  ...(process.platform === "linux" && { libc: ["glibc"] })
});
for (const file of manifest.files.filter(file => file !== "LICENSE")) fs.copyFileSync(path.join(source, file), path.join(wrapper, file));
// Yarn Classic also resolves foreign optional packages when offline.
if (mode === "--local-only") {
  manifest.optionalDependencies = { [name]: manifest.version };
}
pack(wrapper, manifest);
fs.writeFileSync(path.join(out, "sha256.json"), JSON.stringify(hashes, null, 2));
