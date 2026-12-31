import { expect, test } from "@playwright/test";
import type { PresentlibClient } from "../src/sdk/client";
import { openApp, inspectPptx } from "./helpers";

test("authored requests survive rejected input and share the existing compiler worker", async ({
  page,
}) => {
  await openApp(page);
  const report = await page.evaluate(async () => {
    const { client } = (window as unknown as { __presentlib: { client: PresentlibClient } }).__presentlib;
    const doc = {
      version: 1 as const,
      title: "Direct",
      slides: [{ id: "first", children: [{ kind: "h1" as const, id: "headline", text: "Worker output" }] }],
    };
    const invalid = await client.compileRequest({
      version: 1,
      input: { type: "document", document: doc },
      require: ["external-diagrams"],
    });
    const result = await client.compileRequest({
      version: 1,
      input: { type: "document", document: doc },
      outputs: ["lint", "layout", "svg", "pptx"],
    });
    const file = await client.exportPptx({ document: doc });
    return { invalid, result, bytes: Array.from(file.bytes) };
  });
  expect(report.invalid.ok).toBe(false);
  expect(report.invalid.diagnostics[0]?.code).toBe("unsupported-capability");
  expect(report.invalid.pptxBase64).toBeUndefined();
  expect(report.result.ok, JSON.stringify(report.result.diagnostics)).toBe(true);
  expect(report.result.layout?.slides[0]?.nodes.map((node) => node.id)).toContain("headline");
  expect(report.result.svgs?.[0]).toMatch(/Worker[\s\S]*output/);
  expect(inspectPptx(Uint8Array.from(report.bytes)).texts.join(" ")).toContain("Worker output");
});
