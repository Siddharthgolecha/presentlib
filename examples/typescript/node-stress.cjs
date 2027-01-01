const assert = require("node:assert/strict");
const { Compiler } = require(process.env.PRESENTLIB_PACKAGE || "../../crates/presentlib-node");
const { performance } = require("node:perf_hooks");

function project(label) {
  const slide = "<slide><h1>" + label + "</h1></slide>";
  return {version:1, outputs:["svg"], input:{type:"source", entry:"deck.html",
    files:{"deck.html":"<deck>" + slide.repeat(10) + "</deck>"}}};
}

async function stress(concurrency) {
  const pool = new Compiler({concurrency, maxQueued:4});
  const initial = process.memoryUsage().rss;
  let peak = initial;
  let ticks = 0;
  const start = performance.now();
  const timer = setInterval(() => {
    peak = Math.max(peak, process.memoryUsage().rss);
    ticks++;
  }, 5);
  try {
    const controllers = Array.from({length:concurrency + 4}, () => new AbortController());
    const jobs = controllers.map((controller, i) =>
      pool.compileRequest(project("tenant" + i), {signal:controller.signal}));
    controllers[0].abort();
    const full = pool.compileRequest(project("full"));
    controllers.at(-1).abort();
    const recovery = pool.compileRequest(project("recovered"));
    const results = await Promise.allSettled([...jobs, full, recovery]);
    assert.equal(results[0].reason.code, "aborted");
    assert.equal(results.at(-3).reason.code, "aborted");
    assert.equal(results.at(-2).reason.code, "busy");
    assert.ok(ticks > 0);
    for (const [index, result] of results.entries()) {
      if ([0, jobs.length - 1, jobs.length].includes(index)) continue;
      assert.equal(result.status, "fulfilled", result.reason?.message);
      const label = index === jobs.length + 1 ? "recovered" : "tenant" + index;
      assert.equal(result.value.svgs.length, 10);
      for (const svg of result.value.svgs) assert.ok(svg.includes(label));
    }
    console.log(JSON.stringify({node:process.version, platform:process.platform, arch:process.arch,
      concurrency, completed:concurrency+3, elapsedMs:Math.round(performance.now()-start),
      initialRSS:initial, sampledPeakRSS:peak, ticks}));
  } finally {
    clearInterval(timer);
    pool.close();
  }
}

async function main() {
  const compiler = new Compiler();
  const cycle = project("cycle");
  cycle.input.files.loop = cycle;
  await assert.rejects(compiler.compileRequest(cycle));
  await assert.rejects(compiler.compileRequest({...project("asset"), assets:{file:new Uint8Array(8388609)}}));
  await assert.rejects(compiler.compileRequest({...project("files"),
    assets:Object.fromEntries(Array.from({length:65}, (_,i)=>[String(i),new Uint8Array()]))}),
    {code:"limit-exceeded"});
  await assert.rejects(compiler.compileRequest({...project("source"), input:{
    type:"source", entry:"deck.html", files:{"deck.html":"a".repeat(1500000),other:"b".repeat(1500000)}
  }}), error => error.diagnostics.some(d => d.code === "limit-exceeded"));
  assert.equal((await compiler.compileRequest(project("ready"))).slideCount,10);
  compiler.close();
  for (const n of [1,2,4]) await stress(n);
}

main().catch(error => { console.error(error); process.exitCode = 1; });
