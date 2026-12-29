import { describe, expect, it } from "vitest";
import type { ExampleProject } from "../../src/sdk/types";
import {
  LIMITS,
  checkAddAssetFile,
  checkAddTextFile,
  checkProjectPath,
  defaultProject,
  isTextPath,
  isSupportedAssetPath,
  normalizeAssetPath,
  projectFromExample,
  validateProject,
} from "../../src/ui/lib/project";

const example: ExampleProject = {
  id: "title-slide",
  title: "Title slide",
  summary: "s",
  category: "c",
  entry: "deck.html",
  files: { "deck.html": "<deck/>", "styles.css": "x{}" },
};

describe("normalizeAssetPath parity with Rust", () => {
  // Cases copied from the #[test]s in crates/presentlib-ir/src/assets.rs.
  const accepted: Array<[string, string]> = [
    ["a/b.png", "a/b.png"],
    ["./a//b.png", "a/b.png"],
    ["a/../b.png", "b.png"],
    ["a\\b.png", "a/b.png"],
  ];
  const rejected = ["", "/etc/passwd", "../x", "a/../../x", "C:/x", "https://x/y.png", "data:image/png;base64,AA", "a\0b", ".", "./"];

  it.each(accepted)("normalises %j to %j", (input, expected) => {
    expect(normalizeAssetPath(input)).toBe(expected);
  });

  it.each(rejected)("rejects %j", (input) => {
    expect(normalizeAssetPath(input)).toBeNull();
  });

  it("extra edge cases agree with the Rust algorithm", () => {
    expect(normalizeAssetPath("a:")).toBeNull(); // two-char first segment ending in ':' is a drive letter
    expect(normalizeAssetPath("a:/x")).toBeNull();
    expect(normalizeAssetPath("ab:")).toBe("ab:");
    expect(normalizeAssetPath("x/C:")).toBe("x/C:");
    expect(normalizeAssetPath("C:")).toBeNull();
    expect(normalizeAssetPath("c:\\x")).toBeNull();
    expect(normalizeAssetPath("a/b/../../c")).toBe("c");
    expect(normalizeAssetPath("a/..")).toBeNull();
    expect(normalizeAssetPath("\\a")).toBeNull();
    expect(normalizeAssetPath("a//")).toBe("a");
    expect(normalizeAssetPath("..\\x")).toBeNull();
    expect(normalizeAssetPath("é/ü.png")).toBe("é/ü.png");
  });

  it("covers every literal in the Rust unit tests", async () => {
    // Node-only (no @types/node in this project): load the Rust source through a computed specifier.
    const fsName = "node:fs";
    const fs = (await import(/* @vite-ignore */ fsName)) as { readFileSync(p: URL, enc: string): string };
    const src = fs.readFileSync(new URL("../../../crates/presentlib-ir/src/assets.rs", import.meta.url), "utf8");
    const block = /fn rejects_escapes_and_foreign_schemes\(\) \{[\s\S]*?for bad in \[([\s\S]*?)\]/.exec(src);
    expect(block, "Rust test block not found").not.toBeNull();
    const literals = [...block![1]!.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) =>
      m[1]!.replace(/\\0/g, "\0").replace(/\\\\/g, "\\"),
    );
    expect(literals.length).toBeGreaterThanOrEqual(8);
    for (const lit of literals) {
      expect(normalizeAssetPath(lit), JSON.stringify(lit)).toBeNull();
    }
    expect(literals.sort()).toEqual([...rejected].sort());
  });
});

describe("checkProjectPath", () => {
  it.each(["deck.html", "a/b.css", "img/logo.png", "é.html"])("accepts %j", (p) => {
    expect(checkProjectPath(p)).toBeNull();
  });

  it.each(["", "../x", "/abs", "./a", "a//b", "a/./b", "a\\b", "a/../b", "C:/x", "http://x", "project.json", "a/__proto__/b", "constructor", "a/prototype/b", "x".repeat(300)])(
    "rejects %j",
    (p) => {
      expect(checkProjectPath(p)).not.toBeNull();
    },
  );
});

