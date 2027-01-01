import { createRequire } from "node:module";
import { strict as assert } from "node:assert";
import { Deck, chart, h1, capabilities } from "@presentlib/native";

import * as esm from "@presentlib/native";

const cjs = createRequire(import.meta.url)("@presentlib/native");
assert.deepEqual(Object.keys(esm).filter(key => key !== "default").sort(), Object.keys(cjs).sort());
for (const name of Object.keys(cjs)) assert.equal(esm[name], cjs[name], name);
assert.equal(capabilities().engine, cjsVersion());

function cjsVersion() {
  return createRequire(import.meta.url)("@presentlib/native/package.json").version;
}

const deck = new Deck("Installed consumer");
deck.addSlide("review").add(h1("Regional sales", {id: "heading"}), chart({
  categories: ["London, UK", "東京"],
  series: [{name: "Revenue", values: [10, 12]}]
}, {height: 210, kind: "column"}));
const result = await deck.compile({outputs: ["layout", "pptx", "svg"]});
assert(result.boxOf("heading"));
assert(result.svgs[0].includes("<svg"));
assert.equal(Buffer.from(result.pptxBytes()).toString("ascii", 0, 2), "PK");
