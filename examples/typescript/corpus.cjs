/** Extend the SDK corpus in a disposable input directory with real authored requests. */
const { readFileSync, writeFileSync } = require("node:fs");
const { join } = require("node:path");
const { DeckBase, text, chart, table, h1, math, Transition, Animation, extendedChart, smartArt, svg, icon } = require("../../crates/presentlib-node/author.cjs");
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

fixture("ts-combo", chart({
  categories: ["North", "East", "South"],
  series: [
    {name: "Plan", values: [10,12,15], kind: "column",
      errorBars: {kind: "fixed", value: 2}, trendlines: [{kind: "linear"}]},
    {name: "Rate", values: [1,2,3], kind: "line", axis: "secondary"}
  ]
}, {kind: "combo", height: 240}));
fixture("ts-waterfall", extendedChart("waterfall", [
  {label: "Opening", value: 3, total: true},
  {label: "Change", value: 1},
  {label: "Closing", value: 4, total: true}
], {height: 220}));
fixture("ts-smartart", smartArt(
  {layout: "chevron", height: 100, alt: "Review workflow"}, "Review", "Approve"
));
fixture("ts-svg", svg(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4" fill="red"/></svg>',
  {width: 90, height: 90, alt: "Red status"}
));
fixture("ts-icon", icon("check", {size: 48}));
fixture("ts-motion", h1("Review results", {
  id: "focus", animation: Animation.fade({duration: 400, trigger: "on-click"})
}));

// Template files are always explicit assets. Exercise a real POTX, including a
// non-zero byteOffset, and leave the assets independent of the source buffer.
const branded = new DeckBase("Report", {template: "brand.potx"});
branded.addSlide("brand", {layout: "Light/Title and Content"}).add(
  h1("Auto title", {id: "brandtitle"}),
  text("Auto content", {id: "brandbody"})
);
const file = readFileSync(join(__dirname, "../../test-support/templates/fixture-rev1.potx"));
const bytes = Buffer.concat([Buffer.alloc(4), file, Buffer.alloc(4)]);
const request = branded.toRequest({
  outputs: ["pptx", "layout", "svg"],
  assets: {"brand.potx": bytes.subarray(4, 4 + file.length)}
});
writeFileSync(join(process.argv[2], "ts-template.json"), JSON.stringify(request));