describe("isTextPath", () => {
  it.each([
    ["a.html", true],
    ["a.HTM", true],
    ["a/b.css", true],
    ["x.svg", true],
    ["n.txt", true],
    ["r.md", true],
    ["d.json", true],
    ["a.png", false],
    ["a.woff2", false],
    ["Makefile", false],
    [".html", false],
    ["dir.html/file", false],
  ])("%j -> %j", (p, expected) => {
    expect(isTextPath(p)).toBe(expected);
  });
});

describe("supported asset uploads", () => {
  it.each(["photo.PNG", "fonts/brand.otf", "vector.svg", "music.mp3", "slides.pptx", "data.json"])("accepts %s", (path) => {
    expect(isSupportedAssetPath(path)).toBe(true);
  });

  it.each(["program.exe", "archive.zip", "font.woff2", "notes.md", "deck.html"])("rejects %s", (path) => {
    expect(isSupportedAssetPath(path)).toBe(false);
  });
});

describe("project construction", () => {
  it("projectFromExample deep-copies files and records the example id", () => {
    const p = projectFromExample(example);
    expect(p.exampleId).toBe("title-slide");
    expect(p.name).toBe("Title slide");
    expect(p.files).toEqual(example.files);
    p.files["deck.html"] = "changed";
    expect(example.files["deck.html"]).toBe("<deck/>");
    expect(p.assets).toEqual({});
  });

  it("defaultProject uses the example or a valid blank deck", () => {
    expect(defaultProject(example).exampleId).toBe("title-slide");
    const blank = defaultProject();
    expect(blank.exampleId).toBeNull();
    expect(validateProject(blank).ok).toBe(true);
    expect(blank.files[blank.entry]).toContain("<slide>");
  });
});

