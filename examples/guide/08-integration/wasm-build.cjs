// Run with Node after building the nodejs WebAssembly bindings (see chapter 8).
const { mkdirSync, readFileSync, writeFileSync } = require("node:fs");
const { join, resolve } = require("node:path");

const [modulePath, outputPath = "wasm-report"] = process.argv.slice(2);
if (!modulePath) {
  throw new Error("Usage: node wasm-build.cjs <path/to/presentlib_wasm.js> [output-dir]");
}

const { lint_html_with_assets, compile_to_svgs_with_assets, compile_to_pptx_with_assets } =
  require(resolve(modulePath));
const html = readFileSync(join(__dirname, "wasm-status.html"), "utf8");

// The module has no file system. Every file the deck refers to travels in a JSON map from its
// project-relative path to an array of byte values.
const assets = JSON.stringify({
  "wasm-status.css": [...readFileSync(join(__dirname, "wasm-status.css"))],
});

// Advisories report skipped input. missing-font reports that a bundled font measures the text in
// place of the theme font, which the .pptx still names. Stop on anything else.
const problems = JSON.parse(lint_html_with_assets(html, assets)).filter(
  (diagnostic) => diagnostic.level === "warning" || diagnostic.level === "error",
);
if (problems.length > 0) {
  for (const problem of problems) console.error(problem.message);
  process.exitCode = 1;
} else {
  const slides = JSON.parse(compile_to_svgs_with_assets(html, false, assets));
  const pptx = compile_to_pptx_with_assets(html, assets);
  mkdirSync(outputPath, { recursive: true });
  writeFileSync(join(outputPath, "ev-sales.pptx"), pptx);
  slides.forEach((svg, index) => {
    writeFileSync(join(outputPath, `slide-${index + 1}.svg`), svg);
  });
}
