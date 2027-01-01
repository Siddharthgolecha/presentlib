// Build the actual Playground worker graph, including its nested isolated script worker.
import { build } from "../../playground/node_modules/vite/dist/node/index.js";
import { copyFile, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";

const root = fileURLToPath(new URL(".", import.meta.url));
const dist = resolve(root, "dist");
const author = resolve(root, "../presentlib-node");
const { version } = JSON.parse(await readFile(resolve(author, "package.json"), "utf8"));
const factory = createRequire(import.meta.url)(resolve(author, "author.cjs"));
await build({
  plugins: [{
    name: "portable-authoring",
    transform(source, id) {
      if (id !== resolve(root, "index.js").replaceAll("\\", "/")) return;
      return source.replace('export * from "../presentlib-node/author.cjs";',
        'export { ' + Object.keys(factory).join(", ") + ' } from "../presentlib-node/author.cjs";');
    },
  }],
  root, configFile: false, publicDir: false, base: "./",
  define: { __SDK_VERSION__: JSON.stringify(version) },
  worker: { format: "es", rollupOptions: { output: { entryFileNames: "runtime/[name].js" } } },
  build: {
    target: "es2022", assetsInlineLimit: 0, outDir: dist,
    rollupOptions: {
      input: resolve(root, "index.js"),
      preserveEntrySignatures: "strict",
      output: { entryFileNames: "index.js" },
    },
  },
});
await copyFile(resolve(root, "../../playground/node_modules/@bjorn3/browser_wasi_shim/LICENSE-APACHE"), resolve(dist, "WASI-LICENSE-APACHE"));
await copyFile(resolve(root, "../../playground/node_modules/@bjorn3/browser_wasi_shim/LICENSE-MIT"), resolve(dist, "WASI-LICENSE-MIT"));
createRequire(import.meta.url)("../../scripts/pack-font-licenses.cjs")(dist);
await copyFile(resolve(root, "../../LICENSE"), resolve(dist, "LICENSE"));
await copyFile(resolve(root, "../../docs/sdk/browser.md"), resolve(dist, "README.md"));
for (const file of ["author.d.ts", "spec.d.ts"]) {
  const declaration = await readFile(resolve(author, file), "utf8");
  await writeFile(resolve(dist, file), declaration.replaceAll('"./spec"', '"./spec.js"'));
}
const declaration = await readFile(resolve(author, "index.d.ts"), "utf8");
const result = declaration.match(/export interface SdkResult \{[\s\S]*?\n\}/)?.[0];
if (!result) throw new Error("Missing SDK result declaration");
await writeFile(resolve(dist, "result.d.ts"), result);
const types = await readFile(resolve(root, "../../playground/src/sdk/types.ts"), "utf8");
await writeFile(resolve(dist, "types.d.ts"), types.replace("../../../crates/presentlib-cli/src/player/player.mjs", "./player.mjs"));
await copyFile(resolve(root, "../presentlib-cli/src/player/player.d.mts"), resolve(dist, "player.d.mts"));
await copyFile(resolve(root, "index.d.ts"), resolve(dist, "index.d.ts"));
await writeFile(resolve(dist, "package.json"), JSON.stringify({
  name: "@presentlib/browser", version, type: "module", license: "Apache-2.0",
  exports: { ".": { types: "./index.d.ts", default: "./index.js" }, "./runtime/*": "./runtime/*", "./assets/*": "./assets/*" },
  types: "./index.d.ts", main: "./index.js", sideEffects: false,
}, null, 2));
execFileSync(process.platform === "win32" ? "npm.cmd" : "npm", ["pack", "--ignore-scripts"], { cwd: dist, stdio: "inherit", shell: process.platform === "win32" });
