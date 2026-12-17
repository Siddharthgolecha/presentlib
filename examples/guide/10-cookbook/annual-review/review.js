// Annual results review: build-time figures and geometry for deck.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles. data/statements.json holds the
// reported statement lines in $ millions; every share, margin, growth rate and position on the slides
// is derived here, so a new year's figures rebuild the whole review.

const ST = loadJSON("data/statements.json");
const MAP = loadJSON("data/segment-map.json");
const I = ST.income, CF = ST.cashFlow, BS = ST.balance, F = CF.fy2026;
const { memo, enter, leave, fx, seq, px } = presentlib.motion;

// ---------------------------------------------------------------------------------------------
// Reconcile first. The build stops with a message if the transcribed figures do not add up.
// Four-year series run FY2023..FY2026; two-year pairs run [FY2025, FY2026].
// ---------------------------------------------------------------------------------------------
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
function check(ok, what) {
  if (!ok) throw new Error("data/statements.json does not reconcile: " + what);
}
ST.years.forEach((y, i) => {
  check(sum(ST.categories.map((c) => c.sales[i])) === I.netSales[i], y + " categories sum to net sales");
  check(sum(ST.segments.map((s) => s.sales[i])) === I.netSales[i], y + " segments sum to net sales");
});
const ASSETS = ["cashAndEquivalents", "marketableSecuritiesCurrent", "accountsReceivable", "vendorReceivables", "inventories",
  "otherCurrentAssets", "marketableSecuritiesNonCurrent", "propertyPlantEquipment", "intangibleAssets", "otherNonCurrentAssets"];
const CLAIMS = ["accountsPayable", "otherCurrentLiabilities", "deferredRevenue", "commercialPaper", "termDebtCurrent",
  "termDebtNonCurrent", "otherNonCurrentLiabilities", "shareholdersEquity"];
[0, 1].forEach((j) => {
  const i = j + 2, y = ST.years[i];
  check(sum(ST.categories.map((c) => c.q4[j])) === I.q4NetSales[j], y + " Q4 categories sum to Q4 net sales");
  check(sum(ST.segments.map((s) => s.q4[j])) === I.q4NetSales[j], y + " Q4 segments sum to Q4 net sales");
  check(I.products[j] + I.services[j] === I.netSales[i], y + " products plus services");
  check(I.netSales[i] - I.costOfProducts[j] - I.costOfServices[j] === I.grossMargin[i], y + " gross margin");
  check(I.grossMargin[i] - I.researchAndDevelopment[i] - I.sellingGeneralAdministrative[j] === I.operatingIncome[i], y + " operating income");
  check(I.operatingIncome[i] + I.otherIncome[j] === I.pretaxIncome[j], y + " income before tax");
  check(I.pretaxIncome[j] - I.incomeTax[j] === I.netIncome[i], y + " net income");
  check(Math.abs(I.netIncome[i] / I.dilutedSharesThousands[j] * 1000 - I.dilutedEps[i]) < 0.006, y + " diluted EPS");
  check(sum(ASSETS.map((k) => BS[k][j])) === BS.totalAssets[j], y + " assets");
  check(sum(CLAIMS.map((k) => BS[k][j])) === BS.totalAssets[j], y + " liabilities and equity");
});
const SECURITIES_NET = F.securitiesPurchased - F.securitiesMatured - F.securitiesSold;
check(F.netIncome === I.netIncome[3], "cash flow starts from net income");
check(F.netIncome + F.depreciationAmortisation + F.shareBasedCompensation + F.otherNonCash + F.workingCapital === F.operating, "operating cash flow");
check(F.operating === CF.operating[3] && F.repurchases === CF.repurchases[3] && F.dividends === CF.dividends[3], "cash flow series");
check(F.operating - (F.repurchases + F.dividends + F.taxesOnVestedAwards + F.capitalExpenditure + F.termDebtRepaid +
  F.commercialPaperRepaid + SECURITIES_NET + F.otherInvesting + F.otherFinancing) === F.changeInCash, "change in cash");

// ---------------------------------------------------------------------------------------------
// Number formats. Figures are $ millions in, billions with one decimal out.
// ---------------------------------------------------------------------------------------------
const bn = (m, d = 1) => (m / 1000).toFixed(d);
const signed = (x, d = 1) => (x < 0 ? "−" : "+") + Math.abs(x).toFixed(d);
const pct = (a, b, d = 1) => signed((a / b - 1) * 100, d) + "%";            // "+15.1%", "−0.3%"
const grew = (a, b, d = 1) => Math.abs((a / b - 1) * 100).toFixed(d) + "%";  // "15.1%", for prose
const share = (a, b, d = 1) => (a / b * 100).toFixed(d) + "%";
const r1 = (v) => Math.round(v * 10) / 10;
const YRS = "FY23, FY24, FY25, FY26";
const T = I.netSales;
// The footer names the releases a slide draws on: FY2025 and FY2026 come from the fiscal Q4 2026
// release, FY2023 and FY2024 from the Q4 2024 one.
const footer = (releases) => `Source: Apple Inc. condensed consolidated statements, fiscal ${releases}. $B = billions of US dollars. ` +
  "Independent demo: not an official Apple presentation, and not affiliated with or connected to Apple Inc.";
const SRC = footer("Q4 2026 and Q4 2024");
const SRC_FY26 = footer("Q4 2026");
const DISCLAIMER = "An independent demo built with presentlib from Apple Inc.’s published financial statements. It is not an official " +
  "Apple presentation and is not affiliated with, endorsed by or connected to Apple Inc.";

