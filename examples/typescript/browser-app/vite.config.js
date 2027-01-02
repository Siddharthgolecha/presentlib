import { cpSync, readFileSync, writeFileSync } from "node:fs";

// Keep both module workers, glue and their WASM URLs together, including under a subpath.
for (const path of ["runtime", "assets"]) {
  cpSync("node_modules/@presentlib/browser/" + path, "public/sdk/" + path, { recursive: true });
}
cpSync("node_modules/@presentlib/browser/index.js", "public/sdk/index.js");
if (process.env.PRESENTLIB_COMPARE) {
  const root = (process.env.PRESENTLIB_COMPARE === "1" ? "node_modules/pptxgenjs" : process.env.PRESENTLIB_COMPARE);
  if (JSON.parse(readFileSync(root + "/package.json")).version !== "4.0.1") throw Error("Expected pptxgenjs 4.0.1");
  cpSync(root + "/dist/pptxgen.bundle.js", "public/pptxgen.bundle.js");
  cpSync("compare.html", "public/compare.html");
  cpSync("sales.js", "public/sales.js");
}
if (process.env.PRESENTLIB_PLAIN_TEST) {
  const original = readFileSync("public/sdk/runtime/worker.js", "utf8");
  const skewed = original.replace(/JSON.parse\((\w+\.sdkInfo\(\))\)/, '({...JSON.parse($1),engine:"0.0.0"})');
  if (original === skewed) throw Error("Worker handshake missing");
  writeFileSync("public/sdk/runtime/skewed.js", skewed);
}
// Keep the SDK external to the production bundle so Vite does not emit a second
// copy of the compiler worker with broken module-relative glue URLs.
export default {
  base: "/reports/",
  build: { rollupOptions: { external: ["@presentlib/browser"] } },
};
