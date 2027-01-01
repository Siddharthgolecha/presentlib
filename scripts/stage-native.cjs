const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const root = path.resolve(__dirname, "..");
const source = path.join(root, "crates/presentlib-node");
const out = path.resolve(process.argv[2]);
const binary = path.resolve(process.argv[3]);
const wrapper = path.join(out, "wrapper");
const platform = path.join(out, "platform");
const manifest = require(path.join(source, "package.json"));
const name = "@presentlib/native-" + process.platform + "-" + process.arch;
if (manifest.optionalDependencies[name] !== manifest.version) throw Error("Unconfigured platform or version " + name);
const hashes = {};
function pack(directory, metadata) {
  fs.copyFileSync(path.join(root, "LICENSE"), path.join(directory, "LICENSE"));
  fs.writeFileSync(path.join(directory, "package.json"), JSON.stringify(metadata, null, 2));
  const npm = process.env.npm_execpath;
  const args = ["pack", "--json", "--ignore-scripts", "--pack-destination", out];
  const result = npm
    ? execFileSync(process.execPath, [npm, ...args], { cwd: directory })
    : execFileSync("npm", args, { cwd: directory, shell: process.platform === "win32" });
  const [{filename, files}] = JSON.parse(result);
  console.log(filename, files.map(file => file.path));
  hashes[filename] = createHash("sha256").update(fs.readFileSync(path.join(out, filename))).digest("hex");
}
fs.mkdirSync(platform, { recursive: true });
fs.mkdirSync(wrapper, { recursive: true });
fs.copyFileSync(binary, path.join(platform, "presentlib_node.node"));
pack(platform, {
  name, version: manifest.version, license: manifest.license, main: "presentlib_node.node",
  os: [process.platform], cpu: [process.arch],
  ...(process.platform === "linux" && { libc: ["glibc"] })
});
for (const file of manifest.files.filter(file => file !== "LICENSE")) fs.copyFileSync(path.join(source, file), path.join(wrapper, file));
pack(wrapper, manifest);
fs.writeFileSync(path.join(out, "sha256.json"), JSON.stringify(hashes, null, 2));