// ---------------------------------------------------------------------------------------------
// Colour follows the entity. Five category hues in a fixed order (checked for colour-vision
// separation), one-hue shades for the segments, dark ink for what is kept, warm greys for spending.
// ---------------------------------------------------------------------------------------------
const INK = "#1a1d21", PALE = "#e4dfd8", SPENT = "#a39b91", KEPT = "#2f343b";
const COLOR = { "iPhone": "#b84a14", "Services": "#00908a", "Mac": "#e8a317", "Wearables & Home": "#7552b5", "iPad": "#d6608e" };
const SHADE = { "Japan": "#bfd0e0", "Americas": "#93afc9", "Europe": "#6990b2", "Rest of Asia Pacific": "#41709a", "Greater China": "#1f4a72" };
// Pictograms on a 32-unit grid: straight-on, one stroke weight, rounded exteriors.
const PICTO = {
  "iPhone": '<rect x="10" y="3.5" width="12" height="25" rx="2.6"/><path d="M14.5 6.8h3"/>',
  "Services": '<rect x="6.5" y="6.5" width="8" height="8" rx="2"/><rect x="17.5" y="6.5" width="8" height="8" rx="2"/><rect x="6.5" y="17.5" width="8" height="8" rx="2"/><rect x="17.5" y="17.5" width="8" height="8" rx="2"/>',
  "Mac": '<rect x="6" y="7" width="20" height="14" rx="1.6"/><path d="M3 24.5h26l-1.6 2.5H4.6z"/>',
  "Wearables & Home": '<rect x="9.5" y="9" width="13" height="14" rx="3.4"/><path d="M12.5 9l1-5h5l1 5M12.5 23l1 5h5l1-5M22.5 14.5h1.5v3h-1.5"/>',
  "iPad": '<rect x="7" y="3.5" width="18" height="25" rx="2.4"/><path d="M14.6 25.4h2.8"/>',
};

// Categories in descending FY2026 sales. Morph IDs follow the category, not its rank.
const CATS = ST.categories.slice().sort((a, b) => b.sales[3] - a.sales[3]).map((c) => ({
  name: c.name, sales: c.sales, q4: c.q4, v: c.sales[3], prev: c.sales[2], color: COLOR[c.name],
  morph: "cat-" + c.name.toLowerCase().replace(/[^a-z]+/g, "-"), ink: c.name === "Mac" ? INK : "#ffffff",
  picto: PICTO[c.name], values: c.sales.map((v) => bn(v)).join(", "),
}));
const SEGS = ST.segments.map((s) => ({ name: s.name, sales: s.sales, q4: s.q4, v: s.sales[3], prev: s.sales[2], shade: SHADE[s.name] }));
const seg = (name) => SEGS.find((s) => s.name === name);

// ---------------------------------------------------------------------------------------------
// Motion. Content enters after the incoming Morph as With Previous steps at absolute times (ms),
// so each slide plays as one timeline in PowerPoint and in the browser player.
// ---------------------------------------------------------------------------------------------
const show = (at, ms = 450) => enter(at, "fade", ms);
const wipe = (at, ms, direction = "left") => enter(at, "wipe", ms, { direction });
// A chart builds one year at a time. Each part of a build plays for the step's duration, so each
// of the four years gets a quarter of `ms`.
const build = (at, ms = 800) => enter(at, "wipe", Math.round(ms / ST.years.length), { direction: "bottom", build: "category" });
// A label is a bold lead, the rest of its first line and up to three more lines, shown at `at`.
function label(at, x, y, w, cls, b, t, ...lines) {
  return { x: r1(x), y: r1(y), w: r1(w), cls, b, t: t || "", lines, seq: show(at) };
}

// ---------------------------------------------------------------------------------------------
// Shared figures
// ---------------------------------------------------------------------------------------------
const GROSS_PCT = I.grossMargin.map((g, i) => g / T[i] * 100);
const RD_PCT = I.researchAndDevelopment.map((r, i) => r / T[i] * 100);
const RETURNED = CF.repurchases.map((b, i) => b + CF.dividends[i]);
const cashAndSecurities = (j) => BS.cashAndEquivalents[j] + BS.marketableSecuritiesCurrent[j] + BS.marketableSecuritiesNonCurrent[j];
const debt = (j) => BS.commercialPaper[j] + BS.termDebtCurrent[j] + BS.termDebtNonCurrent[j];
const netCash = (j) => cashAndSecurities(j) - debt(j);
const productMargin = (j) => I.products[j] - I.costOfProducts[j];
const serviceMargin = (j) => I.services[j] - I.costOfServices[j];

// The segment map is a grid of land cells: one path of row runs per segment, then cuts in the
// background colour at each column boundary, which turn the runs into separate cells.
const runsPath = (name) => MAP.runs[name].map(([r, c, n]) => `M${c} ${r}h${n}v.8h-${n}z`).join("");
function gridCut(cols, rows, w, color = "#ffffff") {
  let d = "";
  for (let c = 1; c < cols; c++) d += `M${c} 0v${rows}`;
  return `<path d="${d}" stroke="${color}" stroke-width="${w}" fill="none"/>`;
}

