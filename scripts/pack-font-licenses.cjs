const fs = require("node:fs");
const path = require("node:path");

// Both the native compiler and the WASM compiler embed the same font set.
module.exports = function includeFontLicenses(destination) {
  const fonts = path.resolve(__dirname, "../crates/presentlib-fonts/fonts");
  const names = fs.readdirSync(fonts).filter(file => /^LICENSE-.*\.txt$/.test(file));
  if (names.length === 0) throw new Error("Missing embedded font licenses");
  for (const file of names) fs.copyFileSync(path.join(fonts, file), path.join(destination, file));
  return names;
};
