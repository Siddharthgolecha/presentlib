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
for (const path of ["main.ts", "index.html", "vite.config.js", "tsconfig.json"]) {
  cpSync(resolve(app, path), resolve(cwd, path));
}
const env = { ...process.env, PRESENTLIB_PLAIN_TEST: "1", PRESENTLIB_PLAYGROUND_TOOLS: "1" };
const options = { cwd, env, stdio: "inherit" };
console.log("Offline runtime consumer", cwd);
execFileSync("npm", ["install", "--ignore-scripts", "--offline", "--no-audit", "--no-fund"], {
  ...options, shell: process.platform === "win32",
});
execFileSync(process.execPath, [resolve(playground, "node_modules/typescript/bin/tsc"), "--noEmit"], options);
execFileSync(process.execPath, [resolve(playground, "node_modules/vite/bin/vite.js"), "build"], options);
execFileSync(process.execPath, [resolve(app, "smoke.mjs")], options);
