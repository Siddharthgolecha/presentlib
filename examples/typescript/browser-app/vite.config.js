import { cpSync } from "node:fs";

// Keep both module workers, glue and their WASM URLs together, including under a subpath.
for (const path of ["runtime", "assets"]) {
  cpSync("node_modules/@presentlib/browser/" + path, "public/sdk/" + path, { recursive: true });
}
if (process.env.PRESENTLIB_PLAIN_TEST) {
  cpSync("node_modules/@presentlib/browser/index.js", "public/sdk/index.js");
}
export default { base: "/reports/" };
