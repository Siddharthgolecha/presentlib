// Copy into a directory where the local platform tarball is installed.
const { Presentation, capabilities } = require("@presentlib/native");
const { writeFile } = require("node:fs/promises");

async function main() {
  const deck = new Presentation("Quarterly review");
  const slide = deck.addSlide("overview");
  slide.addTitle("title", "Quarterly review");
  const metrics = slide.row("metrics", {gap:"18pt"});
  metrics.addText("revenue", "Revenue grew by 12%", {flex:"1"});
  metrics.addText("margin", "Operating margin rose two points", {flex:"1"});
  const report = await deck.compile({outputs:["pptx","layout","svg"]});
  if (!report.ok) throw new Error(JSON.stringify(report.diagnostics));
  await writeFile("quarterly-node.pptx", Buffer.from(report.pptxBase64, "base64"));
  console.log(capabilities().engine, report.slideCount, report.layout.slides[0].nodes.length);
}
main().catch(err => {console.error(err);process.exitCode=1;});
