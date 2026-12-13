import { describe, expect, it } from "vitest";
import { fileDiagnostics, sortDiagnostics } from "../../src/sdk/diagnostics.js";
import type { Diagnostic } from "../../src/sdk/types.js";

describe("diagnostics helpers", () => {
  const sampleDiagnostics: Diagnostic[] = [
    {
      severity: "info",
      code: "font-info",
      message: "Font substituted",
      file: "styles.css",
      line: 10,
      column: 5,
      slide: 1,
      nodeId: null,
    },
    {
      severity: "error",
      code: "html-parse",
      message: "Unclosed tag",
      file: "deck.html",
      line: 12,
      column: 1,
      slide: 1,
      nodeId: "heading",
    },
    {
      severity: "warning",
      code: "css-parse",
      message: "Unknown property",
      file: "styles.css",
      line: 2,
      column: 3,
      slide: null,
      nodeId: null,
    },
    {
      severity: "error",
      code: "limit-exceeded",
      message: "Source size exceeded",
      file: null,
      line: null,
      column: null,
      slide: null,
      nodeId: null,
    },
    {
      severity: "error",
      code: "html-parse",
      message: "Duplicate ID",
      file: "deck.html",
      line: 5,
      column: 2,
      slide: 1,
      nodeId: "dup",
    },
  ];

  it("fileDiagnostics filters by file name", () => {
    const deckDiags = fileDiagnostics(sampleDiagnostics, "deck.html");
    expect(deckDiags).toHaveLength(2);
    expect(deckDiags.every((d) => d.file === "deck.html")).toBe(true);

    const cssDiags = fileDiagnostics(sampleDiagnostics, "styles.css");
    expect(cssDiags).toHaveLength(2);
    expect(cssDiags.every((d) => d.file === "styles.css")).toBe(true);

    const missingDiags = fileDiagnostics(sampleDiagnostics, "missing.html");
    expect(missingDiags).toHaveLength(0);
  });

  it("sortDiagnostics sorts by severity, file, line, column", () => {
    const sorted = sortDiagnostics(sampleDiagnostics);

    // Errors come first
    expect(sorted[0]?.severity).toBe("error");
    expect(sorted[1]?.severity).toBe("error");
    expect(sorted[2]?.severity).toBe("error");

    // Warning is next
    expect(sorted[3]?.severity).toBe("warning");

    // Info is last
    expect(sorted[4]?.severity).toBe("info");

    // Null file error should come before deck.html errors
    expect(sorted[0]?.file).toBeNull();
    expect(sorted[0]?.code).toBe("limit-exceeded");

    // deck.html line 5 should come before line 12
    expect(sorted[1]?.file).toBe("deck.html");
    expect(sorted[1]?.line).toBe(5);
    expect(sorted[2]?.file).toBe("deck.html");
    expect(sorted[2]?.line).toBe(12);
  });
});
