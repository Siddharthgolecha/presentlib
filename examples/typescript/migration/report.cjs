/** Run from the directory containing installed tarballs and pinned test dependencies. */
const { writeFile } = require("node:fs/promises");
const { performance } = require("node:perf_hooks");
const { resolve } = require("node:path");
const { createRequire } = require("node:module");
const load = createRequire(resolve("package.json"));
const [engine, scenario, count, trials = "6"] = process.argv.slice(2);
const start = performance.now();
const sdk = load(engine === "pptxgenjs" ? engine : "@presentlib/native");
const sdkImported = performance.now() - start;
const legacy = engine === "baseline" ? require(resolve(process.env.BASELINE_DIR, "index.cjs")) : sdk;
const imported = engine === "baseline" ? performance.now() - start - sdkImported : sdkImported;
const brand = "173E43";
const csvRows = process.env.REPORT_ROWS ? JSON.parse(process.env.REPORT_ROWS) : null;
const pageSize = 5;
const logo = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

function report(i) {
  const title = scenario === "responsive" ? "Quarterly sales and regional targets across all territories" : "Regional sales";
  const categories = Array.from({length: i % 2 ? 6 : 3}, (_, j) => ["Paris, France", "東京", "O'Brien", "Seoul", "Miami", "London"][j]);
  const series = ["Plan", "Actual"].map((name, k) => ({ name, values: categories.map((_, j) => 10 + j + k) }));
  const rows = [["City", ...series.map(s => s.name)], ...categories.map((city, j) => [city, ...series.map(s => String(s.values[j]))])];
  if (scenario === "pagination") {
    const all = csvRows || Array.from({length:12}, (_, j) => ["Region " + (j+1), String(j+10), String(j+11)]);
    return {title, rows:[rows[0], ...all.slice(i*pageSize, (i+1)*pageSize)]};
  }
  if (scenario === "overflow") return {title:"Regional sales ".repeat(30), rows};
  return {title, categories, series, rows};
}

function present() {
  const {
    Deck, h1, chart, table, text, image, shape, math, column, smartArt, Animation, Transition
  } = sdk;
  const deck = new Deck("Sales", {stylesheet: "slide { padding: 24pt; gap: 12pt; } h1 { color: #173e43; }"});
  for (let i = 0; i < Number(count); i++) {
    const {title, categories, series, rows} = report(i);
    const slide = deck.addSlide("page-" + i, {
      notes: "Review assumptions",
      ...(scenario === "technical" && {transition: Transition.fade({duration: 400})})
    });
    slide.add(h1(title, {size: 26}));
    if (scenario === "basic") {
      slide.add(sdk.richText({}, sdk.run("Plan ", {bold:true}), sdk.run("versus actual", {italic:true})));
      slide.add(shape("rect", {width: 120, height: 30, fill: "#173e43"}), image("logo.png", {width: 36, height: 36}));
    } else if (scenario === "pagination" || scenario === "overflow") {
      slide.add(table(rows));
    } else if (scenario === "data" || scenario === "responsive") {
      slide.add(column({gap: 8}, chart({categories, series}, {kind: "column", height: 200}), table(rows)));
    } else if (scenario === "technical") {
      slide.add(
        math("E=mc^2", {animation: Animation.fade({duration: 500, trigger: "on-click"})}),
        smartArt({layout: "chevron", height: 100, alt: "Review stages"}, "Review", "Approve")
      );
    } else {
      slide.add(text("Quarterly review"));
    }
  }
  return deck;
}

function competitor() {
  const deck = new sdk();
  deck.layout = "LAYOUT_WIDE";
  if (scenario === "corporate") deck.defineSlideMaster({
    title: "Report", objects: [{text: {text: "Regional sales", options: {x: .33, y: .33, w: 12, color: brand, fontSize: 26}}}]
  });
  for (let i = 0; i < Number(count); i++) {
    const {title, categories, series, rows} = report(i);
    const slide = deck.addSlide(scenario === "corporate" ? {masterName: "Report"} : {});
    slide.addNotes("Review assumptions");
    if (scenario !== "corporate") slide.addText(title, {x: .33, y: .33, w: 12, h: .6, color: brand, fontSize: 26});
    if (scenario === "basic") {
      slide.addText([{text:"Plan ", options:{bold:true}}, {text:"versus actual", options:{italic:true}}],
        {x:.33,y:2.2,w:8,h:.5});
      slide.addShape(deck.ShapeType.rect, {x: .33, y: 1, w: 120/72, h: 30/72, fill: {color: brand}});
      slide.addImage({data: "data:image/png;base64," + logo, x: .33, y: 1.6, w: .5, h: .5});
    } else if (scenario === "pagination" || scenario === "overflow") {
      slide.addTable(rows, {x:.33,y:1,w:12,fontSize:12,autoPage:false});
    } else if (scenario === "data" || scenario === "responsive") {
      slide.addChart(deck.ChartType.bar, series.map(s => ({name: s.name, labels: categories, values: s.values})),
        {barDir: "col", x: .33, y: 1, w: 12, h: 200/72});
      slide.addTable(rows, {x: .33, y: 4, w: 12, fontSize: 12});
    } else {
      if (scenario === "technical") {
        ["Review", "Approve"].forEach((label, j) => {
          const frame = {x: .33 + j * 2.6, y: 1.9, w: 2.5, h: 1.2};
          slide.addShape(deck.ShapeType.chevron, {...frame, fill: {color: brand}});
          slide.addText(label, {...frame, color: "FFFFFF", align: "center"});
        });
      }
      slide.addText(scenario === "technical" ? "E = mc²" : "Quarterly review", {x: .33, y: 1, w: 12, h: .5});
    }
  }
  return deck;
}

async function trial(iteration) {
  const begin = performance.now();
  const deck = engine === "pptxgenjs" ? competitor() : present();
  const authored = performance.now();
  const assets = scenario === "basic" ? {"logo.png": Buffer.from(logo, "base64")} : {};
  let bytes;
  if (engine === "pptxgenjs") bytes = await deck.write({outputType: "nodebuffer"});
  else if (engine === "wire" || engine === "baseline") {
    const response = await legacy.compile(deck.toRequest({outputs: ["pptx"], assets}));
    if (!response.ok) throw Error(JSON.stringify(response.diagnostics));
    bytes = Buffer.from(response.pptxBase64, "base64");
  } else {
    const result = await deck.compile({outputs: ["pptx"], assets});
    if (scenario === "overflow") console.error(JSON.stringify(result.diagnostics));
    bytes = result.pptx;
  }
  const compiled = performance.now();
  await writeFile([engine, scenario, count].join("-") + ".pptx", bytes);
  console.log(JSON.stringify({engine, scenario, count: +count, iteration, imported, author: authored-begin,
    compile: compiled-authored, total: performance.now()-begin, bytes: bytes.length, peakKiB: process.resourceUsage().maxRSS}));
}
(async () => {
  for (let i = 0; i < Number(trials); i++) await trial(i);
})().catch(error => {console.error(error); process.exitCode = 1;});
