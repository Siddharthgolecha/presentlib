/** Extend the SDK corpus in a disposable input directory with real authored requests. */
const { writeFileSync } = require("node:fs");
const { join } = require("node:path");
const { DeckBase, chart, table, h1, math, Transition } = require("../../crates/presentlib-node/author.cjs");
function fixture(id, ...nodes) {
  const deck = new DeckBase("Cross-host sales");
  deck.addSlide("review", {notes: "Review goals", transition: Transition.fade({duration: 400})}).add(
    h1("Overview", {id: "heading"}), ...nodes
  );
  const request = deck.toRequest({outputs: ["pptx","layout","svg"]});
  writeFileSync(join(process.argv[2], id + ".json"), JSON.stringify(request));
}
fixture("ts-chart", chart({
  categories: ["Paris, France", "東京", "O'Brien"],
  series: [{name:"Plan", values:new Float64Array([10,11,12])}, {name:"Actual", values:[11,12,13]}]
}, {kind:"column", height:220}));
fixture("ts-table", table([["City","Sales"],["Paris","112"],["Tokyo","106"]]));
fixture("ts-math", math("E=mc^2"));
