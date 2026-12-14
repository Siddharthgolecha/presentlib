#!/usr/bin/env node
/**
 * check-font-fidelity.mjs
 *
 * Verifies preview font fidelity by rendering text in Chromium using the generated
 * @font-face WOFF2 web fonts and comparing advance widths against the exact horizontal
 * metrics (hmtx) extracted from the vendored TTF files.
 *
 * Run with: node playground/scripts/check-font-fidelity.mjs
 */

import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);

const PLAYGROUND_DIR = resolve(__dirname, "..");
const REPO_ROOT = resolve(PLAYGROUND_DIR, "..");
const TTF_DIR = resolve(REPO_ROOT, "crates/presentlib-fonts/fonts");
const WOFF2_DIR = resolve(PLAYGROUND_DIR, "public/fonts");

const SAMPLES = [
  "The quick brown fox jumps over the lazy dog 1234567890",
  "Presentations: (100% fidelity, $50M revenue; [2025/2026]).",
  "SPHINX OF BLACK QUARTZ, JUDGE MY VOW!",
  "function calculateTotal(items: Item[]): number { return items.length; }",
];

const FAMILIES_AND_FACES = [
  { family: "Liberation Sans", weight: 400, file: "LiberationSans-Regular" },
  { family: "Liberation Sans", weight: 700, file: "LiberationSans-Bold" },
  { family: "Liberation Serif", weight: 400, file: "LiberationSerif-Regular" },
  { family: "Liberation Serif", weight: 700, file: "LiberationSerif-Bold" },
  { family: "Liberation Mono", weight: 400, file: "LiberationMono-Regular" },
  { family: "Liberation Mono", weight: 700, file: "LiberationMono-Bold" },
  { family: "Carlito", weight: 400, file: "Carlito-Regular" },
  { family: "Carlito", weight: 700, file: "Carlito-Bold" },
  { family: "Caladea", weight: 400, file: "Caladea-Regular" },
  { family: "Caladea", weight: 700, file: "Caladea-Bold" },
];

/**
 * Computes exact unkerned advance width for sample strings using TTF hmtx tables.
 */
function getExpectedMetrics() {
  const pyCode = `
import json, os, sys
from fontTools.ttLib import TTFont

ttf_dir = sys.argv[1]
samples = ${JSON.stringify(SAMPLES)}
faces = ${JSON.stringify(FAMILIES_AND_FACES)}

results = {}
for face in faces:
    ttf_path = os.path.join(ttf_dir, face["file"] + ".ttf")
    tt = TTFont(ttf_path)
    upem = tt['head'].unitsPerEm
    cmap = tt.getBestCmap()
    hmtx = tt['hmtx']
    
    face_key = f"{face['family']}:{face['weight']}"
    results[face_key] = {}
    
    for s in samples:
        total_adv = 0
        for ch in s:
            gid = cmap.get(ord(ch), 0)
            adv, _ = hmtx[gid]
            total_adv += adv
        # Advance width in points/pixels at 100px font-size
        results[face_key][s] = (total_adv / upem) * 100.0

print(json.dumps(results))
`;

  const output = execFileSync("python3", ["-c", pyCode, TTF_DIR], { encoding: "utf-8" });
  return JSON.parse(output);
}

