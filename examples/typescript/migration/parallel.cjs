/** Run inside a staged release consumer. */
const { createRequire } = require("node:module");
const { resolve } = require("node:path");
const { performance, monitorEventLoopDelay } = require("node:perf_hooks");
const { setTimeout: delay } = require("node:timers/promises");
const { Deck, chart, h1, Compiler } = createRequire(resolve("package.json"))("@presentlib/native");

function build(batch) {
  const deck = new Deck("Revenue");
  for (let i = 0; i < 10; i++) {
    const slide = deck.addSlide("sales-" + i);
    const parts = [h1("Revenue"), chart({
      categories:["Paris, France","Tokyo","Seoul"],
      series:[{name:"Forecast",values:[100,104,110]}, {name:"Revenue",values:[102,106,109]}]
    }, {height:200,kind:"column"})];
    if (batch) slide.add(...parts);
    else for (const part of parts) slide.add(part);
  }
  return deck;
}

async function sample(concurrency) {
  const compiler = new Compiler({concurrency, maxQueued: 8});
  const histogram = monitorEventLoopDelay({resolution: 2});
  const deck = build(true);
  await compiler.compile(deck, {outputs:["pptx"]});
  for (const batch of [false,true]) {
    const start = performance.now();
    for (let i=0; i<20; i++) build(batch);
    console.log(JSON.stringify({concurrency,batch,buildMs:(performance.now()-start)/20}));
  }
  histogram.enable();
  await delay(10);
  const start = performance.now();
  const jobs = Array.from({length:8}, () => compiler.compile(deck, {outputs:["pptx"]}));
  const results = await Promise.allSettled(jobs);
  const end = performance.now();
  histogram.disable();
  compiler.close();
  const errors = results.filter(result=>result.status === "rejected").map(result=>result.reason.code);
  console.log(JSON.stringify({concurrency,errors,elapsed:end-start,perSecond:(8-errors.length)*1000/(end-start),
    p99Ms:histogram.percentile(99)/1e6, peakKiB:process.resourceUsage().maxRSS}));
  if (errors.length) process.exitCode = 1;
}
(async () => {
  for (const concurrency of [1,2,4]) await sample(concurrency);
})();
