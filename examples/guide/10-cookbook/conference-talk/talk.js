// Conference talk: build-time figures and geometry for deck.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles. The JSON in data/ is
// written by tools/fetch_repo_data.py and tools/make_demo_video.py from this repository;
// every count, share, time and position on the slides is derived here.

const CR = loadJSON("data/crates.json");
const EX = loadJSON("data/examples.json");
const RL = loadJSON("data/releases.json");
const CI = loadJSON("data/ci.json");
const DML = loadJSON("data/drawingml.json");
const DEMO = loadJSON("data/demo.json");
const { memo } = presentlib.motion;

const sum = (xs) => xs.reduce((a, b) => a + b, 0);
function check(ok, what) {
  if (!ok) throw new Error("data/ does not reconcile: " + what);
}
const fmt = (n) => Math.round(n).toLocaleString("en-US");
const k = (n) => (n / 1000).toFixed(1) + "k";
// A share below the whole never rounds up to 100%: 6,321 of 6,324 is 99.9%, not 100.0%.
const pct = (a, b, d = 1) => {
  const s = (a / b * 100).toFixed(d);
  return (a < b && Number(s) >= 100 ? (Math.floor(a / b * 100 * 10 ** d) / 10 ** d).toFixed(d) : s) + "%";
};
const r1 = (v) => Math.round(v * 10) / 10;
const short = (name) => name.replace("presentlib-", "");
const median = (xs) => { const s = xs.slice().sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
const MONTH = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const day = (iso) => +iso.slice(8, 10) + " " + MONTH[+iso.slice(5, 7) - 1];
const date = (iso) => day(iso) + " " + iso.slice(0, 4);
const plural = (n, one, many) => fmt(n) + " " + (n === 1 ? one : many);

// ---------------------------------------------------------------------------------------------
// Colour follows the entity. These are the deck's theme tokens (styles.css :root). Mermaid
// classes and slide elements name the tokens; inline SVG cannot, so the edges of the crate-layer
// drawing repeat their hex values.
// ---------------------------------------------------------------------------------------------
const HEX = { slate: "#64748B", coral: "#C8553D" };

// ---------------------------------------------------------------------------------------------
// Crates. The stages and layers are the architecture as docs/rust-architecture.md states it;
// cargo metadata must agree with it or the build stops.
// ---------------------------------------------------------------------------------------------
const CRATES = CR.crates;
const crate = (name) => {
  const c = CRATES.find((x) => x.name === name);
  check(c, name + " is a workspace crate");
  return c;
};
const tests = (c) => c.unitTests + c.integrationTests;
const LINES = sum(CRATES.map((c) => c.srcLines));
const TESTS = sum(CRATES.map(tests));
const TEST_FILES = sum(CRATES.map((c) => c.testFiles));
// The counts are of the files on disk; say so when they differ from the commit.
const TREE = CR.changedFiles ? `the working tree of commit ${CR.commit}` : `commit ${CR.commit}`;

const STAGES = [
  { name: "Parse", crates: ["presentlib-parse"], does: "Tokenizes HTML, resolves includes, lowers elements to the IR" },
  { name: "Expand", crates: ["presentlib-script"], does: "Runs deck scripts in QuickJS and expands p-for, p-if and components" },
  { name: "Style", crates: ["presentlib-style"], does: "Cascades CSS and resolves var() and theme tokens" },
  { name: "Layout", crates: ["presentlib-layout", "presentlib-fonts"], does: "Flexbox and Grid with taffy, text shaping with cosmic-text" },
  { name: "Engines", crates: ["presentlib-charts", "presentlib-smartart", "presentlib-math", "presentlib-diagram"], does: "Charts, SmartArt, LaTeX and Mermaid, each to OOXML and SVG" },
  { name: "PPTX writer", crates: ["presentlib-pptx", "presentlib-pptx-shapes", "presentlib-pptx-core", "presentlib-xml"], does: "DrawingML shapes, text, tables, media, motion and the zip package" },
  { name: "SVG writer", crates: ["presentlib-svg"], does: "Exact-layout previews, which the CLI turns into PNG and PDF" },
  { name: "Decompile", crates: ["presentlib-decompile"], does: "Reads a .pptx back into deck.html, styles.css and assets" },
  { name: "IR", crates: ["presentlib-ir"], does: "The typed deck model that every stage passes on" },
  { name: "Entry points", crates: ["presentlib-cli", "presentlib-sdk", "presentlib-py", "presentlib-wasm", "presentlib-node", "presentlib-script-worker"], does: "The CLI, the SDK and its Python, WebAssembly and Node hosts" },
].map((s) => Object.assign(s, {
  lines: sum(s.crates.map((n) => crate(n).srcLines)), tests: sum(s.crates.map((n) => tests(crate(n)))),
  list: s.crates.map(short).join(", "),
}));
check(sum(STAGES.map((s) => s.crates.length)) === CRATES.length &&
  CRATES.every((c) => STAGES.filter((s) => s.crates.includes(c.name)).length === 1), "every crate is in exactly one stage");
check(sum(STAGES.map((s) => s.lines)) === LINES, "stage lines add up to the workspace");

// The guide's table predates the SDK. presentlib-sdk depends on the PPTX facade and the entry
// points depend on it, so it sits beside the reverse path; node and script-worker are entry points.
const NEWER = ["presentlib-sdk", "presentlib-node", "presentlib-script-worker"];
const LAYERS = [
  { n: 7, name: "Entry points", crates: ["presentlib-cli", "presentlib-wasm", "presentlib-py", "presentlib-node", "presentlib-script-worker"], color: "mint" },
  { n: 6, name: "Reverse path, SDK", crates: ["presentlib-decompile", "presentlib-sdk"], color: "plum" },
  { n: 5, name: "PPTX facade", crates: ["presentlib-pptx"], color: "ink" },
  { n: 4, name: "Shape emitters", crates: ["presentlib-pptx-shapes"], color: "ink" },
  { n: 3, name: "Emitters", crates: ["presentlib-pptx-core", "presentlib-svg"], color: "ink" },
  { n: 2, name: "Input, layout, charts", crates: ["presentlib-parse", "presentlib-layout", "presentlib-charts"], color: "teal" },
  { n: 1, name: "Engines", crates: ["presentlib-style", "presentlib-script", "presentlib-smartart", "presentlib-diagram", "presentlib-math", "presentlib-fonts"], color: "amber" },
  { n: 0, name: "Foundation", crates: ["presentlib-ir", "presentlib-xml"], color: "slate" },
];
const layerOf = (name) => LAYERS.find((l) => l.crates.includes(name)).n;
check(sum(LAYERS.map((l) => l.crates.length)) === CRATES.length, "every crate is in one layer");
// Every normal dependency, optional ones included, must point to a lower layer. Dev-dependencies
// are exempt, as the architecture guide says. The guide puts math and fonts among the engines,
// which depend on layer 0 only, but math now measures equations with the bundled fonts, so one
// edge runs sideways. That edge is listed here; any other sideways or upward edge stops the build.
const SIDEWAYS = ["presentlib-math -> presentlib-fonts"];
const EDGES = [];
CRATES.forEach((c) => c.deps.filter((d) => d.kind === "normal").forEach((d) => {
  const e = { from: c.name, to: d.name, optional: d.optional, id: c.name + " -> " + d.name };
  e.down = layerOf(d.name) < layerOf(c.name);
  check(e.down || SIDEWAYS.includes(e.id), e.id + " points down a layer");
  EDGES.push(e);
}));
check(SIDEWAYS.every((id) => EDGES.some((e) => e.id === id && !e.down)), "the known sideways edge is still there");
const DOWN = EDGES.filter((e) => e.down).length;
const DEV_EDGES = sum(CRATES.map((c) => c.deps.filter((d) => d.kind === "dev").length));
const dependents = (name) => EDGES.filter((e) => e.to === name).length;

// ---------------------------------------------------------------------------------------------
// Example decks: timings, the object census and the round trip
// ---------------------------------------------------------------------------------------------
const DECKS = EX.decks.filter((d) => !d.error).map((d) => {
  check(d.wallMs.length === EX.runs, d.label + " has " + EX.runs + " timed runs");
  d.wallMs.forEach((w, i) => check(d.reportedMs[i] === null || w >= d.reportedMs[i], d.label + " wall time covers the CLI's own timer"));
  const o = d.objects;
  const parts = { text: o.text, shapes: o.shapes + o.connectors, data: o.charts + o.tables + o.smartart, svg: o.svg, photo: o.raster + o.media };
  const total = sum(Object.values(parts));
  check(total === o.text + o.shapes + o.connectors + o.charts + o.tables + o.smartart + o.svg + o.raster + o.media, d.label + " census parts");
  return Object.assign(d, { slides: o.slides, parts, total, ms: median(d.wallMs), min: Math.min(...d.wallMs), max: Math.max(...d.wallMs),
    cli: median(d.reportedMs.filter((x) => x !== null)) });
});
check(DECKS.length >= 8, "at least eight example decks built");
check(EX.decks.every((d) => !d.error), "every example deck built: " + EX.decks.filter((d) => d.error).map((d) => d.label).join(", "));
const M = EX.machine;
const LOAD = EX.oneMinuteLoad;
const LOAD_NOTE = LOAD ? `Observed under load (one-minute average ${LOAD.min.toFixed(2)}–${LOAD.max.toFixed(2)}).` : "";
const MACHINE = `${M.cpu}, ${M.cores}\u00a0cores, ${M.memoryGB}\u00a0GB, macOS\u00a0${M.macos}`;

const PARTS = [
  { key: "text", name: "Text boxes", color: "ink" },
  { key: "shapes", name: "Shapes and connectors", color: "teal" },
  { key: "data", name: "Charts, tables and SmartArt", color: "mint" },
  { key: "svg", name: "SVG pictures", color: "amber" },
  { key: "photo", name: "Photos and media", color: "coral" },
].map((p) => Object.assign(p, { n: sum(DECKS.map((d) => d.parts[p.key])) }));
const OBJECTS = sum(PARTS.map((p) => p.n));
const NATIVE = PARTS[0].n + PARTS[1].n + PARTS[2].n;
const SLIDES = sum(DECKS.map((d) => d.slides));
const census = memo(() => {
  // Decks with the most objects at the top; a bar chart draws its first category at the bottom.
  const rows = DECKS.slice().sort((a, b) => a.total - b.total);
  let x = 640;
  const bar = PARTS.map((p) => {
    const w = 288 * p.n / OBJECTS, out = { p, x: r1(x), w: r1(Math.max(w - 1, 1)) };
    x += w;
    return out;
  });
  return {
    categories: rows.map((d) => d.label).join(", "),
    series: PARTS.map((p) => ({ p, values: rows.map((d) => d.parts[p.key]).join(", ") })),
    alt: "Share of each object type in twelve example decks: " + rows.slice().reverse().map((d) => `${d.label} ${pct(d.parts.text + d.parts.shapes + d.parts.data, d.total, 0)} native`).join(", ") + ".",
    bar, rows: PARTS.map((p, i) => ({ p, y: 196 + i * 40, share: pct(p.n, OBJECTS) })),
  };
});

// Round trip: verify --native decompiles each built deck, rebuilds it and compares signatures.
const RT = DECKS.map((d) => Object.assign({ label: d.label, slides: d.slides }, d.roundTrip));
check(RT.every((r) => !r.error && !r.rebuildError), "every deck decompiles and rebuilds");
const SIG = sum(RT.map((r) => r.signatures)), LOST = sum(RT.map((r) => r.lost));
const TRANS = sum(RT.map((r) => r.transitions)), TRANS_KEPT = sum(RT.map((r) => r.transitionsKept));
const ANIM = sum(RT.map((r) => r.animatedSlides)), ANIM_KEPT = sum(RT.map((r) => r.animatedSlidesKept));
check(LOST <= SIG && TRANS_KEPT <= TRANS && ANIM_KEPT <= ANIM, "kept counts are within their totals");
// What the lost signatures are, by kind. verify names each one ("roundRect corner-radius=12.91pt",
// "smartArt picture"); a kind with no name here stops the build, so the slide never hides a new loss.
const LOSS_KINDS = [
  { match: (k) => k.startsWith("roundRect corner-radius="), one: "rounded corner", many: "rounded corners", short: "corner radii" },
  { match: (k) => k === "smartArt picture", one: "SmartArt picture", many: "SmartArt pictures", short: "SmartArt pictures" },
  { match: (k) => k.startsWith("custGeom path"), one: "freeform path command", many: "freeform path commands", short: "freeform path commands" },
  { match: (k) => k.startsWith("animEffect ") || k.startsWith("cTn "), one: "animation effect setting", many: "animation effect settings", short: "animation effect settings" },
];
const andList = (xs) => xs.length < 3 ? xs.join(" and ") : xs.slice(0, -1).join(", ") + " and " + xs[xs.length - 1];
const LOSSES = LOSS_KINDS.map((kind) => {
  const hits = RT.flatMap((r) => Object.entries(r.lostByKind).filter(([k]) => kind.match(k)).map(([k, n]) => ({ deck: r.label, k, n })));
  const n = sum(hits.map((h) => h.n)), decks = [...new Set(hits.map((h) => h.deck))];
  // Several lost corners can share a radius, so a corner note counts corners and lists the distinct radii.
  const radii = [...new Set(hits.filter((h) => h.k.includes("corner-radius=")).map((h) => h.k.split("=")[1]))];
  const where = "the " + andList(decks) + (decks.length === 1 ? " deck" : " decks");
  return { n, short: `${n} ${kind.short}`,
    text: `${n} ${n === 1 ? kind.one : kind.many}${radii.length ? `, with ${radii.length === 1 ? "a radius" : "radii"} of ${andList(radii)},` : ""} in ${where}` };
}).filter((l) => l.n);
check(sum(LOSSES.map((l) => l.n)) === LOST, "every lost signature is one of the kinds the slide names");
// "3 rounded corners, with radii of 12.91pt and 22.31pt, in the Content deck and 7 SmartArt pictures in …"
const LOSS_TEXT = LOSSES.length ? andList(LOSSES.map((l) => l.text)) : "nothing";
const LOSS_SHORT = andList(LOSSES.map((l) => l.short));
// The Next slide's chevron has room for a count, not the list: "443 signatures in 3 decks".
const LOSS_DECKS = RT.filter((r) => r.lost).length;
const LOSS_ITEM = `${fmt(LOST)} ${LOST === 1 ? "signature" : "signatures"} in ${LOSS_DECKS} ${LOSS_DECKS === 1 ? "deck" : "decks"}`;
// The decks whose animated slides change, named in the notes: "the Launch film and Escape Velocity film".
const ANIM_DECKS = andList(RT.filter((r) => r.animatedSlidesKept < r.animatedSlides).map((r) => "the " + r.label));
const roundTrip = memo(() => RT.slice().sort((a, b) => b.signatures - a.signatures).map((r) => ({
  label: r.label, slides: r.slides, sig: fmt(r.signatures), lost: r.lost ? fmt(r.lost) : "none",
  trans: r.transitions ? `${r.transitionsKept} of ${r.transitions}` : "none",
  anim: r.animatedSlides ? `${r.animatedSlidesKept} of ${r.animatedSlides}` : "none",
  animBar: r.animatedSlides ? Math.round(r.animatedSlidesKept / r.animatedSlides * 100) : 0,
})));

// Timings: median wall time of the timed builds. Labels must not contain commas: the chart's
// category list is comma-separated.
const timing = memo(() => {
  const rows = DECKS.slice().sort((a, b) => b.ms - a.ms);   // the slowest at the bottom of the chart
  check(rows.every((d) => !d.label.includes(",")), "deck labels have no commas");
  // At most eight gridlines: the step grows from 250 ms as the slowest deck gets slower.
  const slowestMs = Math.max(...rows.map((d) => d.ms));
  const step = [250, 500, 1000, 2000, 5000].find((st) => slowestMs / st <= 8) || 10000;
  const top = Math.ceil(slowestMs / step) * step;
  return { step,
    categories: rows.map((d) => `${d.label} (${d.slides})`).join(", "),
    values: rows.map((d) => d.ms.toFixed(0)).join(", "),
    top, alt: "Median build time per deck in milliseconds: " + rows.slice().reverse().map((d) => `${d.label} ${d.ms.toFixed(0)}`).join(", ") + ".",
  };
});
const slowest = DECKS.reduce((a, b) => (b.ms > a.ms ? b : a));
const mostSlides = DECKS.reduce((a, b) => (b.slides > a.slides ? b : a));
const UNDER = (ms) => DECKS.filter((d) => d.ms < ms).length;
const perSlide = memo(() => DECKS.slice().sort((a, b) => a.ms / a.slides - b.ms / b.slides).map((d) => ({
  label: d.label, v: (d.ms / d.slides).toFixed(d.ms / d.slides < 10 ? 1 : 0), w: r1(Math.max(1.5, 120 * (d.ms / d.slides) / Math.max(...DECKS.map((x) => x.ms / x.slides)))),
})));
const startup = median(DECKS.map((d) => d.ms - d.cli));
// The widest spread of the timed runs around each deck's median, as a share of the median.
const spread = DECKS.map((d) => ({ d, s: Math.max(d.max - d.ms, d.ms - d.min) / d.ms })).reduce((a, b) => (b.s > a.s ? b : a));

// ---------------------------------------------------------------------------------------------
// The code walk: one <box> from snippet/card.html to the slide XML the CLI wrote for it
// ---------------------------------------------------------------------------------------------
const EMU_PER_PT = 12700;
const V = DML.values;
const L = (tag) => DML.layout.find((b) => b.tag === tag).rect;
const attr = (re) => { const m = DML.html.match(re); check(m, "snippet/card.html has " + re); return m[1]; };
const SNIP = {
  x: +attr(/x="(\d+)pt"/), y: +attr(/y="(\d+)pt"/), w: +attr(/width: (\d+)pt/), h: +attr(/height: (\d+)pt/),
  pad: +attr(/padding: (\d+)pt/), radius: +attr(/border-radius: (\d+)pt/), surface: attr(/--surface: #(\w+)/), text: attr(/--text: #(\w+)/),
};
check(L("box").x === SNIP.x && L("box").y === SNIP.y && L("box").width === SNIP.w && L("box").height === SNIP.h, "layout places the card where the HTML says");
check(V.box.off[0] === SNIP.x * EMU_PER_PT && V.box.off[1] === SNIP.y * EMU_PER_PT, "card offset in EMU");
check(V.box.ext[0] === SNIP.w * EMU_PER_PT && V.box.ext[1] === SNIP.h * EMU_PER_PT, "card size in EMU");
check(V.h2.off[0] === (SNIP.x + SNIP.pad) * EMU_PER_PT && V.h2.off[1] === (SNIP.y + SNIP.pad) * EMU_PER_PT, "heading inset by the padding");
check(V.h2.ext[1] === L("h2").height * EMU_PER_PT, "heading height in EMU");
check(V.box.adj === Math.round(SNIP.radius / Math.min(SNIP.w, SNIP.h) * 100000), "corner radius as a preset adjustment");
check(V.box.fill === SNIP.surface.toUpperCase(), "surface token resolved to its colour");
check(V.h2.sz === DML.layout.find((b) => b.tag === "h2").fontSize * 100, "font size in hundredths of a point");
const ELEMENTS = (DML.html.match(/<[a-z][\w-]*/g) || []).length;
const SCRIPTED = /<script|<component|p-for|p-if|\{\{/.test(DML.html);
const emu = (pt) => fmt(pt * EMU_PER_PT);

const STEPS = ["Parse", "Style", "Layout", "Write"];
const WALK = [
  { name: "Walk 1 Parse", step: 0, html: "8-10", xml: "1-12",
    title: "Parse: each element becomes one IR node, and each node one PowerPoint shape",
    crate: "presentlib-parse",
    facts: [
      `The tokenizer reads ${DML.html.split("\n").length} lines and ${ELEMENTS} elements. The deck has ${SCRIPTED ? "a script or template, so the QuickJS step runs" : "no script, component, p-for or p-if, so the QuickJS step is skipped"}.`,
      `<box>, <h2> and <p> become three IR nodes, and the writer emits ${DML.shapes} <p:sp> shapes: the card and two text boxes. The shape keeps the tag as its name.`,
      "x and y make the card absolute. The writer records that in a presentlib extension that PowerPoint ignores and decompile reads back.",
    ],
    notes: `Start at the top of the file. Nothing here runs JavaScript: the deck has no script, so presentlib skips the QuickJS step entirely. Three elements inside the slide become three IR nodes and three shapes. Point at name="box" and at the pl:absolute extension: that is how decompile knows this box was positioned by hand.` },
  { name: "Walk 2 Style", step: 1, html: "3-5", xml: "18-22,28",
    title: `Style: the cascade turns "surface" into F7F9F8 and the radius into a preset adjustment`,
    crate: "presentlib-style",
    facts: [
      `.card sets background: surface, and :root defines --surface as #${SNIP.surface}, so the fill is <a:srgbClr val="${V.box.fill}"/>.`,
      `border-radius ${SNIP.radius}pt on a card with a shorter side of ${Math.min(SNIP.w, SNIP.h)}pt is ${pct(SNIP.radius, Math.min(SNIP.w, SNIP.h), 0)}. DrawingML counts 100,000 as 100%, so adj is ${fmt(V.box.adj)}.`,
      `The text colour comes from --text the same way: the run's fill is ${SNIP.text.toUpperCase()}. No border is set, so the outline is <a:noFill/>.`,
    ],
    notes: `This is the cascade. The class rule names a theme token, the root rule redefines the token, and the writer only ever sees the resolved colour. The radius is the interesting one: PowerPoint stores rounded corners as a fraction of the shorter side, so 12 points on a 120-point card is ten per cent, written as ten thousand.` },
  { name: "Walk 3 Layout", step: 2, html: "4,8", xml: "14-17",
    title: "Layout: every box is fixed in points, then written in EMU at 12,700 per point",
    crate: "presentlib-layout",
    facts: [
      `x ${SNIP.x}pt and y ${SNIP.y}pt become <a:off x="${V.box.off[0]}" y="${V.box.off[1]}"/>: ${SNIP.x} × 12,700 = ${emu(SNIP.x)}.`,
      `${SNIP.w} × ${SNIP.h}pt becomes ${emu(SNIP.w)} × ${emu(SNIP.h)} EMU in <a:ext>.`,
      `The ${SNIP.pad}pt padding puts the heading at (${L("h2").x}, ${L("h2").y})pt, ${L("h2").width} × ${L("h2").height}pt after text shaping, so the paragraph starts at ${L("p").y}pt.`,
    ],
    notes: `Layout is taffy for the boxes and cosmic-text for the lines. Everything is resolved to points before any XML is written, and the writer converts with one constant: 12,700 English Metric Units per point. The heading's height comes from shaping the text, which is why previews and PowerPoint wrap the same way.` },
  { name: "Walk 4 Write", step: 3, html: "9", xml: "26-33",
    title: `Write: the heading stays a text run, ${V.h2.sz / 100}pt bold as sz="${V.h2.sz}" b="1"`,
    crate: "presentlib-pptx-shapes",
    facts: [
      `<h2> is ${V.h2.sz / 100}pt bold in the theme. DrawingML sizes text in hundredths of a point, so sz="${V.h2.sz}", and b="1" is bold.`,
      `The words stay in <a:t>${V.h2.text}</a:t>: editable, searchable and spell-checked in PowerPoint, in the theme font ${V.h2.typeface}.`,
      `The whole slide part is ${fmt(DML.xmlBytes)} bytes of XML for ${DML.shapes} shapes.`,
    ],
    notes: `Last step. The run carries its size, weight, colour and font, and the text itself is a plain text node. That is the whole point of compiling instead of rendering: the result is what a person would have built by hand in PowerPoint.` },
];
check(WALK.every((s) => s.facts.length === 3), "three facts per walk step");

// ---------------------------------------------------------------------------------------------
// Demo video
// ---------------------------------------------------------------------------------------------
check(DEMO.video.streams.length === 1 && DEMO.video.streams[0] === "video", "the demo video has no audio track");
check(DEMO.video.bytes < 1024 * 1024, "the demo video is under 1 MB");
const DEMO_MS = DEMO.steps.map((s) => s.ms);
// The bars show what changes from step to step, the number of objects; the time stays flat.
const demoSteps = memo(() => DEMO.steps.map((s, i) => ({ n: s.n, change: s.change, ms: s.ms.toFixed(0), objects: s.objects, y: 104 + i * 48,
  w: r1(Math.max(4, 160 * s.objects / Math.max(...DEMO.steps.map((x) => x.objects)))) })));

// ---------------------------------------------------------------------------------------------
// Tests and CI
// ---------------------------------------------------------------------------------------------
check(TESTS === sum(STAGES.map((s) => s.tests)), "tests add up by stage");
const testChart = memo(() => {
  const rows = CRATES.slice().sort((a, b) => tests(a) - tests(b) || b.name.localeCompare(a.name));
  return {
    categories: rows.map((c) => short(c.name)).join(", "),
    unit: rows.map((c) => c.unitTests).join(", "), integration: rows.map((c) => c.integrationTests).join(", "),
    top: Math.ceil(Math.max(...rows.map(tests)) / 10) * 10,
    alt: "Tests per crate: " + rows.slice().reverse().map((c) => `${short(c.name)} ${tests(c)}`).join(", ") + ".",
  };
});
const UNIT = sum(CRATES.map((c) => c.unitTests)), INTEGRATION = sum(CRATES.map((c) => c.integrationTests));
const mostTested = CRATES.reduce((a, b) => (tests(b) > tests(a) ? b : a));
const untested = CRATES.filter((c) => tests(c) === 0).map((c) => short(c.name));

const RUN = CI.latestMain;
// The workspace job runs the build, the tests and the example checks; other jobs run beside it.
const JOB = "Rust workspace and CLI";
const JOB_STEPS = CI.steps.filter((s) => s.job === JOB);
check(JOB_STEPS.length > 0, "the latest run on main has the " + JOB + " job");
const OTHER_JOBS = [...new Set(CI.steps.map((s) => s.job))].filter((j) => j !== JOB)
  .map((j) => ({ name: j, s: sum(CI.steps.filter((s) => s.job === j).map((s) => s.seconds || 0)) }));
const OTHER_JOBS_NOTE = OTHER_JOBS.length ? andList(OTHER_JOBS.map((j) => `${j.name} (${j.s} s)`)) + (OTHER_JOBS.length === 1 ? " runs" : " run") + " beside it." : "";
const STEP_GROUPS = [
  { name: "cargo test", re: /cargo test/, color: "teal" },
  { name: "clippy", re: /cargo clippy/, color: "ink" },
  { name: "CLI smoke build", re: /cargo run .*build/, color: "mint" },
  { name: "Wasm check", re: /wasm32/, color: "plum" },
  { name: "Setup and cache", re: /Set up job|Complete job|Install native|^Run (actions|dtolnay|Swatinem)|^Post /, color: "slate" },
  { name: "Other checks", re: /./, color: "amber" },
];
const ciSteps = memo(() => {
  const groups = STEP_GROUPS.map((g) => Object.assign({ s: 0 }, g));
  JOB_STEPS.forEach((s) => { groups.find((g) => g.re.test(s.name)).s += s.seconds || 0; });
  const total = sum(groups.map((g) => g.s));
  check(total <= RUN.seconds, "CI steps fit inside the run");
  let x = 520;
  return { total, gap: RUN.seconds - total, groups: groups.filter((g) => g.s > 0).map((g) => {
    const w = 408 * g.s / RUN.seconds, out = Object.assign({ x: r1(x), w: r1(Math.max(w - 1, 1)) }, g);
    x += w;
    return out;
  }) };
});
const TEST_SECONDS = ciSteps().groups.find((g) => g.name === "cargo test").s;
// One column of squares per day with runs, three across, in 408 pt: the pitch shrinks as days are added.
const ciHistory = memo(() => {
  const days = [...new Set(CI.runs.map((r) => r.date))];
  const slot = Math.min(39, 408 / days.length), pitch = Math.min(9, Math.floor((slot - 3) / 3));
  check(pitch >= 5, "the CI strip has room for every day");
  let x = 520;
  const cols = days.map((d, i) => {
    const runs = CI.runs.filter((r) => r.date === d);
    const out = { d, label: slot >= 36 || i % 2 === 0 ? day(d) : "", x: r1(x), size: pitch - 2, cells: runs.map((r, j) => ({ x: r1(x + (j % 3) * pitch), y: 448 - Math.floor(j / 3) * pitch,
      color: r.conclusion === "success" ? "teal" : r.conclusion === "failure" ? "coral" : "slate" })) };
    x += slot;
    return out;
  });
  return cols;
});
const CI_FAIL = CI.runs.filter((r) => r.conclusion === "failure").length;
const CI_PASS = CI.runs.filter((r) => r.conclusion === "success").length;
const mainRuns = CI.runs.filter((r) => r.branch === "main");
const lastMainFailure = mainRuns.filter((r) => r.conclusion === "failure").pop();
const greenSince = mainRuns.filter((r) => r.created > (lastMainFailure ? lastMainFailure.created : ""));
check(greenSince.length > 0 && greenSince.every((r) => r.conclusion === "success"), "main has been green since its last failure");
const LATE_FAIL_BRANCHES = [...new Set(CI.runs.filter((r) => r.created > greenSince[0].created && r.conclusion === "failure").map((r) => r.branch))].join(" and ") || "no branch";
const worstDay = memo(() => {
  const days = [...new Set(CI.runs.map((r) => r.date))].map((d) => ({ d, f: CI.runs.filter((r) => r.date === d && r.conclusion === "failure").length }));
  return days.reduce((a, b) => (b.f > a.f ? b : a));
});

// ---------------------------------------------------------------------------------------------
// Releases
// ---------------------------------------------------------------------------------------------
const KINDS = [
  { key: "SDK preview", name: "SDK preview", color: "plum" },
  { key: "Added", name: "Added", color: "teal" },
  { key: "Changed", name: "Changed", color: "mint" },
  { key: "Fixed", name: "Fixed", color: "ink" },
  { key: "Security", name: "Security", color: "amber" },
  { key: "Breaking Changes", name: "Breaking", color: "coral" },
];
const entries = (r) => sum(Object.values(r.entries));
const ALL = RL.releases.slice().reverse();   // oldest first
// The next release is the Unreleased section when it has entries. A release is dated in the
// changelog before its tag is pushed, so when Unreleased is empty, a newest release without a tag
// is the next one; its commits are the ones since the last tag.
const UNRELEASED = ALL.find((r) => r.version === "Unreleased");
const NEWEST = ALL.filter((r) => r.date).pop();
const NEXT = UNRELEASED && entries(UNRELEASED) ? UNRELEASED
  : !NEWEST.tag ? Object.assign(NEWEST, { commits: UNRELEASED ? UNRELEASED.commits : null }) : null;
check(NEXT, "the changelog has a release in preparation");
const REL = ALL.filter((r) => r !== UNRELEASED || r === NEXT);
const SHIPPED = REL.filter((r) => r.date && r !== NEXT);
const NEXT_NAME = NEXT === UNRELEASED ? "the unreleased changelog" : "v" + NEXT.version;
REL.forEach((r) => Object.keys(r.entries).forEach((key) => check(KINDS.some((kd) => kd.key === key), "changelog section " + key)));
const daysBetween = (a, b) => Math.round((Date.parse(b) - Date.parse(a)) / 864e5);
const SPAN = daysBetween(SHIPPED[0].date, SHIPPED[SHIPPED.length - 1].date) + 1;
check(SHIPPED.every((r, i) => i === 0 || r.date >= SHIPPED[i - 1].date), "releases are in date order");
const releaseChart = memo(() => ({
  categories: REL.map((r) => (r === NEXT ? "next" : r.version)).join(", "),
  series: KINDS.map((kd) => ({ kd, values: REL.map((r) => r.entries[kd.key] || 0).join(", ") })),
  top: Math.ceil(Math.max(...REL.map(entries)) / 10) * 10,
  alt: "Changelog entries per release: " + REL.map((r) => `${r.version} ${entries(r)}`).join(", ") + ".",
}));
// Two releases on one day need a second label row, so the bars move up to make room.
const TWO_RELEASE_ROWS = SHIPPED.some((r, i) => i > 0 && r.date === SHIPPED[i - 1].date);
const COMMIT_BASE = TWO_RELEASE_ROWS ? 462 : 472;
const commitDays = memo(() => {
  const days = Object.keys(RL.commitsByDay).sort(), first = days[0];
  const last = SHIPPED[SHIPPED.length - 1].date > days[days.length - 1] ? SHIPPED[SHIPPED.length - 1].date : days[days.length - 1];
  const n = daysBetween(first, last) + 1, slot = 588 / n, top = Math.max(...Object.values(RL.commitsByDay));
  check(sum(Object.values(RL.commitsByDay)) === RL.totalCommits, "commits by day add up");
  const out = [];
  for (let i = 0; i < n; i++) {
    const d = new Date(Date.parse(first) + i * 864e5).toISOString().slice(0, 10), c = RL.commitsByDay[d] || 0;
    const rels = SHIPPED.filter((r) => r.date === d).map((r) => r.version);
    // Narrow slots show the month only on the first day and on the first of a month.
    const label = slot >= 36 || i === 0 || d.endsWith("-01") ? day(d) : String(+d.slice(8, 10));
    out.push({ d, label, c, x: r1(44 + i * slot), w: r1(slot - 6), h: r1(Math.max(c / top * (TWO_RELEASE_ROWS ? 46 : 54), c ? 1.5 : 0)), rels });
  }
  return out;
});
// One line per release under its day, so two releases on one day stack instead of wrapping.
const releaseLabels = memo(() => commitDays().flatMap((c) => c.rels.map((v, j) => ({ x: c.x, w: c.w, y: (TWO_RELEASE_ROWS ? 479 : 490) + j * 11, v }))));
const busiest = SHIPPED.filter((r) => r.commits).reduce((a, b) => (b.commits > a.commits ? b : a));
const FIXES_NEXT = NEXT.entries.Fixed || 0;
// New features: the Added section and the SDK preview. The Releases title says "mostly new features".
const ADDED_NEXT = (NEXT.entries.Added || 0) + (NEXT.entries["SDK preview"] || 0);
check(ADDED_NEXT * 2 > entries(NEXT), "most of the next release's changelog entries are new features");
// What the last release and the next one brought, for the Next slide, in a few words each.
const HEADLINES = {
  "0.11.0": "3D models, captions and modern CSS",
  "0.12.0": "An SDK preview and " + (NEXT.entries.Added || 0) + " additions",
};
const LAST = SHIPPED[SHIPPED.length - 1];
check(HEADLINES[LAST.version] && HEADLINES[NEXT.version], "the Next slide has words for v" + LAST.version + " and " + NEXT_NAME);
const BREAKING = sum(SHIPPED.map((r) => r.entries["Breaking Changes"] || 0));
const LAST_BREAKING = SHIPPED.filter((r) => r.entries["Breaking Changes"]).pop();
const AFTER_BREAKING = SHIPPED[SHIPPED.indexOf(LAST_BREAKING) + 1];
check(AFTER_BREAKING && !(NEXT.entries["Breaking Changes"]), "a release without breaking changes follows the last one");

// ---------------------------------------------------------------------------------------------
// Cover: lines of Rust by stage, as bars
// ---------------------------------------------------------------------------------------------
const coverBars = memo(() => {
  const top = Math.max(...STAGES.map((s) => s.lines));
  return STAGES.map((s, i) => ({ s, y: 108 + i * 37, w: r1(Math.max(2, 150 * s.lines / top)), v: k(s.lines) }));
});
const SECTIONS = [
  ["Why native", "2"], ["The pipeline", "3–4"], ["One box, end to end", "5–9"], ["Keeping it honest", "10–12"], ["History and next", "13–14"],
];

// ---------------------------------------------------------------------------------------------
// Crate layers: one row per layer, each crate as wide as its source, edges drawn behind
// ---------------------------------------------------------------------------------------------
const layerRows = memo(() => {
  const X0 = 150, W = 560, GAP = 6, MIN = 46;
  // A box is never narrower than its name on one line, nor than MIN.
  const least = (n) => Math.max(MIN, short(n).length * 5.6 + 10);
  // One scale for every row: the widest row, with minimum widths, fits in W.
  const widthAt = (s) => Math.max(...LAYERS.map((l) => sum(l.crates.map((n) => Math.max(least(n), crate(n).srcLines * s))) + GAP * (l.crates.length - 1)));
  let s = W / 26000;
  while (widthAt(s) > W) s *= 0.98;
  const boxes = {};
  const rows = LAYERS.map((l, i) => {
    let x = X0;
    const y = 88 + i * 52;
    const items = l.crates.map((n) => {
      const c = crate(n), w = r1(Math.max(least(n), c.srcLines * s));
      const b = { c, name: short(n), x: r1(x), y, w, h: 34, v: k(c.srcLines), color: l.color, ink: l.color === "mint" || l.color === "amber" ? "text" : "white" };
      boxes[n] = b;
      x += w + GAP;
      return b;
    });
    return { l, y, items };
  });
  const lines = EDGES.map((e) => {
    const a = boxes[e.from], b = boxes[e.to];
    if (!e.down) {   // a sideways edge: an arc under the row, from one box to its neighbour
      const x1 = r1(a.x + a.w * 0.7), x2 = r1(b.x + b.w * 0.3), y = a.y + a.h;
      return `<path d="M${x1} ${y}C${x1} ${y + 14} ${x2} ${y + 14} ${x2} ${y}" fill="none" stroke="${HEX.coral}" stroke-width="1.6"/>`;
    }
    const x1 = r1(a.x + a.w / 2), y1 = a.y + a.h, x2 = r1(b.x + b.w / 2), y2 = b.y;
    return `<path d="M${x1} ${y1}C${x1} ${y1 + 22} ${x2} ${y2 - 22} ${x2} ${y2}" fill="none" stroke="${HEX.slate}" stroke-opacity="0.35" stroke-width="0.8"${e.optional ? ' stroke-dasharray="3 2"' : ""}/>`;
  }).join("");
  return { rows, svg: lines, all: Object.values(boxes) };
});
const biggest = CRATES.reduce((a, b) => (b.srcLines > a.srcLines ? b : a));
const WRITER = STAGES.find((st) => st.name === "PPTX writer");
const IR_DEPENDENTS = dependents("presentlib-ir");
const NOT_IR = CRATES.filter((c) => c.name !== "presentlib-ir" && !EDGES.some((e) => e.from === c.name && e.to === "presentlib-ir")).map((c) => short(c.name));
const NOT_IR_NOTE = `Only ${NOT_IR.join(" and ")} ${NOT_IR.length === 1 ? "does" : "do"} not.`;
check(NEWER.every((n) => crate(n)), "the crates newer than the guide's table are in the workspace");
const OPTIONAL = EDGES.filter((e) => e.optional);

// ---------------------------------------------------------------------------------------------
// Pipeline diagram (Mermaid, laid out by presentlib-diagram) and its stage table
// ---------------------------------------------------------------------------------------------
const PIPELINE = [
  "flowchart LR",
  "  src[deck.html] --> tok[Parse]",
  "  tok --> exp[Expand]",
  "  exp --> ir[IR]",
  "  ir --> sty[Style]",
  "  sty --> lay[Layout]",
  "  lay --> pptx[PPTX writer]",
  "  lay --> svg[SVG writer]",
  "  pptx --> out[(deck.pptx)]",
  "  svg --> png[PNG and PDF]",
  "  out -.-> dec[Decompile]",
  "  classDef write fill:ink,color:white,stroke:ink",
  "  classDef back fill:canvas,color:ink,stroke:plum",
  "  class pptx,svg write",
  "  class dec back",
].join("\n");
const stageTable = memo(() => STAGES.map((s) => ({ name: s.name, list: s.list, lines: fmt(s.lines), tests: fmt(s.tests), does: s.does,
  share: Math.round(s.lines / LINES * 100) })));
