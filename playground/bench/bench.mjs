// Performance benchmark for the playground compiler. Measures, in Node, against the real wasm
// package in src/wasm/pkg:
//   - download sizes (raw / gzip -9 / brotli -11) of the shipped .wasm and JS
//   - init latency (instantiate + first Compiler, fonts included)
//   - cold and warm compile latency per example, and for generated multi-slide decks
//   - wasm linear-memory growth across repeated compiles
//
//   node bench/bench.mjs [--json out.json] [--iterations 30]
//
// It prints the environment it ran in; numbers are only meaningful together with that block.
import { readFileSync, writeFileSync, readdirSync, statSync } from "node:fs";
import { gzipSync, brotliCompressSync, constants } from "node:zlib";
import { execFileSync } from "node:child_process";
import { cpus, platform, release, arch, totalmem } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const pkg = join(root, "src/wasm/pkg");
const args = process.argv.slice(2);
const opt = (name, dflt) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : dflt;
};
const ITER = Number(opt("--iterations", 30));
const jsonOut = opt("--json", null);

const tryExec = (cmd, a) => {
  try {
    return execFileSync(cmd, a, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
  } catch {
    return "unavailable";
  }
};

const env = {
  date: new Date().toISOString(),
  cpu: cpus()[0]?.model ?? "unknown",
  cores: cpus().length,
  memoryGiB: +(totalmem() / 2 ** 30).toFixed(1),
  os: `${platform()} ${release()} ${arch()}`,
  node: process.version,
  rustc: tryExec("rustc", ["--version"]),
  wasmOpt: tryExec("wasm-opt", ["--version"]),
  wasmBindgen: tryExec("wasm-bindgen", ["--version"]),
  commit: tryExec("git", ["rev-parse", "--short", "HEAD"]),
};

const kib = (n) => +(n / 1024).toFixed(1);
const stats = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  const q = (p) => s[Math.min(s.length - 1, Math.floor(p * s.length))];
  return { n: s.length, min: +s[0].toFixed(2), median: +q(0.5).toFixed(2), p95: +q(0.95).toFixed(2), max: +s[s.length - 1].toFixed(2) };
};

// --- sizes --------------------------------------------------------------------------------------
const wasmPath = join(pkg, "presentlib_wasm_bg.wasm");
const wasm = readFileSync(wasmPath);
const sizeOf = (buf) => ({
  raw: buf.length,
  gzip9: gzipSync(buf, { level: 9 }).length,
  brotli11: brotliCompressSync(buf, { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: buf.length } }).length,
});
const sizes = { wasm: sizeOf(wasm) };
const dist = join(root, "dist/assets");
try {
  const js = readdirSync(dist).filter((f) => f.endsWith(".js") && !f.endsWith(".map"));
  sizes.js = Object.fromEntries(js.map((f) => [f, sizeOf(readFileSync(join(dist, f)))]));
  const fontDir = join(root, "dist/fonts");
  const fonts = readdirSync(fontDir).filter((f) => f.endsWith(".woff2"));
  sizes.webFonts = { files: fonts.length, raw: fonts.reduce((n, f) => n + statSync(join(fontDir, f)).size, 0) };
} catch {
  /* dist not built: sizes of the wasm module only */
}

// --- compile benchmarks -------------------------------------------------------------------------
const glue = await import(pathToFileURL(join(pkg, "presentlib_wasm.js")).href);
const t0 = performance.now();
const exportsObj = glue.initSync({ module: wasm });
const tInit = performance.now();
const compiler = new glue.Compiler();
const tFirst = performance.now();
const initLatency = { instantiateMs: +(tInit - t0).toFixed(1), firstCompilerMs: +(tFirst - tInit).toFixed(1), totalMs: +(tFirst - t0).toFixed(1) };
const memBytes = () => exportsObj.memory.buffer.byteLength;

const examplesDir = join(root, "src/examples");
const loadExample = (id) => {
  const dir = join(examplesDir, id);
  const files = {};
  for (const f of readdirSync(dir)) if (/\.(html|css)$/.test(f)) files[f] = readFileSync(join(dir, f), "utf8");
  return files;
};
const ids = readdirSync(examplesDir).filter((f) => statSync(join(examplesDir, f)).isDirectory());

const timeCompile = (files) => {
  const req = JSON.stringify({ entry: "deck.html", files, showBoxes: false });
  const a = performance.now();
  const res = JSON.parse(compiler.compile(req));
  return { ms: performance.now() - a, res };
};
const timePptx = (files) => {
  const req = JSON.stringify({ entry: "deck.html", files, showBoxes: false });
  const a = performance.now();
  const bytes = compiler.compilePptx(req);
  return { ms: performance.now() - a, bytes: bytes.length };
};

