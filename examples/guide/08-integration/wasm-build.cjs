// Run with Node after building the nodejs WebAssembly bindings (see chapter 8).
const { mkdirSync, readFileSync, writeFileSync } = require("node:fs");
const { join, resolve } = require("node:path");

const [modulePath, outputPath = "wasm-report"] = process.argv.slice(2);
if (!modulePath) {
  throw new Error("Usage: node wasm-build.cjs <path/to/presentlib_wasm.js> [output-dir]");
}

const { lint_html, compile_to_svgs, compile_to_pptx } = require(resolve(modulePath));
const html = readFileSync(join(__dirname, "wasm-status.html"), "utf8");

const diagnostics = JSON.parse(lint_html(html));
if (diagnostics.length > 0) {
  for (const diagnostic of diagnostics) console.error(diagnostic.message);
  process.exitCode = 1;
} else {
  const slides = JSON.parse(compile_to_svgs(html, false));
  const pptx = compile_to_pptx(html);
  mkdirSync(outputPath, { recursive: true });
  writeFileSync(join(outputPath, "order-readiness.pptx"), pptx);
  slides.forEach((svg, index) => {
    writeFileSync(join(outputPath, `slide-${index + 1}.svg`), svg);
  });
}