async function main() {
  console.log("=== presentlib Preview Font Fidelity Checker ===");
  console.log("Extracting ground-truth metrics from TTF hmtx tables...");
  const expectedMetrics = getExpectedMetrics();

  console.log("Launching headless Chromium via Playwright...");
  const browser = await chromium.launch({ headless: true });
  const page = await browser.newPage();

  // Load all fonts directly into document.fonts using FontFace API
  const fontLoads = FAMILIES_AND_FACES.map((face) => {
    const woff2Path = resolve(WOFF2_DIR, `${face.file}.woff2`);
    const fontBase64 = readFileSync(woff2Path).toString("base64");
    return {
      family: face.family,
      weight: face.weight,
      base64: fontBase64,
    };
  });

  const html = `
<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
</head>
<body>
  <div id="container"></div>
  <script>
    window.loadFonts = async function(fonts) {
      for (const f of fonts) {
        const fontFace = new FontFace(f.family, \`url(data:font/woff2;base64,\${f.base64})\`, {
          weight: String(f.weight),
          style: 'normal',
          display: 'block'
        });
        await fontFace.load();
        document.fonts.add(fontFace);
      }
      await document.fonts.ready;
    };
  </script>
</body>
</html>
`;

  await page.setContent(html);
  await page.evaluate((fonts) => window.loadFonts(fonts), fontLoads);

  console.log("\nMeasuring rendered text advance widths in Chromium (100px font size)...");
  console.log(
    `${"Family".padEnd(18)} ${"Weight".padEnd(8)} ${"Sample".padEnd(25)} ${"Expected px".padStart(12)} ${"Measured px".padStart(12)} ${"Diff %".padStart(8)} ${"Status".padStart(8)}`
  );
  console.log("-".repeat(95));

  let passedCount = 0;
  let totalCount = 0;
  let maxDiffPct = 0;

  for (const face of FAMILIES_AND_FACES) {
    const faceKey = `${face.family}:${face.weight}`;
    const faceExpected = expectedMetrics[faceKey];

    // Ensure the specific font face is fully loaded
    await page.evaluate(
      ({ family, weight }) => document.fonts.load(`${weight} 100px "${family}"`),
      { family: face.family, weight: face.weight }
    );

    for (let i = 0; i < SAMPLES.length; i++) {
      const sample = SAMPLES[i];
      const expected = faceExpected[sample];

      // Measure using SVG getComputedTextLength
      const measured = await page.evaluate(
        ({ family, weight, text }) => {
          const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
          svg.setAttribute("width", "10000");
          svg.setAttribute("height", "500");
          const textEl = document.createElementNS("http://www.w3.org/2000/svg", "text");
          textEl.setAttribute("x", "0");
          textEl.setAttribute("y", "100");
          textEl.style.fontFamily = `'${family}'`;
          textEl.style.fontWeight = `${weight}`;
          textEl.style.fontSize = "100px";
          textEl.style.fontStyle = "normal";
          textEl.style.fontKerning = "none";
          textEl.style.fontVariantLigatures = "none";
          textEl.style.letterSpacing = "0px";
          textEl.textContent = text;
          svg.appendChild(textEl);
          document.body.appendChild(svg);

          const len = textEl.getComputedTextLength();
          document.body.removeChild(svg);
          return len;
        },
        { family: face.family, weight: face.weight, text: sample }
      );

      const diffPct = (Math.abs(measured - expected) / expected) * 100.0;
      if (diffPct > maxDiffPct) {
        maxDiffPct = diffPct;
      }

      totalCount++;
      const passed = diffPct <= 0.5;
      if (passed) passedCount++;

      const shortSample = sample.length > 22 ? sample.substring(0, 22) + "..." : sample;
      const statusStr = passed ? "PASS" : "FAIL";

      console.log(
        `${face.family.padEnd(18)} ${String(face.weight).padEnd(8)} ${shortSample.padEnd(25)} ` +
          `${expected.toFixed(3).padStart(12)} ${measured.toFixed(3).padStart(12)} ` +
          `${diffPct.toFixed(4).padStart(7)}% ${statusStr.padStart(8)}`
      );
    }
  }

  await browser.close();

  console.log("-".repeat(95));
  console.log(
    `Fidelity check completed: ${passedCount}/${totalCount} tests passed (Max diff: ${maxDiffPct.toFixed(4)}%, threshold: 0.5%).`
  );

  if (passedCount !== totalCount) {
    console.error("Error: Font fidelity check failed!");
    process.exit(1);
  }

  console.log("All font preview advance metrics match TTF hmtx ground truth perfectly!");
}

main().catch((err) => {
  console.error("Fidelity script error:", err);
  process.exit(1);
});
