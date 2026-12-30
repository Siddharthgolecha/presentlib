// @ts-ignore
import { execFileSync } from "node:child_process";
// @ts-ignore
import { createHash } from "node:crypto";
// @ts-ignore
import { existsSync, readdirSync, readFileSync } from "node:fs";
// @ts-ignore
import { dirname, resolve } from "node:path";
// @ts-ignore
import { fileURLToPath } from "node:url";
import { beforeAll, describe, expect, it } from "vitest";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);

const PLAYGROUND_DIR = resolve(__dirname, "../..");
const REPO_ROOT = resolve(PLAYGROUND_DIR, "..");
const SCRIPT_PATH = resolve(REPO_ROOT, "scripts/build-web-fonts.py");
const TTF_DIR = resolve(REPO_ROOT, "crates/presentlib-fonts/fonts");
const PUBLIC_FONTS_DIR = resolve(PLAYGROUND_DIR, "public/fonts");
const CSS_PATH = resolve(PLAYGROUND_DIR, "src/styles/fonts.generated.css");
const MANIFEST_PATH = resolve(PUBLIC_FONTS_DIR, "manifest.json");
const LICENSES_DIR = resolve(PUBLIC_FONTS_DIR, "LICENSES");
const LICENSES_TXT = resolve(PUBLIC_FONTS_DIR, "LICENSES.txt");

const BUNDLED_FAMILIES = [
  "Liberation Sans",
  "Liberation Serif",
  "Liberation Mono",
  "Carlito",
  "Caladea",
];

interface ManifestEntry {
  family: string;
  weight: number;
  style: string;
  file: string;
  sha256: string;
  bytes: number;
}

interface ParsedFontFace {
  family: string;
  style: string;
  weight: number;
  display: string;
  src: string;
}

function parseFontFaces(cssContent: string): ParsedFontFace[] {
  const faces: ParsedFontFace[] = [];
  const regex = /@font-face\s*\{([^}]+)\}/g;
  let match: RegExpExecArray | null;

  while ((match = regex.exec(cssContent)) !== null) {
    const block = match[1] ?? "";
    const familyMatch = block.match(/font-family:\s*['"]?([^'";]+)['"]?;/);
    const styleMatch = block.match(/font-style:\s*([^;]+);/);
    const weightMatch = block.match(/font-weight:\s*([^;]+);/);
    const displayMatch = block.match(/font-display:\s*([^;]+);/);
    const srcMatch = block.match(/src:\s*([^;]+);/);

    const family = familyMatch?.[1]?.trim();
    const style = styleMatch?.[1]?.trim();
    const weightStr = weightMatch?.[1]?.trim();
    const display = displayMatch?.[1]?.trim();
    const src = srcMatch?.[1]?.trim();

    if (family && style && weightStr && display && src) {
      faces.push({
        family,
        style,
        weight: Number.parseInt(weightStr, 10),
        display,
        src,
      });
    }
  }

  return faces;
}

