import { Presentation, compile, type DocumentSpec, type SdkRequest } from "@presentlib/native";

const deck = new Presentation("Quarterly review");
const overview = deck.addSlide("overview");
overview.addTitle("title", "Quarterly review");
const metrics = overview.row("metrics", { gap: "18pt" });
metrics.addText("revenue", "Revenue up by 12%", { flex: "1" });
metrics.addText("margin", "Operating margin up by two points", { flex: "1" });

export async function quarterly(document: DocumentSpec = deck.document) {
  const request: SdkRequest = {
    version: 1,
    input: { type: "document", document },
    outputs: ["pptx", "layout", "svg"],
  };
  const report = await compile(request);
  if (!report.ok) throw new Error(JSON.stringify(report.diagnostics));
  if (!report.pptxBase64) throw new Error("No presentation in export");
  return Uint8Array.from(atob(report.pptxBase64), (char) => char.charCodeAt(0));
}