const perExample = {};
for (const id of ids) {
  const files = loadExample(id);
  const cold = timeCompile(files); // first compile of this example in this process
  const warm = [];
  for (let i = 0; i < ITER; i++) warm.push(timeCompile(files).ms);
  const pp = [];
  let pptxBytes = 0;
  for (let i = 0; i < Math.max(5, ITER / 3); i++) {
    const r = timePptx(files);
    pp.push(r.ms);
    pptxBytes = r.bytes;
  }
  perExample[id] = { slides: cold.res.slideCount, ok: cold.res.ok, coldMs: +cold.ms.toFixed(2), warm: stats(warm), pptx: stats(pp), pptxBytes };
}

// Generated decks of N slides, each with a heading, paragraph and a 4-cell grid.
const synth = (n) => {
  const slide = (i) =>
    `<slide name="s${i}"><h1>Slide ${i}</h1><p>Body text for slide ${i} that wraps across more than one line to exercise the text shaper properly.</p>` +
    `<grid columns="1fr 1fr" gap="8pt"><box><p>One</p></box><box><p>Two</p></box><box><p>Three</p></box><box><p>Four</p></box></grid></slide>`;
  return { "deck.html": `<!doctype html><deck title="synthetic" size="16:9">${Array.from({ length: n }, (_, i) => slide(i + 1)).join("")}</deck>` };
};
const scaling = {};
for (const n of [1, 10, 25, 50, 100]) {
  const files = synth(n);
  const xs = [];
  let ok = true;
  for (let i = 0; i < Math.max(5, Math.floor(ITER / 3)); i++) {
    const r = timeCompile(files);
    xs.push(r.ms);
    ok = r.res.ok && r.res.slideCount === n;
  }
  scaling[n] = { ok, ...stats(xs), perSlideMs: +(stats(xs).median / n).toFixed(2) };
}

// --- memory growth ------------------------------------------------------------------------------
const welcome = loadExample("welcome");
timeCompile(welcome);
const memStart = memBytes();
const memSeries = [];
const REPEAT = 300;
for (let i = 1; i <= REPEAT; i++) {
  timeCompile(welcome);
  if (i % 50 === 0) memSeries.push({ compiles: i, wasmMemoryMiB: +(memBytes() / 2 ** 20).toFixed(2) });
}
const memory = { startMiB: +(memStart / 2 ** 20).toFixed(2), endMiB: +(memBytes() / 2 ** 20).toFixed(2), repeat: REPEAT, series: memSeries, heapUsedMiB: +(process.memoryUsage().heapUsed / 2 ** 20).toFixed(1), rssMiB: +(process.memoryUsage().rss / 2 ** 20).toFixed(1) };

const result = { env, sizes: Object.fromEntries(Object.entries(sizes).map(([k, v]) => [k, v])), init: initLatency, perExample, scaling, memory };

// --- report -------------------------------------------------------------------------------------
const out = [];
out.push("## Environment", "```", ...Object.entries(env).map(([k, v]) => `${k.padEnd(12)} ${v}`), "```");
out.push("", "## Download size", "| artifact | raw | gzip -9 | brotli -11 |", "| --- | ---: | ---: | ---: |");
out.push(`| presentlib_wasm_bg.wasm | ${kib(sizes.wasm.raw)} KiB | ${kib(sizes.wasm.gzip9)} KiB | ${kib(sizes.wasm.brotli11)} KiB |`);
for (const [f, s] of Object.entries(sizes.js ?? {})) out.push(`| ${f} | ${kib(s.raw)} KiB | ${kib(s.gzip9)} KiB | ${kib(s.brotli11)} KiB |`);
if (sizes.webFonts) out.push(`| ${sizes.webFonts.files} WOFF2 preview fonts (lazy, per face) | ${kib(sizes.webFonts.raw)} KiB | - | - |`);
out.push("", "## Initialisation (Node)", `instantiate ${initLatency.instantiateMs} ms, first Compiler ${initLatency.firstCompilerMs} ms, total ${initLatency.totalMs} ms`);
out.push("", `## Compile latency per example (ms, ${ITER} warm iterations)`, "| example | slides | cold | warm median | warm p95 | pptx median | pptx KiB |", "| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
for (const [id, r] of Object.entries(perExample)) out.push(`| ${id} | ${r.slides} | ${r.coldMs} | ${r.warm.median} | ${r.warm.p95} | ${r.pptx.median} | ${kib(r.pptxBytes)} |`);
out.push("", "## Multi-slide scaling (ms, median)", "| slides | median | p95 | per slide |", "| ---: | ---: | ---: | ---: |");
for (const [n, r] of Object.entries(scaling)) out.push(`| ${n} | ${r.median} | ${r.p95} | ${r.perSlideMs} |`);
out.push("", `## Memory over ${REPEAT} compiles`, `wasm linear memory ${memory.startMiB} MiB -> ${memory.endMiB} MiB; series ${memSeries.map((s) => `${s.compiles}:${s.wasmMemoryMiB}`).join(" ")}`);
console.log(out.join("\n"));
if (jsonOut) writeFileSync(jsonOut, JSON.stringify(result, null, 2));