// ---------------------------------------------------------------------------------------------
// Opening. The five category blocks form a small treemap over a night map of the segments. Morph
// flies into the largest block until it fills the frame, then pulls back out into the cover bar.
// ---------------------------------------------------------------------------------------------
const NIGHT = "#0b0d10";
const COVERED = leave(150, "fade", 100);   // exit for objects hidden under the zoomed block
const nightMap = memo(() => `<path d="${SEGS.map((s) => runsPath(s.name)).join("")}" fill="#29313a"/>` + gridCut(MAP.cols, MAP.rows, 0.2, NIGHT));
const opening = memo(() => {
  const s = 96, x0 = 480 - s / 2, y0 = 270 - s / 2, gap = 2, [a, b, ...rest] = CATS;
  const wa = s * a.v / T[3], right = s - wa, restV = sum(rest.map((c) => c.v)), hb = s * b.v / (b.v + restV);
  const blocks = [{ c: a, x: x0, y: y0, w: wa - gap, h: s }, { c: b, x: x0 + wa, y: y0, w: right, h: hb - gap }];
  let x = x0 + wa;
  rest.forEach((c, i) => {
    const w = right * c.v / restV;
    blocks.push({ c, x, y: y0 + hb, w: i === rest.length - 1 ? w : w - gap, h: s - hb });
    x += w;
  });
  // One camera for every object: scale by z about the centre of the largest block, which ends
  // at the centre of the frame. z is just enough for that block to overfill the slide.
  const f = blocks[0], fx = f.x + f.w / 2, fy = f.y + f.h / 2, k = Math.max(1000 / f.w, 580 / f.h);
  const cam = (o, z) => ({ c: o.c, x: r1(480 + z * (o.x - fx)), y: r1(270 + z * (o.y - fy)), w: r1(z * o.w), h: r1(z * o.h) });
  const still = (o) => ({ c: o.c, x: r1(o.x), y: r1(o.y), w: r1(o.w), h: r1(o.h) });
  const map = { x: 0, y: (540 - 960 * MAP.rows / MAP.cols) / 2, w: 960, h: 960 * MAP.rows / MAP.cols };
  return {
    blocks: blocks.map(still), zoomed: blocks.map((o) => cam(o, k)), map: still(map), mapZoomed: cam(map, 1.15),
    square: { x: x0, y: y0, w: s, h: s },
  };
});

// Closing: the opening in reverse. The white page shrinks back into the square the treemap fills,
// then dissolves to show the five blocks on the night map, the deck's first frame, and the credit.
// The blocks appear under the page as the Morph ends: an object with an entrance stays hidden
// during the Morph, so PowerPoint cannot draw a new block over the shrinking page.
const CLOSING = {
  blocks: enter(0, "appear"),
  signOff: seq(show(300, 700), leave(2300, "fade", 300)),
  dissolve: leave(250, "fade", 700),
  credit: show(950, 600),
};

// ---------------------------------------------------------------------------------------------
// 1 Cover: four headline stats, four facts and a proportional bar of FY2026 sales by category.
// ---------------------------------------------------------------------------------------------
const coverStats = memo(() => [
  { v: "$" + bn(I.netIncome[3]) + "B", l: "Net income", d: pct(I.netIncome[3], I.netIncome[2]) },
  { v: "$" + I.dilutedEps[3].toFixed(2), l: "Diluted EPS", d: pct(I.dilutedEps[3], I.dilutedEps[2]) },
  { v: share(I.grossMargin[3], T[3]), l: "Gross margin", d: signed(GROSS_PCT[3] - GROSS_PCT[2]) + " pts" },
  { v: "$" + bn(CF.operating[3]) + "B", l: "Operating cash flow", d: pct(CF.operating[3], CF.operating[2]) },
].map((s, i) => Object.assign(s, { y: 52 + i * 74, a: "a" + (4 + i) })));
const coverFacts = memo(() => [
  { v: "$" + bn(I.q4NetSales[1]) + "B", l: "Q4 net sales, " + pct(I.q4NetSales[1], I.q4NetSales[0]) },
  { v: "$" + bn(I.researchAndDevelopment[3]) + "B", l: "R&D, " + pct(I.researchAndDevelopment[3], I.researchAndDevelopment[2]) },
  { v: "$" + bn(RETURNED[3]) + "B", l: "Returned to shareholders" },
  { v: "$" + bn(netCash(1)) + "B", l: "Net cash at year end" },
].map((f, i) => Object.assign(f, { x: 32 + i * 152, a: "a" + (4 + i) })));
const coverBar = memo(() => {
  let x = 32;
  return CATS.map((c, i) => {
    const w = (896 - 8) * c.v / T[3];
    // a segment too narrow for its name breaks the name after "&"
    const name = w < 80 && c.name.includes(" & ") ? [c.name.split(" & ")[0] + " &", c.name.split(" & ")[1]] : [c.name, ""];
    const out = { c, x: r1(x), w: r1(w), lw: r1(Math.max(w, 48)), name, a: "a" + (7 + Math.min(i, 2)) };
    x += w + 2;
    return out;
  });
});

// ---------------------------------------------------------------------------------------------
// Flow diagrams (slides 2 and 7), laid out and timed by presentlib.sankey: one bar per node, one
// picture per ribbon, and a pour from left to right. Every node first appears as a faint rail, each
// column's ribbons grow out of their sources, and a node fills, with its label, as its first
// ribbon arrives. Links stack on each node in the order they are listed.
// ---------------------------------------------------------------------------------------------
const NW = 10;   // node width
const KEPT_FLOW = { color: KEPT, opacity: 0.28 }, SPENT_FLOW = { color: PALE, opacity: 0.9 };
const link = (from, to, value, look) => Object.assign({ from, to, value }, look);

