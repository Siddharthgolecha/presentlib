const test = require("node:test");
const assert = require("node:assert/strict");
const { mkdtemp, readFile, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { Writable } = require("node:stream");
const { Compiler, Deck, compileDeck, text } = require(process.env.PRESENTLIB_PACKAGE || "./index.cjs");

const source = () => ({
  version: 1,
  input: {
    type: "source",
    entry: "deck.html",
    files: { "deck.html": "<deck><slide><h1>Report</h1></slide></deck>" },
  },
});

test("native binary transport, editable layout, timer progress and atomic output", async () => {
  const deck = new Deck("Quarterly");
  deck.addSlide("summary").add(text("Q1", { id: "heading" }));
  let ticks = 0;
  const timer = setInterval(() => ticks++, 1);
  const work = deck.compile({ outputs: ["layout", "pptx", "svg"] });
  deck.addSlide("extra").add(text("Q2"));
  const result = await work.finally(() => clearInterval(timer));
  assert.ok(ticks > 0);
  assert.equal(result.slideCount, 1);
  assert.ok(result.boxOf("heading").width > 0);
  assert.match(result.svgs[0], /Q1/);
  assert.equal(result.pptx.subarray(0, 2).toString(), "PK");
  const chunks = [];
  await result.writePptx(new Writable({
    highWaterMark: 1,
    write(chunk, _, done) { chunks.push(chunk); setImmediate(done); },
  }));
  assert.deepEqual(Buffer.concat(chunks), result.pptx);
  const dir = await mkdtemp(join(tmpdir(), "presentlib-"));
  try {
    const file = join(dir, "test.pptx");
    await result.savePptx(file);
    const lint = await deck.compile({ outputs: ["lint"] });
    assert.equal(lint.slideCount, 2);
    await assert.rejects(lint.savePptx(file), { code: "missing-output" });
    assert.deepEqual(await readFile(file), result.pptx);
  } finally {
    await rm(dir, { recursive: true });
  }
});

test("admission, abandonment, queue cancellation, close and recovery", async () => {
  const pool = new Compiler({ concurrency: 1, maxQueued: 1 });
  const running = new AbortController();
  const queued = new AbortController();
  const first = pool.compileRequest(source(), { signal: running.signal });
  const second = pool.compileRequest(source(), { signal: queued.signal });
  running.abort();
  const full = pool.compileRequest(source());
  queued.abort();
  const next = pool.compileRequest(source());
  await Promise.all([
    assert.rejects(first, { code: "aborted" }),
    assert.rejects(second, { code: "aborted" }),
    assert.rejects(full, { code: "busy" }),
  ]);
  assert.equal((await next).slideCount, 1);
  await assert.rejects(pool.compileRequest({ ...source(), require: ["unknown"] }),
    { code: "unsupported-capability" });
  assert.ok((await pool.compileRequest(source())).pptx.length);
  pool.close();
  await assert.rejects(pool.compileRequest(source()), { code: "closed" });
});

test("sliced assets are snapshotted, isolated and checked by Rust", async () => {
  const request = source();
  request.input.files["deck.html"] = '<deck><slide><img src="test.svg" width="80" height="80"/></slide></deck>';
  const svg = Buffer.from('xx<svg xmlns="http://www.w3.org/2000/svg" width="5" height="5"><rect width="5" height="5"/></svg>yy');
  const result = compileDeck({ ...request, assets: { "test.svg": svg.subarray(2, -2) }, strict: true });
  svg.fill(0);
  assert.ok((await result).pptx.length);
  await assert.rejects(compileDeck({ ...request, strict: true }), error =>
    error.diagnostics.some(d => d.code === "missing-asset"));
  await assert.rejects(compileDeck({ ...request, assets: { "../test.svg": svg } }));
});
