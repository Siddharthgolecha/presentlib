const { Presentation } = require("../../crates/presentlib-node");
const spec = require("./results.json");
const deck = new Presentation(spec.title);
for (const slide of spec.slides) deck.addSlide(slide);
require("node:fs").writeFileSync("results.pptx", deck.pptxBytes());
