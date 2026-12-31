// Browser entry point. The SDK client reuses the existing compiler and script workers.
import { PresentlibClient } from "../../playground/src/sdk/client";
import type { DocumentSpec } from "../../crates/presentlib-node/spec";

export async function author(document: DocumentSpec) {
  const compiler = new PresentlibClient();
  try {
    const result = await compiler.compileRequest({
      version: 1,
      input: { type: "document", document },
      outputs: ["pptx", "svg", "layout"],
    });
    if (!result.ok) throw new Error(JSON.stringify(result.diagnostics));
    return result;
  } finally {
    compiler.dispose();
  }
}