// 2 Income statement: categories -> products and services -> net sales -> gross margin and cost -> ...
const incomeFlow = memo(() => {
  const prod = I.products[1], svc = I.services[1], gm = I.grossMargin[3], cost = T[3] - gm;
  const opinc = I.operatingIncome[3], rd = I.researchAndDevelopment[3], sga = I.sellingGeneralAdministrative[1];
  const opex = rd + sga, cp = I.costOfProducts[1], cs = I.costOfServices[1], tax = I.incomeTax[1], ni = I.netIncome[3];
  const niOp = opinc - tax;   // other income is shown as a note, not a ribbon
  // first column: products first, then services, so the services ribbon runs along the bottom
  const order = CATS.filter((c) => c.name !== "Services").concat(CATS.filter((c) => c.name === "Services"));
  const flow = presentlib.sankey({
    columns: [150, 290, 430, 570, 710, 846], top: 100, scale: 0.70 / 1000, nodeWidth: NW,
    nodes: [
      ...order.map((c) => ({ id: c.name, color: c.color, gap: 5 })),
      { id: "p", color: KEPT }, { id: "s", color: KEPT, gap: 14 },
      { id: "sales", color: KEPT },
      { id: "gm", color: KEPT }, { id: "cost", color: SPENT, gap: 18 },
      // the cost lines sit level with cost of sales, and R&D and SG&A level with operating expenses
      { id: "op", color: KEPT }, { id: "opex", color: SPENT, gap: 10 }, { id: "cp", color: SPENT, align: "cost", gap: 8 }, { id: "cs", color: SPENT, gap: 6 },
      { id: "ni", color: KEPT, value: ni }, { id: "tax", color: SPENT, gap: 8 }, { id: "rd", color: SPENT, align: "opex", gap: 4 }, { id: "sga", color: SPENT, gap: 6 },
    ],
    links: [
      ...order.map((c) => link(c.name, c.name === "Services" ? "s" : "p", c.v, { opacity: 0.38 })),
      link("p", "sales", prod, SPENT_FLOW), link("s", "sales", svc, SPENT_FLOW),
      link("sales", "gm", gm, KEPT_FLOW), link("sales", "cost", cost, SPENT_FLOW),
      link("gm", "op", opinc, KEPT_FLOW), link("gm", "opex", opex, SPENT_FLOW), link("cost", "cp", cp, SPENT_FLOW), link("cost", "cs", cs, SPENT_FLOW),
      link("op", "ni", niOp, KEPT_FLOW), link("op", "tax", tax, SPENT_FLOW), link("opex", "rd", rd, SPENT_FLOW), link("opex", "sga", sga, SPENT_FLOW),
    ],
  });
  const { at, node: n } = flow;
  // a label sits 4pt right of its node, level with the node's top
  const right = (id, dy, w, b, t, ...lines) => label(at(id), n(id).x + NW + 4, n(id).y + dy, w, "nl", b, t, ...lines);
  // the category blocks keep their morph-ids, so the deck draws them itself
  const cats = CATS.map((c) => ({ c, x: n(c.name).x, y: n(c.name).y, h: n(c.name).h }));
  const labels = CATS.map((c) => label(at(c.name), 32, n(c.name).mid - 11, 110, "nl r", c.name, "", "$" + bn(c.v) + "B · " + pct(c.v, c.prev)))
    .concat([
      right("p", 2, 120, "Products", "", "$" + bn(prod) + "B"),
      right("s", 2, 120, "Services", "", "$" + bn(svc) + "B"),
      right("sales", 2, 120, "Net sales", "", "$" + bn(T[3]) + "B · " + pct(T[3], T[2])),
      right("gm", 2, 120, "Gross margin", "", "$" + bn(gm) + "B · " + share(gm, T[3])),
      right("cost", 2, 120, "Cost of sales", "", "$" + bn(cost) + "B"),
      right("op", 2, 124, "Operating income", "", "$" + bn(opinc) + "B · " + share(opinc, T[3])),
      right("opex", 2, 124, "Operating expenses", "", "$" + bn(opex) + "B"),
      right("cp", 2, 124, "Products cost", "", "$" + bn(cp) + "B · margin " + share(productMargin(1), prod)),
      right("cs", -2, 124, "Services cost", " $" + bn(cs) + "B", "margin " + share(serviceMargin(1), svc)),
      right("ni", 2, 100, "Net income", "", "$" + bn(ni) + "B", share(ni, T[3]) + " of sales", pct(ni, I.netIncome[2])),
      right("tax", -1, 100, "Tax", " $" + bn(tax) + "B"),
      right("rd", 1, 100, "R&D", " $" + bn(rd) + "B", share(rd, T[3]) + " of sales"),
      right("sga", 3, 100, "SG&A", " $" + bn(sga) + "B"),
    ]);
  const note = { x: n("sga").x + NW + 4, y: r1(n("sga").y + n("sga").h + 22), text: `Net income includes $${bn(I.otherIncome[1])}B of other income. Tax rate ${share(tax, I.pretaxIncome[1])}.` };
  return { ribbons: flow.ribbons, nodes: flow.nodes.filter((node) => node.column > 0), cats, labels, note, done: flow.done };
});

// ---------------------------------------------------------------------------------------------
// 3 Product lines: five columns, then FY2025 sales plus each category's change on one full-scale bar.
// ---------------------------------------------------------------------------------------------
const productColumns = memo(() => CATS.map((c, i) => ({
  c, x: 32 + i * 182, band: c.name === "Mac" ? "band dark" : "band", top: Math.round(Math.max(...c.sales) / 1000 * 1.22),
  alt: c.name + " net sales by year: " + c.sales.map((v) => "$" + bn(v) + "B").join(", ") + ".",
  // columns follow one another from left to right
  seq: { value: show(200 + 100 * i), note: show(280 + 100 * i), chart: build(360 + 100 * i), q4: show(1100 + 100 * i) },
})));
// The growth bar sweeps from FY2025 sales through each category's increase.
const BRIDGE_AT = 1500, BRIDGE_MS = 1100;
const growthBridge = memo(() => {
  const scale = 896 / T[3], baseW = T[2] * scale;
  const at = (x) => Math.round(BRIDGE_AT + BRIDGE_MS * (x - 32) / 896);
  let x = 32 + baseW;
  const ups = CATS.filter((c) => c.v > c.prev).sort((a, b) => (b.v - b.prev) - (a.v - a.prev)).map((c, j) => {
    const d = (c.v - c.prev) * scale;
    const out = { c, x: r1(x), w: r1(Math.max(d - 1, 1.5)), seq: sweep(BRIDGE_AT, BRIDGE_MS, x, d, 896), label: show(at(x + d)),
      lx: r1(x - 150 + d), ly: j === 0 ? 384 : 450 + (j - 1) * 13, text: " +$" + bn(c.v - c.prev) + "B" };
    x += d;
    return out;
  });
  const downs = CATS.filter((c) => c.v <= c.prev).map((c) => c.name + " −$" + bn(c.prev - c.v, 2) + "B");
  return { baseW: r1(baseW - 2), baseSeq: sweep(BRIDGE_AT, BRIDGE_MS, 32, baseW, 896), ups, downs: downs.join(" and "), done: at(928) };
});
const topAdder = memo(() => growthBridge().ups[0].c);