describe("validateProject", () => {
  it("keeps text and binary paths distinct at validation and insertion", () => {
    const path = "shared.svg";
    const project = defaultProject();
    const bytes = Uint8Array.of(1);
    project.files[path] = "<svg/>";
    expect(checkAddAssetFile(project, path, bytes)).toMatch(/conflicts with a text file/);
    project.assets[path] = bytes;
    expect(validateProject(project).ok).toBe(false);
    delete project.files[path];
    expect(checkAddTextFile(project, path, "<svg/>")).toMatch(/conflicts with an asset/);
  });
  const base = () => ({ ...projectFromExample(example) });
  const err = (p: unknown): string => {
    const r = validateProject(p);
    if (r.ok) throw new Error("expected failure");
    return r.error;
  };

  it("accepts a valid project and returns a copy", () => {
    const p = base();
    const r = validateProject(p);
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.project).toEqual(p);
      expect(r.project.files).not.toBe(p.files);
    }
  });

  it("rejects non-objects and wrong field types", () => {
    for (const bad of [null, undefined, 1, "x", [], { ...base(), name: 3 }, { ...base(), files: [] }, { ...base(), assets: null }, { ...base(), updatedAt: "now" }, { ...base(), exampleId: 4 }, { ...base(), updatedAt: NaN }]) {
      expect(validateProject(bad).ok).toBe(false);
    }
  });

  it("rejects bad paths in files and assets", () => {
    expect(err({ ...base(), files: { "deck.html": "x", "../evil.html": "y" } })).toMatch(/valid project-relative path/);
    expect(err({ ...base(), assets: { "/abs.png": new Uint8Array(1) } })).toMatch(/valid project-relative path/);
    expect(err({ ...base(), files: { "deck.html": "x", "a//b.css": "y" } })).toMatch(/not normalised/);
  });

  it("requires the entry to be one of the files", () => {
    expect(err({ ...base(), entry: "missing.html" })).toMatch(/Entry file/);
    expect(err({ ...base(), entry: "toString" })).toMatch(/Entry file/);
  });

  it("rejects non-string file contents and non-binary assets", () => {
    expect(err({ ...base(), files: { "deck.html": 1 } })).toMatch(/must contain text/);
    expect(err({ ...base(), assets: { "a.png": "bytes" } })).toMatch(/binary/);
  });

  it(`caps file count at ${LIMITS.maxTextFiles}`, () => {
    const files: Record<string, string> = {};
    for (let i = 0; i < LIMITS.maxTextFiles; i++) files[`f${i}.html`] = "";
    expect(validateProject({ ...base(), entry: "f0.html", files }).ok).toBe(true);
    files["one-too-many.html"] = "";
    expect(err({ ...base(), entry: "f0.html", files })).toMatch(/Too many files/);
  });

  it("caps total text at 2 MiB in UTF-8 bytes", () => {
    const half = "a".repeat(1024 * 1024);
    expect(validateProject({ ...base(), files: { "deck.html": half, "b.css": half } }).ok).toBe(true);
    expect(err({ ...base(), files: { "deck.html": half, "b.css": `${half}a` } })).toMatch(/2 MiB/);
    // 3-byte characters count as 3 bytes.
    const euro = "€".repeat(Math.ceil((2 * 1024 * 1024) / 3) + 1);
    expect(err({ ...base(), files: { "deck.html": euro } })).toMatch(/2 MiB/);
  });

  it("caps assets per item, in total and by count", () => {
    expect(err({ ...base(), assets: { "a.png": new Uint8Array(LIMITS.maxAssetBytes + 1) } })).toMatch(/per-asset/);
    const chunk = new Uint8Array(LIMITS.maxAssetBytes);
    const assets: Record<string, Uint8Array> = {};
    for (let i = 0; i < 5; i++) assets[`a${i}.png`] = chunk;
    expect(err({ ...base(), assets })).toMatch(/total limit/);
    const many: Record<string, Uint8Array> = {};
    for (let i = 0; i <= LIMITS.maxAssets; i++) many[`a${i}.bin`] = new Uint8Array(0);
    expect(err({ ...base(), assets: many })).toMatch(/Too many assets/);
  });

  it("checkAddTextFile and checkAddAssetFile enforce aggregate project budgets", () => {
    const p = base();
    const nearLimit = "a".repeat(LIMITS.maxTextBytes - 10);
    p.files["deck.html"] = nearLimit;
    expect(checkAddTextFile(p, "extra.html", "x".repeat(20))).toMatch(/2 MiB/);
    expect(checkAddTextFile(p, "extra.html", "ok")).toBeNull();

    for (let i = 1; i < LIMITS.maxTextFiles; i++) {
      p.files[`s${i}.html`] = "x";
    }
    expect(checkAddTextFile(p, "deck.html", "replacement")).toBeNull();
    expect(checkAddTextFile(p, "overflow.html", "x")).toMatch(/Too many text files/);

    const replacement = base();
    replacement.files["deck.html"] = "a".repeat(LIMITS.maxTextBytes - 1);
    replacement.files["styles.css"] = "b";
    expect(checkAddTextFile(replacement, "deck.html", "c".repeat(LIMITS.maxTextBytes - 1))).toBeNull();
    expect(checkAddTextFile(replacement, "deck.html", "c".repeat(LIMITS.maxTextBytes))).toMatch(/2 MiB/);

    p.assets["a.png"] = new Uint8Array(LIMITS.maxAssetBytes);
    p.assets["b.png"] = new Uint8Array(LIMITS.maxAssetBytes);
    p.assets["c.png"] = new Uint8Array(LIMITS.maxAssetBytes);
    p.assets["d.png"] = new Uint8Array(LIMITS.maxAssetBytes);
    expect(checkAddAssetFile(p, "e.png", new Uint8Array(1))).toMatch(/64 MiB/);
  });
});
