// Test only the local production dependency in a clean consumer.
// Reuse the Playground toolchain rather than resolving devDependencies from the network.
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const app = fileURLToPath(new URL(".", import.meta.url));
const playground = resolve(app, "../../../playground");
const cwd = mkdtempSync(resolve(app, "node_modules-consumer-"));
const { dependencies } = JSON.parse(readFileSync(resolve(app, "package.json"), "utf8"));
const archive = resolve(app, dependencies["@presentlib/browser"].slice("file:".length));
writeFileSync(resolve(cwd, "package.json"), JSON.stringify({
  private: true, type: "module", dependencies: { "@presentlib/browser": "file:" + archive },
}));
for (const path of ["compare.html", "sales.js", "sales.d.ts", "main.ts", "index.html", "vite.config.js", "tsconfig.json"]) {
  cpSync(resolve(app, path), resolve(cwd, path));
}
const env = { ...process.env, PRESENTLIB_PLAIN_TEST: "1", PRESENTLIB_PLAYGROUND_TOOLS: "1" };
const options = { cwd, env, stdio: "inherit" };
console.log("Offline runtime consumer", cwd);
// All arguments are constants. In particular, the user checkout path is
// carried in cwd and package.json and never interpolated into a shell string.
if (process.platform === "win32") {
  execFileSync("cmd.exe", ["/d", "/c", "npm.cmd install --ignore-scripts --offline --no-audit --no-fund"], options);
} else {
  execFileSync("npm", ["install", "--ignore-scripts", "--offline", "--no-audit", "--no-fund"], options);
}
execFileSync(process.execPath, [resolve(playground, "node_modules/typescript/bin/tsc"), "--noEmit"], options);
execFileSync(process.execPath, [resolve(playground, "node_modules/vite/bin/vite.js"), "build"], options);
execFileSync(process.execPath, [resolve(app, "smoke.mjs")], options);
