"use strict";
// Set PRESENTLIB_PACKAGE to the installed package directory for clean consumers.
const test = require("node:test");
const assert = require("node:assert/strict");
const {compileRequest} = require(process.env.PRESENTLIB_PACKAGE || "./index.cjs");
const {DeckBase, chart, extendedChart, image} = require(process.env.PRESENTLIB_PACKAGE || "./author.cjs");

function compile(node, options = {}) {
  const deck = new DeckBase("Data");
  deck.addSlide("first").add(node);
  const result = JSON.parse(compileRequest(JSON.stringify(deck.toRequest(options))));
  assert.equal(result.ok, true, JSON.stringify(result.diagnostics));
  const pptx = Buffer.from(result.pptxBase64, "base64");
  assert.equal(pptx.readUInt32LE(), 0x04034b50);
  return pptx.toString("latin1");
}

test("Rust emits editable chart parts for typed chart decorations", () => {
  const zip = compile(chart({
    categories:["Paris, France","O'Brien","東京"],
    series:[{name:"Sales",values:[2,3,5],trendlines:[{kind:"linear",displayEq:true}]}],
  }, {
    axes:[{pos:"left",title:"Sales",gridlines:true}],
    refLines:[{value:4,label:"Goal",labelSize:10}],
    legend:"top",dataLabels:{position:"above"},
  }));
  assert.match(zip, /ppt\/charts\/chart\d+\.xml/);
  assert.match(zip, /ppt\/embeddings\/[^/]+\.xlsx/);
});

for (const kind of ["waterfall","funnel"]) {
  test("Rust emits " + kind + " ChartEx", () => {
    const zip = compile(extendedChart(kind,[{label:"Start",value:30},{label:"Next",value:10}]));
    assert.match(zip, /ppt\/charts\/chartEx\d+\.xml/i);
  });
}

test("Rust embeds virtual image data", () => {
  const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=", "base64");
  const zip = compile(image("logo.png", {width:40,height:40,alt:"Logo"}), {assets:{"logo.png":png}});
  assert.match(zip, /ppt\/media\/[^/]+\.png/);
});