// ---------------------------------------------------------------------------------------------
// 5 Regions: a cell map shaded by segment, ocean callouts, a to-scale bar and growth rankings.
// ---------------------------------------------------------------------------------------------
const MAP_W = 588, MAP_H = r1(MAP_W * MAP.rows / MAP.cols);
function geo(lon, lat) {
  return [32 + (lon + 180) / 360 * MAP_W, 92 + (MAP.lat0 - lat) / (MAP.rows * MAP.cellDegrees) * MAP_H];
}
// Callouts sit in open ocean next to their segment: [longitude, latitude, width].
const CALLOUT = { "Americas": [-176, -2, 120], "Europe": [-38, -36, 150], "Greater China": [131, 22, 80], "Japan": [149, 46, 50], "Rest of Asia Pacific": [66, -14, 74] };
const CALLOUT_NAME = { "Europe": ["Europe, India, Middle East", "and Africa"], "Rest of Asia Pacific": ["Rest of Asia", "Pacific"] };
// The map builds one segment at a time in bar order (largest first). Each segment's part of the
// bar then zooms out of the segment's land and flies down into place.
const REGION = { at: 250, step: 280, fly: 700 };
const regionAt = (j) => REGION.at + REGION.step * j;
const REGION_DONE = regionAt(SEGS.length - 1) + 280 + REGION.fly;
const RANK_AT = 1500;   // the growth rankings on the right start as the last segments land
function centroid(name) {   // centre of a segment's land cells, in slide points
  let sx = 0, sy = 0, n = 0;
  MAP.runs[name].forEach(([r, c, k]) => { sx += (c + k / 2) * k; sy += (r + 0.4) * k; n += k; });
  return [32 + sx / n / MAP.cols * MAP_W, 92 + sy / n / MAP.rows * MAP_H];
}
const segmentBar = memo(() => {
  let x = 32;
  return SEGS.slice().sort((a, b) => b.v - a.v).map((s, j) => {
    const w = MAP_W * s.v / T[3], at = regionAt(j) + 280;
    const [cx, cy] = centroid(s.name), dx = cx - (x + w / 2), dy = cy - 352;
    const flight = fx("motion-path-custom", at, REGION.fly, { path: `M ${px(dx)} ${px(dy)} L 0 0`, options: { smoothStart: 20, smoothEnd: 70 } });
    // the narrowest segment is labelled above the bar, flush with its end
    const out = { s, x: r1(x), w: r1(w - 2), above: s.name === "Japan",
      lx: r1(s.name === "Japan" ? x + w - 160 : x), lw: r1(s.name === "Japan" ? 160 : (w < 60 ? 86 : w - 4)),
      land: { svg: `<path d="${runsPath(s.name)}" fill="${s.shade}"/>`, seq: show(regionAt(j), 500) },
      seq: seq(enter(at, "zoom", REGION.fly), flight), label: show(at + REGION.fly - 100) };
    x += w;
    return out;
  });
});
const mapCut = gridCut(MAP.cols, MAP.rows, 0.2);
const mapCallouts = memo(() => segmentBar().map((b, j) => {
  const s = b.s, [lon, lat, w] = CALLOUT[s.name], [x, y] = geo(lon, lat);
  const name = CALLOUT_NAME[s.name] || [s.name];
  return { x: r1(x), y: r1(y), w, name: name[0], name2: name[1] || "", g: pct(s.v, s.prev), seq: show(regionAt(j) + 150) };
}));
const growthRank = memo(() => SEGS.slice().sort((a, b) => b.v / b.prev - a.v / a.prev).map((s, j) => {
  const g = (s.v / s.prev - 1) * 100;
  return { s, y: 112 + j * 30, w: r1(g * 4.6), vx: r1(764 + g * 4.6), g: pct(s.v, s.prev), seq: show(RANK_AT + 60 + 90 * j),
    bar: wipe(RANK_AT + 60 + 90 * j, 450), q4: { x: 640 + (j % 2) * 144, y: 290 + Math.floor(j / 2) * 30, g: pct(s.q4[1], s.q4[0]),
      v: bn(s.q4[1]), seq: show(RANK_AT + 650 + 60 * j) } };
}));
const outsideAmericas = memo(() => {
  const a = seg("Americas");
  return { v: T[3] - a.v, prev: T[2] - a.prev };
});
const segmentsGrown = memo(() => SEGS.filter((s) => s.v > s.prev).length);
// Four years of the fastest-growing segment.
const leaderChart = memo(() => {
  const s = growthRank()[0].s;
  return { s, values: s.sales.map((v) => bn(v)).join(", "), top: Math.round(Math.max(...s.sales) / 1000 * 1.25),
    alt: s.name + " net sales: " + s.sales.map((v) => "$" + bn(v) + "B").join(", ") + "." };
});

