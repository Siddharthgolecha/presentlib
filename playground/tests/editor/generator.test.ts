import { describe, it, expect } from "vitest";
// @ts-ignore
import { execSync } from "node:child_process";
// @ts-ignore
import { readFileSync } from "node:fs";
// @ts-ignore
import { resolve, dirname } from "node:path";
// @ts-ignore
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);
const scriptPath = resolve(__dirname, "../../scripts/gen-language-metadata.mjs");

describe("Metadata Generator --check", () => {
  it("verifies that language.generated.json is up-to-date with docs and Rust source", () => {
    // Run generator in --check mode
    const output = execSync(`node "${scriptPath}" --check`, {
      encoding: "utf-8",
    });
    expect(output).toContain("Metadata check passed");
  });

  it("includes metadata for native media authoring elements", () => {
    const metadata = JSON.parse(readFileSync(
      resolve(__dirname, "../../src/editor/language.generated.json"),
      "utf-8",
    ));
    const track = metadata.tags.find((tag: { name: string }) => tag.name === "track");
    expect(track).toBeDefined();
    expect(track.selfClosing).toBe(true);
    const attributes = new Map(
      track.attributes.map((attribute: { name: string }) => [attribute.name, attribute]),
    );
    expect(attributes.has("src")).toBe(true);
    expect(attributes.has("label")).toBe(true);
    expect(attributes.get("kind")).toMatchObject({ values: ["captions", "subtitles"] });
    expect(attributes.has("srclang")).toBe(true);
    expect(attributes.get("default")).toMatchObject({ values: ["true", "false"] });

    const model3d = metadata.tags.find((tag: { name: string }) => tag.name === "model3d");
    expect(model3d).toBeDefined();
    const modelAttributes = new Map(
      model3d.attributes.map((attribute: { name: string }) => [attribute.name, attribute]),
    );
    for (const name of ["src", "poster", "pitch", "yaw", "roll", "native-view"]) {
      expect(modelAttributes.has(name)).toBe(true);
    }
  });
});
