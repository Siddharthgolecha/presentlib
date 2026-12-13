import { describe, it, expect } from "vitest";
// @ts-ignore
import { execSync } from "node:child_process";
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
});
