// See author.ts for the standalone TypeScript program. This file is a compile-time API probe.
import { Presentation, capabilities, compile, type SdkRequest } from "@presentlib/native";

const deck = new Presentation("Editable review");
const slide = deck.addSlide("summary");
const row = slide.row("metrics", { gap: "16pt" });
row.column("first").addText("heading", "Change the wording to reflow this text.");
row.column("next").addTitle("heading2", "Independent");
const input: SdkRequest = { version: 1, input: { type: "document", document: deck.document } };
export const render = async () => {
  if (!capabilities().capabilities.includes("pptx")) throw new Error("Expected PPTX output");
  const report = await compile(input);
  if (!report.ok) return report.diagnostics;
  return report.pptxBase64;
};

// These errors must stay visible to users of the staged package.
// @ts-expect-error The compiler never accepts a version-two request as V1.
const badVersion: SdkRequest = { version: 2, input: input.input };
// @ts-expect-error No external renderer in the async output union.
const badRenderer: SdkRequest = { version: 1, input: input.input, outputs: ["video"] };
void [badVersion, badRenderer];