describe("Web Fonts Build & CSS Fidelity", () => {
  beforeAll(() => {
    // Run the generator script before running assertions. Subsetting 20 faces is slow on a cold CI runner.
    execFileSync("python3", [SCRIPT_PATH], { stdio: "pipe" });
  }, 120_000);

  it("builds 20 WOFF2 files corresponding to all vendored TTFs", () => {
    const ttfFiles = (readdirSync(TTF_DIR) as string[]).filter((f: string) => f.endsWith(".ttf"));
    expect(ttfFiles).toHaveLength(20);

    for (const ttf of ttfFiles) {
      const stem = ttf.replace(/\.ttf$/, "");
      const woff2Path = resolve(PUBLIC_FONTS_DIR, `${stem}.woff2`);
      expect(existsSync(woff2Path), `Missing ${woff2Path}`).toBe(true);
    }
  });

  it("every generated WOFF2 file starts with the wOF2 magic header", () => {
    const woff2Files = (readdirSync(PUBLIC_FONTS_DIR) as string[]).filter((f: string) => f.endsWith(".woff2"));
    expect(woff2Files).toHaveLength(20);

    for (const file of woff2Files) {
      const buffer = readFileSync(resolve(PUBLIC_FONTS_DIR, file));
      // 'wOF2' in ASCII: 0x77, 0x4F, 0x46, 0x32
      const magic = buffer.subarray(0, 4).toString("ascii");
      expect(magic).toBe("wOF2");
    }
  });

  it("emits manifest.json matching generated files, sizes, and sha256 hashes", () => {
    expect(existsSync(MANIFEST_PATH)).toBe(true);
    const manifest: ManifestEntry[] = JSON.parse(readFileSync(MANIFEST_PATH, "utf-8"));
    expect(manifest).toHaveLength(20);

    for (const entry of manifest) {
      const filePath = resolve(PUBLIC_FONTS_DIR, entry.file);
      expect(existsSync(filePath)).toBe(true);

      const buffer = readFileSync(filePath);
      expect(buffer.length).toBe(entry.bytes);

      const hash = createHash("sha256").update(buffer).digest("hex");
      expect(hash).toBe(entry.sha256);

      expect([400, 700]).toContain(entry.weight);
      expect(["normal", "italic"]).toContain(entry.style);
      expect(BUNDLED_FAMILIES).toContain(entry.family);
    }
  });

  it("emits fonts.generated.css with exactly one @font-face per vendored TTF", () => {
    expect(existsSync(CSS_PATH)).toBe(true);
    const css = readFileSync(CSS_PATH, "utf-8");
    const faces = parseFontFaces(css);
    expect(faces).toHaveLength(20);

    // No unicode-range should be present
    expect(css).not.toContain("unicode-range");

    for (const face of faces) {
      expect(BUNDLED_FAMILIES).toContain(face.family);
      expect([400, 700]).toContain(face.weight);
      expect(["normal", "italic"]).toContain(face.style);
      expect(face.display).toBe("block");
      expect(face.src).toMatch(/^url\('\/fonts\/[A-Za-z0-9-]+\.woff2'\)\s+format\('woff2'\)$/);
    }
  });

  it("every bundled family has all 4 styles (Regular, Bold, Italic, BoldItalic)", () => {
    const css = readFileSync(CSS_PATH, "utf-8");
    const faces = parseFontFaces(css);

    for (const family of BUNDLED_FAMILIES) {
      const familyFaces = faces.filter((f) => f.family === family);
      expect(familyFaces, `Family ${family} must have 4 styles`).toHaveLength(4);

      const regular = familyFaces.find((f) => f.weight === 400 && f.style === "normal");
      const bold = familyFaces.find((f) => f.weight === 700 && f.style === "normal");
      const italic = familyFaces.find((f) => f.weight === 400 && f.style === "italic");
      const boldItalic = familyFaces.find((f) => f.weight === 700 && f.style === "italic");

      expect(regular, `${family} missing regular (400 normal)`).toBeDefined();
      expect(bold, `${family} missing bold (700 normal)`).toBeDefined();
      expect(italic, `${family} missing italic (400 italic)`).toBeDefined();
      expect(boldItalic, `${family} missing bold italic (700 italic)`).toBeDefined();
    }
  });

  it("font family names in manifest match TTF name tables", () => {
    const manifest: ManifestEntry[] = JSON.parse(readFileSync(MANIFEST_PATH, "utf-8"));

    // Query python fontTools to verify name table values directly
    const pyScript = `
import json, glob, os, sys
from fontTools.ttLib import TTFont

results = {}
for p in glob.glob(os.path.join(sys.argv[1], '*.ttf')):
    tt = TTFont(p)
    name = tt['name'].getBestFamilyName()
    subname = tt['name'].getBestSubFamilyName() or ''
    os2 = tt.get('OS/2')
    weight = os2.usWeightClass if os2 else 400
    is_italic = bool(os2.fsSelection & (1 << 0)) if os2 else ('italic' in subname.lower())
    results[os.path.basename(p).replace('.ttf', '.woff2')] = {
        'family': name,
        'weight': weight,
        'style': 'italic' if is_italic else 'normal'
    }
print(json.dumps(results))
`;
    const pyOutput = execFileSync("python3", ["-c", pyScript, TTF_DIR], { encoding: "utf-8" });
    const expected = JSON.parse(pyOutput) as Record<string, { family: string; weight: number; style: string }>;

    for (const entry of manifest) {
      const exp = expected[entry.file];
      expect(exp, `Unexpected file in manifest: ${entry.file}`).toBeDefined();
      if (exp) {
        expect(entry.family).toBe(exp.family);
        expect(entry.weight).toBe(exp.weight);
        expect(entry.style).toBe(exp.style);
      }
    }
  });

  it("copies SIL OFL and Apache licenses and generates LICENSES.txt", () => {
    expect(existsSync(LICENSES_DIR)).toBe(true);
    expect(existsSync(LICENSES_TXT)).toBe(true);

    const licenses = readdirSync(LICENSES_DIR) as string[];
    expect(licenses).toContain("LICENSE-Liberation.txt");
    expect(licenses).toContain("LICENSE-Carlito.txt");
    expect(licenses).toContain("LICENSE-Caladea.txt");
    expect(licenses).toContain("LICENSE-Caladea-Apache-2.0.txt");

    const txtContent = readFileSync(LICENSES_TXT, "utf-8");
    expect(txtContent).toContain("Liberation Sans");
    expect(txtContent).toContain("Carlito");
    expect(txtContent).toContain("Caladea");
    expect(txtContent).toContain("SIL Open Font License");
  });
});