// ---------------------------------------------------------------------------------------------
// 4 Trend: a stacked column of categories and three small multiples, each on its own scale.
// Morph flies the five product bands of slide 3 down into the FY2026 column as blocks. Then each
// category spreads back from FY2026 to FY2023, one layer at a time, iPhone first.
// ---------------------------------------------------------------------------------------------
const TREND = { x: 32, y: 116, w: 520, h: 384, gap: 55, at: 250, layer: 420 };
const TREND_PLOT = { x: 0.06, y: 0.03, w: 0.92, h: 0.9 };   // the chart's plot area, as fractions of its frame
const trendTop = Math.ceil(T[3] / 1000 * 1.04 / 50) * 50;   // value axis maximum, in $B
const r2 = (v) => Math.round(v * 100) / 100;
// The blocks of the FY2026 column, from the bottom up, where the chart draws them: each year's
// slot is a quarter of the plot width, and its bar is the slot less the gap (55% of the bar).
// The chart lies over the blocks; each block leaves once its layer has covered it.
const trendColumn = memo(() => {
  const n = ST.years.length, slot = TREND_PLOT.w * TREND.w / n, bar = slot / (1 + TREND.gap / 100);
  const x = TREND.x + TREND_PLOT.x * TREND.w + slot * (n - 1) + (slot - bar) / 2, plotH = TREND_PLOT.h * TREND.h;
  let y = TREND.y + (TREND_PLOT.y + TREND_PLOT.h) * TREND.h;
  return CATS.map((c, k) => {
    const h = c.v / 1000 / trendTop * plotH;
    y -= h;
    return { c, x: r2(x), y: r2(y), w: r2(bar), h: r2(h), seq: leave(TREND.at + TREND.layer * k + 200, "fade", 150) };
  });
});
// The chart builds by series, each layer wiping in from the right; its legend entry comes with it.
const trendBuild = enter(TREND.at, "wipe", TREND.layer, { direction: "right", build: "series" });
const trendLegend = memo(() => {
  let x = 32;
  return CATS.map((c, k) => {
    const out = { c, x, seq: show(TREND.at + TREND.layer * k, 300) };
    x += 24 + c.name.length * 5.2;
    return out;
  });
});
const trendCategories = memo(() => ST.years.map((y, i) => y.replace("20", "") + " $" + bn(T[i]) + "B").join(", "));
const smallMultiples = memo(() => [
  { title: "NET INCOME, $B", name: "Net income ($B)", values: I.netIncome.map((v) => bn(v)), top: 160 },
  { title: "GROSS MARGIN, % OF NET SALES", name: "Gross margin (% of net sales)", values: GROSS_PCT.map((v) => v.toFixed(1)), top: 60 },
  { title: "R&D, % OF NET SALES", name: "R&D (% of net sales)", values: RD_PCT.map((v) => v.toFixed(1)), top: 12 },
].map((m, j) => Object.assign(m, { y: 92 + j * 138, list: m.values.join(", "), head: show(450 + 200 * j), chart: build(500 + 200 * j, 700) })));

// ---------------------------------------------------------------------------------------------
// 6 Margins: split bars, two waffles, each dollar of sales and the four-year rate.
// ---------------------------------------------------------------------------------------------
// A bar of several parts wipes in as one: each part starts where the previous one ends.
const sweep = (at, ms, x, w, total = 408) => wipe(Math.round(at + ms * (x - 32) / total), Math.max(120, Math.round(ms * w / total)));
function splitBar(y, title, a, b, at) {
  const w = 408, wa = w * a / (a + b);
  return { y, title, head: show(at), pSeq: sweep(at + 60, 700, 32, wa), sSeq: sweep(at + 60, 700, 32 + wa, w - wa), lSeq: show(at + 500), wa: r1(wa - 1), sx: r1(32 + wa + 1), sw: r1(w - wa - 1), lw: r1(wa - 16), slx: r1(32 + wa + 8), slw: r1(w - wa - 12),
    pShare: share(a, a + b), sShare: share(b, a + b), pValue: bn(a) };
}
const splitBars = memo(() => [splitBar(92, "SHARE OF NET SALES", I.products[1], I.services[1], 150),
  splitBar(160, "SHARE OF GROSS MARGIN", productMargin(1), serviceMargin(1), 450)]);
// 10 x 10 cells, filled from the bottom row up; each row is one run of filled cells and one of empty
// cells. Filled and empty cells are separate pictures, so the filled ones can build on their own.
function waffleSvg(filled, color) {
  let on = "", off = "";
  for (let r = 0; r < 10; r++) {
    const k = Math.max(0, Math.min(10, filled - r * 10)), y = 9 - r;
    if (k) on += `M0 ${y}h${k}v.9h-${k}z`;
    if (k < 10) off += `M${k} ${y}h${10 - k}v.9h-${10 - k}z`;
  }
  const cut = gridCut(10, 10, 0.1);
  return { off: `<path d="${off}" fill="${PALE}"/>` + cut, on: `<path d="${on}" fill="${color}"/>` + cut };
}
const waffles = memo(() => [
  { name: "products", rate: productMargin(1) / I.products[1], prev: productMargin(0) / I.products[0], color: "#5b6068" },
  { name: "services", rate: serviceMargin(1) / I.services[1], prev: serviceMargin(0) / I.services[0], color: COLOR.Services },
].map((w, j) => Object.assign(w, waffleSvg(Math.round(w.rate * 100), w.color), { x: 488 + j * 224,
  cents: (w.rate * 100).toFixed(1) + "¢", prevCents: (w.prev * 100).toFixed(1) + "¢",
  // the empty grid appears, then the filled cells rise from the bottom row
  seq: { head: show(600 + 200 * j), off: show(650 + 200 * j, 400), on: wipe(900 + 200 * j, 900, "bottom"), value: show(1650 + 200 * j) } })));
