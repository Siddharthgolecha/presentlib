import { describe, expect, it } from "vitest";
import {
  MAX_SVG_RENDERED_ELEMENTS,
  checkSvgReferenceBudget,
  type SvgReferenceTarget,
} from "../../src/ui/lib/svg-budget";

describe("SVG local reference budget", () => {
  it("accounts for nested acyclic references", () => {
    const references = ["leaf", "branch"];
    const targets = new Map<string, SvgReferenceTarget>([
      ["leaf", { elements: 2, referenceStart: 0, referenceEnd: 0 }],
      ["branch", { elements: 3, referenceStart: 0, referenceEnd: 1 }],
    ]);
    expect(checkSvgReferenceBudget(10, references, targets)).toBe("within-budget");
  });

  it("reports cycles in the local-reference graph", () => {
    const references = ["leaf", "branch"];
    const targets = new Map<string, SvgReferenceTarget>([
      ["branch", { elements: 2, referenceStart: 0, referenceEnd: 1 }],
      ["leaf", { elements: 1, referenceStart: 1, referenceEnd: 2 }],
    ]);
    expect(checkSvgReferenceBudget(4, references, targets)).toBe("cycle");
  });

  it("rejects estimated reference expansion above the element cap", () => {
    const targets = new Map<string, SvgReferenceTarget>([
      ["shape", { elements: 11, referenceStart: 0, referenceEnd: 0 }],
    ]);
    expect(checkSvgReferenceBudget(MAX_SVG_RENDERED_ELEMENTS - 10, ["shape"], targets)).toBe("over-budget");
  });

  it("rejects invalid counts and reference ranges", () => {
    expect(checkSvgReferenceBudget(-1, [], new Map())).toBe("over-budget");
    expect(checkSvgReferenceBudget(Number.POSITIVE_INFINITY, [], new Map())).toBe("over-budget");
    const targets = new Map<string, SvgReferenceTarget>([
      ["shape", { elements: 1, referenceStart: 0, referenceEnd: 2 }],
    ]);
    expect(checkSvgReferenceBudget(1, ["shape"], targets)).toBe("over-budget");
  });
});
