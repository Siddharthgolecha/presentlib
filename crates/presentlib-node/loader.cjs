const { existsSync } = require("node:fs");
const { join } = require("node:path");
const { platform, arch, report } = process;
if (platform === "linux" && !report.getReport().header.glibcVersionRuntime) {
  throw new Error("PresentLib requires glibc on Linux. Use a glibc build or build from source.");
}
const local = join(__dirname, "presentlib_node.node");
const target = "@presentlib/native-" + platform + "-" + arch;
const manifest = require("./package.json");
if (existsSync(local)) {
  module.exports = require(local);
} else {
  if (!manifest.optionalDependencies?.[target]) {
    throw new Error("Unsupported PresentLib platform " + target + ". Build presentlib-node from source.");
  }
  try {
    if (require(target + "/package.json").version !== manifest.version) {
      throw new Error("Platform package version mismatch");
    }
    module.exports = require(target);
  } catch (cause) {
    throw new Error("Cannot load " + target + "@" + manifest.version + ". Reinstall with optional dependencies enabled or install its matching tarball.", { cause });
  }
}