const eachDollar = memo(() => {
  const gm = I.grossMargin[3];
  const parts = [["Cost of sales", T[3] - gm, SPENT], ["R&D", I.researchAndDevelopment[3], "#746c63"], ["SG&A", I.sellingGeneralAdministrative[1], "#8f969e"],
    ["Tax", I.incomeTax[1], "#c9c2b8"], ["Net income", I.netIncome[3], KEPT]];
  let x = 32;
  return parts.map(([name, v, color], j) => {
    const w = 408 * v / T[3];
    // the Tax label drops to a second row so it does not run into SG&A
    const out = { name, color, x: r1(x), w: r1(Math.max(w - 2, 1)), lw: r1(Math.max(w, 54)), ly: name === "Tax" ? 322 : 294,
      cents: (v / T[3] * 100).toFixed(1) + "¢", seq: sweep(1350, 900, x, w), label: show(Math.round(1450 + 900 * (x - 32) / 408)) };
    x += w;
    return out;
  });
});
// The five parts are net sales plus other income, so they total more than 100¢ when other income
// is positive and less when it is negative.
const dollarNote = memo(() => {
  const total = eachDollar().reduce((t, d) => t + parseFloat(d.cents), 0).toFixed(1);
  const other = I.otherIncome[1] / T[3] * 100, cents = Math.abs(other).toFixed(1);
  if (cents === "0.0") return `Each part is rounded; they total ${total}¢.`;
  const why = other > 0 ? `other income adds ${cents}¢` : `other expense of ${cents}¢ is not shown`;
  const rounded = total !== (100 + other).toFixed(1) ? ", and each part is rounded" : "";
  return `The parts total ${total}¢, not 100¢: ${why}${rounded}.`;
});
const grossRates = memo(() => ST.years.map((y, j) => ({ x: 32 + j * 224, rate: GROSS_PCT[j].toFixed(1) + "%", seq: show(2350 + 110 * j),
  note: y.replace("20", "") + ": $" + bn(I.grossMargin[j]) + "B on $" + bn(T[j]) + "B" })));

// ---------------------------------------------------------------------------------------------
// 7 Cash flow: net income and non-cash items to operating cash flow, then what the cash paid for.
// ---------------------------------------------------------------------------------------------
const cashFlow = memo(() => {
  const inflows = [["Net income", F.netIncome], ["D&A", F.depreciationAmortisation], ["Share-based pay", F.shareBasedCompensation], ["Other non-cash", F.otherNonCash]];
  const pre = sum(inflows.map((f) => f[1])), wc = -F.workingCapital;
  const uses = [["Share repurchases", F.repurchases, KEPT], ["Debt repaid (term and paper)", F.termDebtRepaid + F.commercialPaperRepaid, SPENT],
    ["Dividends", F.dividends, KEPT], ["Capital expenditure", F.capitalExpenditure, SPENT], ["Taxes on vested equity awards", F.taxesOnVestedAwards, SPENT],
    ["Net purchases of securities", SECURITIES_NET, SPENT], ["Other investing and financing", F.otherInvesting + F.otherFinancing, SPENT],
    ["Increase in cash", F.changeInCash, SPENT]];
  const flow = presentlib.sankey({
    columns: [170, 330, 470, 640], top: 104, scale: 1.5 / 1000, nodeWidth: NW,
    nodes: [
      ...inflows.map((_, i) => ({ id: "in" + i, color: SPENT })),
      { id: "pre", color: KEPT },
      { id: "ocf", color: KEPT }, { id: "wc", color: SPENT, gap: 14 },
      ...uses.map(([, , color], i) => ({ id: "use" + i, color, gap: 9 })),
    ],
    links: [
      ...inflows.map(([, v], i) => link("in" + i, "pre", v, SPENT_FLOW)),
      link("pre", "ocf", F.operating, { color: KEPT, opacity: 0.22 }), link("pre", "wc", wc, SPENT_FLOW),
      ...uses.map(([, v, color], i) => link("ocf", "use" + i, v, color === KEPT ? KEPT_FLOW : SPENT_FLOW)),
    ],
  });
  const { at, node: n } = flow;
  const labels = [];
  // small nodes sit close together, so their labels keep at least 13pt apart
  let last = -99;
  inflows.forEach(([name, v], i) => {
    const ly = Math.max(n("in" + i).mid - 6, last + 13); last = ly;
    labels.push(label(at("in" + i), 24, ly, n("in" + i).x - 32, "nl one r", name, " $" + bn(v) + "B"));
  });
  const lx = (id) => n(id).x + NW + 4;
  labels.push(label(at("pre"), lx("pre"), n("pre").y + 2, 120, "nl", "Cash before working capital", "", "$" + bn(pre) + "B"),
    label(at("ocf"), lx("ocf"), n("ocf").y + 2, 150, "nl", "Operating cash flow", "", "$" + bn(F.operating) + "B · " + pct(F.operating, CF.operating[2])),
    label(at("wc"), lx("wc"), n("wc").y - 1, 150, "nl", "Working capital", " $" + bn(wc) + "B"));
  last = -99;
  uses.forEach(([name, v], i) => {
    const ly = Math.max(n("use" + i).mid - 6, last + 13); last = ly;
    labels.push(label(at("use" + i), lx("use" + i), ly, 230, "nl one", name, " $" + bn(v) + "B · " + share(v, F.operating, 0)));
  });
  return { ribbons: flow.ribbons, nodes: flow.nodes, labels, done: flow.done };
});
const returnedChart = memo(() => ({
  categories: ST.years.map((y, i) => y.replace("20", "") + " $" + bn(RETURNED[i]) + "B").join(", "),
  repurchases: CF.repurchases.map((v) => bn(v)).join(", "), dividends: CF.dividends.map((v) => bn(v)).join(", "),
  top: Math.round(Math.max(...RETURNED) / 1000 * 1.05),
  alt: "Share repurchases plus dividends by year: " + RETURNED.map((v) => "$" + bn(v) + "B").join(", ") + ".",
}));
const cashFacts = memo(() => {
  const so = BS.sharesOutstandingThousands;
  return [{ v: signed((so[1] / so[0] - 1) * 100) + "%", l: "Shares outstanding,", l2: "to " + (so[1] / 1e6).toFixed(2) + " billion" },
    { v: "$" + bn(sum(RETURNED)) + "B", l: "Returned over", l2: "FY2023 to FY2026" },
    { v: "$" + ST.release.quarterlyDividend.toFixed(2), l: "Quarterly dividend per share, declared " + ST.releaseDate, l2: "" }]
    .map((f, j) => Object.assign(f, { x: 640 + j * 98, seq: show(cashFlow().done + 350 + 120 * j) }));
});

