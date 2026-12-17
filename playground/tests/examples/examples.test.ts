import { describe, expect, it } from "vitest";
import { defaultExampleId, examples } from "../../src/examples";

const REQUIRED_IDS = [
  "welcome",
  "title-slide",
  "flexbox",
  "grid",
  "charts",
  "tables",
  "shapes-diagrams",
  "math",
  "multi-slide-deck",
  "shuttle-rehearsal",
  "morph-tabs",
  "cinematic-timeline",
  "presentlib-trailer",
  "corporate",
  "research",
];
const CATEGORIES = ["Basics", "Layout", "Data", "Diagrams", "Math", "Motion", "Decks"];
const MAX_BYTES = 64 * 1024;

const encoder = new TextEncoder();

describe("examples", () => {
  it("has unique ids", () => {
    const ids = examples.map((e) => e.id);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("contains every required example and a valid default", () => {
    const ids = examples.map((e) => e.id);
    for (const id of REQUIRED_IDS) expect(ids).toContain(id);
    expect(defaultExampleId).toBe("welcome");
    expect(ids).toContain(defaultExampleId);
  });

  it("has at least two multi-file examples", () => {
    const multi = examples.filter((e) => Object.keys(e.files).length > 1);
    expect(multi.length).toBeGreaterThanOrEqual(2);
  });

  for (const example of examples) {
    describe(example.id, () => {
      it("has complete metadata", () => {
        expect(example.title.trim()).not.toBe("");
        expect(example.summary.trim()).not.toBe("");
        expect(example.summary).not.toContain("\n");
        expect(CATEGORIES).toContain(example.category);
        expect(example.entry).toBe("deck.html");
      });

      it("contains its entry file", () => {
        expect(Object.keys(example.files)).toContain(example.entry);
        expect(example.files[example.entry]).toContain("<slide");
      });

      it("links every stylesheet it ships", () => {
        const entry = example.files[example.entry] ?? "";
        for (const name of Object.keys(example.files)) {
          if (name.endsWith(".css")) expect(entry).toContain(`href="${name}"`);
        }
        for (const match of entry.matchAll(/<link[^>]*href="([^"]+)"/g)) {
          expect(Object.keys(example.files)).toContain(match[1]);
        }
      });

      it("avoids features unavailable in the WebAssembly build", () => {
        for (const [name, text] of Object.entries(example.files)) {
          const where = `${example.id}/${name}`;
          expect(text, `${where} <script`).not.toMatch(/<script/i);
          expect(text, `${where} p-for`).not.toContain("p-for");
          expect(text, `${where} p-if`).not.toContain("p-if");
          expect(text, `${where} {{`).not.toContain("{{");
          expect(text, `${where} <component`).not.toMatch(/<component/i);
          expect(text, `${where} <include`).not.toMatch(/<include/i);
          expect(text, `${where} template=`).not.toMatch(/\stemplate\s*=/i);
          expect(text, `${where} http src`).not.toMatch(/src\s*=\s*["']?https?:/i);
          expect(text, `${where} external url`).not.toMatch(/url\(\s*["']?https?:/i);
          expect(text, `${where} @import`).not.toContain("@import");
          expect(text, `${where} external engine`).not.toMatch(/engine\s*=\s*["'](mermaid|drawio)/i);
          expect(text, `${where} unsupported entity`).not.toMatch(
            /&(?!amp;|lt;|gt;|quot;|#(?:[0-9]+|x[0-9a-f]+);|apos;|nbsp;|mdash;|ndash;|ge;|le;)[a-z#0-9]+;/i,
          );
        }
      });

      it("stays within the size budget", () => {
        const total = Object.values(example.files).reduce((sum, t) => sum + encoder.encode(t).length, 0);
        expect(total).toBeLessThanOrEqual(MAX_BYTES);
      });
    });
  }
});
