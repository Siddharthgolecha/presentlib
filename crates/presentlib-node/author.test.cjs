"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {
  DeckBase, chart, chartFromRecords, table, text, row, Animation, Transition,
} = require("./author.cjs");

test("detached components, stable IDs, stale slide and atomic insertion", () => {
  const deck = new DeckBase("Sales");
  const slide = deck.addSlide("a");
  const component = row({}, text("reused"));
  slide.add(component, component);
  component.children[0].text = "changed";
  const before = deck.snapshot();
  assert.equal(before.slides[0].children[0].children[0].text, "reused");
  assert.throws(() => slide.add(text("ok"), text("bad", {id:"a"})));
  assert.deepEqual(deck.snapshot(), before);
  slide.insert(0, text("one", {id:"first"})).update("first", {text:"two"}).move("first", 1);
  assert.equal(slide.snapshot().children[1].text, "two");
  slide.remove("first");
  assert.deepEqual(deck.snapshot(), before);
  const restored = DeckBase.fromJSON(JSON.stringify(deck));
  assert.deepEqual(restored.snapshot(), before);
  deck.removeSlide("a").addSlide("a");
  assert.throws(() => slide.add(text("stale")));
});

test("rich v1 request owns sliced bytes and converts units and motion", () => {
  const deck = new DeckBase("Sales");
  deck.addSlide("s", {transition:Transition.fade({duration:400, advanceAfter:1000})})
    .add(text("Résumé <em>", {size:20, animation:Animation.flyIn({duration:200})}));
  const asset = Uint8Array.of(1,2,3,4).subarray(1,3);
  const request = deck.toRequest({assets:{"local/a.png":asset}});
  const slide = request.input.document.slides[0];
  assert.equal(slide.advance_after, "1000ms");
  assert.equal(slide.children[0].attrs["font-size"], "20pt");
  assert.equal(slide.children[0].attrs["animate-duration"], "200ms");
  assert.equal(request.assets["local/a.png"], "AgM=");
  assert.throws(() => deck.toRequest({assets:{"../a":asset}}));
  const job = deck.toBinaryRequest({assets:{"a":asset}});
  asset.fill(0);
  assert.deepEqual([...job.assets.a], [2,3]);
});

test("ordered series, CSV punctuation, iterables and typed arrays", () => {
  const labels = ["Paris, France", "O'Brien", "東京"];
  const records = labels.map((city, index) => ({city, B:index, A:index+1}));
  const data = chartFromRecords(records.values(), "city", ["B", "A"]);
  data.series[0].values = new Float64Array([0,1,2]);
  const node = chart(data);
  assert.deepEqual(node.chart_data.categories, labels);
  assert.deepEqual(node.chart_data.series.map(s => s.name), ["B", "A"]);
  assert.deepEqual(node.chart_data.series[0].values, [0,1,2]);
  for (const value of [NaN, Infinity, 2**53, 1n, null, undefined, new Date(), "1", new Map()]) {
    assert.throws(() => chart({categories:["X"],series:[{name:"a", values:[value]}]}));
  }
  assert.throws(() => chart({categories:["X"],series:[{name:"a", values:[]}]}));
  assert.throws(() => chart({categories:[],series:[]}));
  assert.throws(() => table([[1,,3]]));
  function* forever() { while (true) yield 1; }
  assert.throws(() => chart({categories:["x"], series:[{name:"a", values:forever()}]}));
});

test("rejects getters, prototypes, unsafe numbers and cycles before mutation", () => {
  let called = false;
  const malicious = {get id() { called = true; return "getter"; }};
  assert.throws(() => text("unsafe", malicious));
  assert.equal(called, false);
  const cycle = {};
  cycle.self = cycle;
  for (const item of [cycle, Object.create({id:"x"}), {size:NaN}, JSON.parse('{"__proto__":{}}')])
    assert.throws(() => text("bad", item));
});

test("icons name their engine resource and size the frame", () => {
  const {icon} = require("./author.cjs");
  const node = icon("check", {size: 48, height: 36});
  assert.deepEqual(node.attrs, {name: "check", width: "48pt", height: "36pt"});
  assert.throws(() => icon("  "), TypeError);
});
