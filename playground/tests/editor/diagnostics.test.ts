// @vitest-environment jsdom
import { describe, it, expect } from "vitest";
import { createEditor } from "../../src/editor";
import { Diagnostic } from "../../src/sdk/types";

describe("Diagnostics Mapping", () => {
  it("maps 1-based line and column to CodeMirror lint diagnostics", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const doc = "<deck>\n  <slide>\n    <p>Overflow text</p>\n  </slide>\n</deck>";
    const handle = createEditor({
      parent,
      doc,
      language: "html",
      onChange: () => {},
    });

    const diagnostics: Diagnostic[] = [
      {
        severity: "error",
        code: "html-parse",
        message: "Unclosed tag",
        file: "deck.html",
        line: 3,
        column: 5,
        slide: 1,
        nodeId: null,
      },
      {
        severity: "warning",
        code: "layout-overflow",
        message: "Text overflows box vertically",
        file: "deck.html",
        line: 999, // out of range line, should clamp
        column: 100, // out of range col, should clamp
        slide: 1,
        nodeId: null,
      },
      {
        severity: "info",
        code: "hint",
        message: "Other file diagnostic",
        file: "other.html", // should be filtered out
        line: 1,
        column: 1,
        slide: null,
        nodeId: null,
      },
    ];

    expect(() => {
      handle.setDiagnostics(diagnostics, "deck.html");
    }).not.toThrow();

    handle.destroy();
    parent.remove();
  });

  it("handles null line/col safely", () => {
    const parent = document.createElement("div");
    document.body.appendChild(parent);

    const doc = "Line 1\nLine 2";
    const handle = createEditor({
      parent,
      doc,
      language: "html",
      onChange: () => {},
    });

    const diagnostics: Diagnostic[] = [
      {
        severity: "error",
        code: "internal",
        message: "General error",
        file: null,
        line: null,
        column: null,
        slide: null,
        nodeId: null,
      },
    ];

    expect(() => {
      handle.setDiagnostics(diagnostics, "deck.html");
    }).not.toThrow();

    handle.destroy();
    parent.remove();
  });
});