// ---------------------------------------------------------------------------------------------
// 8 Balance sheet: assets against liabilities and equity, both stacks drawn to one scale.
// ---------------------------------------------------------------------------------------------
// Each column builds from the top as one wipe; a label appears as its block does.
function stack(items, x0, labelLeft, at) {
  const kb = 0.92 / 1000, ms = 1000, total = sum(items.map((i) => i[1])) * kb;
  let y = 100, last = -99;
  return items.map(([name, v, color], j) => {
    const h = v * kb, ly = Math.max(y + h / 2 - 11, last + 24);
    last = ly;
    const t = Math.round(at + ms * (y - 100) / total);
    const out = { name, v: bn(v), color, x: x0, y: r1(y), h: r1(Math.max(h - 2, 1)), seq: wipe(t, Math.max(120, Math.round(ms * h / total)), "top"),
      label: show(t + 120), lx: labelLeft ? 32 : x0 + 162, ly: r1(ly), lw: labelLeft ? 150 : 120, lc: labelLeft ? "nl r" : "nl" };
    y += h;
    return out;
  });
}
const balanceStacks = memo(() => stack([
  ["Cash and equivalents", BS.cashAndEquivalents[1], KEPT], ["Marketable securities", BS.marketableSecuritiesCurrent[1] + BS.marketableSecuritiesNonCurrent[1], KEPT],
  ["Receivables (trade and vendor)", BS.accountsReceivable[1] + BS.vendorReceivables[1], "#8f969e"], ["Inventories", BS.inventories[1], "#8f969e"],
  ["Property, plant and equipment", BS.propertyPlantEquipment[1], "#b9b2a8"], ["Intangible assets", BS.intangibleAssets[1], "#b9b2a8"],
  ["Other assets", BS.otherCurrentAssets[1] + BS.otherNonCurrentAssets[1], "#d6d0c8"]], 192, true, 200).concat(stack([
  ["Accounts payable", BS.accountsPayable[1], "#8f969e"], ["Other liabilities", BS.otherCurrentLiabilities[1] + BS.otherNonCurrentLiabilities[1], "#b9b2a8"],
  ["Deferred revenue", BS.deferredRevenue[1], "#d6d0c8"], ["Debt", debt(1), KEPT], ["Shareholders' equity", BS.shareholdersEquity[1], "#5c4a3a"]], 412, false, 700)));
const balanceFacts = memo(() => [
  { k: "NET CASH", v: "$" + bn(netCash(1)) + "B", note: `FY2025: $${bn(netCash(0))}B. Cash and securities $${bn(cashAndSecurities(1))}B less debt $${bn(debt(1))}B.` },
  { k: "DEBT", v: "$" + bn(debt(1)) + "B", note: `Term debt and commercial paper. Down from $${bn(debt(0))}B: $${bn(F.termDebtRepaid + F.commercialPaperRepaid)}B repaid.` },
  { k: "SHAREHOLDERS' EQUITY", v: "$" + bn(BS.shareholdersEquity[1]) + "B",
    note: `Up from $${bn(BS.shareholdersEquity[0])}B. Retained earnings ${BS.retainedEarnings[0] < 0 && BS.retainedEarnings[1] > 0 ? "turned positive at" : "were"} $${bn(BS.retainedEarnings[1])}B.` },
  { k: "INVENTORIES", v: "$" + bn(BS.inventories[1]) + "B", note: `${(BS.inventories[1] / BS.inventories[0]).toFixed(1)} times the $${bn(BS.inventories[0])}B held a year earlier.` },
].map((f, j) => Object.assign(f, { y: 92 + j * 102, seq: show(1600 + 140 * j) })));

// ---------------------------------------------------------------------------------------------
// 9 Key figures: the table behind every chart, with a four-year sparkline per line.
// ---------------------------------------------------------------------------------------------
const keyFigures = memo(() => {
  const money = (name, v, color, bold) => ({ name, v, color: color || KEPT, bold: !!bold, cell: (n) => bn(n), chg: pct(v[3], v[2]) });
  const rows = [money("Net sales", T, KEPT, true)].concat(CATS.map((c) => money(c.name, c.sales, c.color)), [
    money("Gross margin", I.grossMargin),
    { name: "Gross margin, % of net sales", v: GROSS_PCT, color: KEPT, bold: false, cell: (n) => n.toFixed(1) + "%", chg: signed(GROSS_PCT[3] - GROSS_PCT[2]) + " pts" },
    money("Research and development", I.researchAndDevelopment), money("Operating income", I.operatingIncome), money("Net income", I.netIncome, KEPT, true),
    { name: "Diluted earnings per share, $", v: I.dilutedEps, color: KEPT, bold: true, cell: (n) => n.toFixed(2), chg: pct(I.dilutedEps[3], I.dilutedEps[2]) },
    money("Operating cash flow", CF.operating), money("Share repurchases", CF.repurchases), money("Dividends paid", CF.dividends)]);
  return rows.map((r) => ({ name: r.name, bold: r.bold, color: r.color, cells: r.v.map(r.cell), chg: r.chg,
    spark: r.v.map((n) => r1(n)).join(",") }));
});
